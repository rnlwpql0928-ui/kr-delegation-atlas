//! `bfscan cites`: law names cited as `「name」` that are not in a known-names list.
//!
//! Names are compared with whitespace removed and middle-dot variants folded (the
//! same fold as `names`). Only spans whose name ends like a statute (`법`, `법률`,
//! `령`, `규칙`, `규정`) are checked; other `「…」` spans (defined terms, notices)
//! are counted as `skipped`. With `--html` the input is a law.go.kr page: tags,
//! `<script>` and `<style>` bodies are removed line by line, so reported line
//! numbers are lines of the HTML file.

use crate::json::obj;
use crate::names::fold_dot;
use crate::text::{split_lines, Stripped};
use std::collections::HashSet;

/// Longest name (in chars, whitespace removed) treated as a citation.
const MAX_NAME: usize = 60;
const ENDINGS: [&str; 5] = ["법", "법률", "령", "규칙", "규정"];

/// Comparison key: whitespace removed, middle dots folded.
pub fn norm(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace())
        .map(fold_dot)
        .collect()
}

/// One name per line; blank lines and `#` lines are skipped.
pub fn parse_known(src: &str) -> HashSet<String> {
    split_lines(src)
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(norm)
        .collect()
}

fn decode_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&middot;", "\u{00B7}")
        .replace("&amp;", "&")
}

/// Text of an HTML page with the same line count: tags removed, script and
/// style bodies removed, a few entities decoded.
pub fn strip_html(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_tag = false;
    let mut tag = String::new();
    let mut hidden = false;
    for line in split_lines(src) {
        let mut text = String::new();
        for c in line.chars() {
            if in_tag {
                if c == '>' {
                    in_tag = false;
                    let t = tag.trim_start().to_ascii_lowercase();
                    if t.starts_with("script") || t.starts_with("style") {
                        hidden = true;
                    } else if t.starts_with("/script") || t.starts_with("/style") {
                        hidden = false;
                    }
                    tag.clear();
                } else {
                    tag.push(c);
                }
            } else if c == '<' {
                in_tag = true;
            } else if !hidden {
                text.push(c);
            }
        }
        out.push(decode_entities(&text));
    }
    out
}

/// Part of each line of a law.go.kr page, from the page's own comments:
/// articles run from the first to the second `<!-- 조문정보 -->`, the `부칙` area
/// follows, and `<!-- 별표 서식 시작 -->` opens the annex list. Lines up to the
/// first `<!-- 조문정보 -->` are `머리`. (All 37 bundle pages carry each marker.)
pub fn html_parts(src: &str) -> Vec<&'static str> {
    let mut part = "머리";
    let mut seen_info = 0usize;
    let mut out = Vec::new();
    for line in split_lines(src) {
        out.push(part);
        if line.contains("<!-- 조문정보 -->") {
            seen_info += 1;
            part = if seen_info == 1 { "본문" } else { "부칙" };
        }
        if line.contains("<!-- 별표 서식 시작 -->") {
            part = "별표서식";
        }
    }
    out
}

/// Article heading `제N조(` or `제N조의M(` starting at `i`; returns `(label, is_retrospective)`.
/// Retrospective headings such as `제3조(기존건축물에 대한 특례)` or `…경과조치)`
/// intentionally cite expired/former statutes for pre-existing cases.
fn heading_at(cs: &[char], i: usize) -> Option<(String, bool)> {
    if cs.get(i) != Some(&'제') {
        return None;
    }
    let mut j = i + 1;
    let digits = |j: &mut usize| {
        let start = *j;
        while cs.get(*j).is_some_and(char::is_ascii_digit) {
            *j += 1;
        }
        *j > start
    };
    if !digits(&mut j) || cs.get(j) != Some(&'조') {
        return None;
    }
    j += 1;
    if cs.get(j) == Some(&'의') {
        let mut k = j + 1;
        if digits(&mut k) {
            j = k;
        }
    }
    if cs.get(j) != Some(&'(') {
        return None;
    }
    let label: String = cs[i..j].iter().collect();
    let close = (j + 1..cs.len().min(j + 40)).find(|&k| cs[k] == ')');
    let retro = close.is_some_and(|c| {
        let title: String = cs[j + 1..c].iter().collect();
        title.contains("기존건축물에대한특례") || title.contains("경과조치")
    });
    Some((label, retro))
}

/// Check if the stripped slice between a previous `」` and the next `「` is a
/// coordinated statutory list connector (e.g. `,`, `ㆍ`, `및`, `또는`, optionally
/// preceded by a parenthetical clause like `(법률 제6842호 ... 말한다)`).
fn is_list_connector(between: &[char]) -> bool {
    let mut s = between;
    if s.first() == Some(&'(') {
        let mut depth = 0usize;
        let mut close = None;
        for (idx, &c) in s.iter().enumerate() {
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close = Some(idx);
                    break;
                }
            }
        }
        if let Some(c) = close {
            s = &s[c + 1..];
        } else {
            return false;
        }
    }
    let text: String = s.iter().collect();
    matches!(
        text.as_str(),
        "," | "ㆍ" | "·" | "및" | "또는" | "와" | "과" | ",및" | ",또는"
    )
}

/// Marker right before `「` at `i` that says the citation points at an old law on
/// purpose: `종전의` ("the former …") or a promulgation number `제N호`.
pub fn old_marker(cs: &[char], i: usize) -> Option<&'static str> {
    let before = &cs[..i.min(cs.len())];
    if before.ends_with(&['종', '전', '의']) {
        return Some("종전의");
    }
    let rest = before.strip_suffix(&['호'])?;
    let digits = rest.iter().rev().take_while(|c| c.is_ascii_digit()).count();
    let rest = &rest[..rest.len() - digits];
    (digits > 0 && rest.ends_with(&['제'])).then_some("법령번호")
}

/// Counts for the summary line.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub spans: usize,
    pub skipped: usize,
    pub known: usize,
    pub unknown: usize,
    /// Unknown names outside `부칙`, `별표서식` and `머리` (text input counts all).
    pub unknown_body: usize,
    /// `unknown_body` rows without an `old_marker`.
    pub unknown_body_unmarked: usize,
}

/// JSONL rows for one text plus counts. `item` is the index for `--text-json`
/// input; `parts` (from `html_parts`) adds a `part` field; `all` also emits
/// rows for known names.
pub fn scan(
    lines: &[String],
    parts: Option<&[&str]>,
    known: &HashSet<String>,
    item: Option<usize>,
    all: bool,
    unknown_names: &mut HashSet<String>,
) -> (String, Counts) {
    let s = Stripped::of_lines(lines, 1, lines.len(), 0);
    let cs = &s.chars;
    let mut out = String::new();
    let mut n = Counts::default();
    let mut article: Option<String> = None;
    let mut retro_article = false;
    let mut prev_marker: Option<(usize, &'static str)> = None;
    let mut i = 0usize;
    while i < cs.len() {
        if let Some((h, retro)) = heading_at(cs, i) {
            article = Some(h);
            retro_article = retro;
            prev_marker = None;
        }
        if cs[i] != '「' {
            i += 1;
            continue;
        }
        let end = (i + 1..cs.len().min(i + 2 + MAX_NAME)).find(|&k| cs[k] == '」');
        let Some(end) = end else {
            i += 1;
            continue;
        };
        n.spans += 1;
        let raw = s.slice(i + 1, end);
        let key = norm(&raw);
        if key.is_empty() || !ENDINGS.iter().any(|e| key.ends_with(e)) {
            n.skipped += 1;
            prev_marker = None;
            i = end + 1;
            continue;
        }
        let is_known = known.contains(&key);
        let line = s.line(i);
        let part = parts.and_then(|p| p.get(line.wrapping_sub(1)).copied());
        let direct_or_list = old_marker(cs, i).or_else(|| {
            prev_marker.and_then(|(prev_end, m)| {
                (prev_end < i && is_list_connector(&cs[prev_end + 1..i])).then_some(m)
            })
        });
        prev_marker = direct_or_list.map(|m| (end, m));
        let marker = direct_or_list.or_else(|| retro_article.then_some("기존특례"));
        if is_known {
            n.known += 1;
        } else {
            n.unknown += 1;
            if part.is_none_or(|p| p == "본문") {
                n.unknown_body += 1;
                if marker.is_none() {
                    n.unknown_body_unmarked += 1;
                }
            }
            unknown_names.insert(key.clone());
        }
        if all || !is_known {
            let mut o = obj();
            if let Some(it) = item {
                o = o.n("item", it);
            }
            o = o.n("line", line);
            if parts.is_some() {
                o = o.os("part", part);
            }
            o = o.os("article", article.as_deref()).s("name", &raw);
            if let Some(m) = marker {
                o = o.s("old_marker", m);
            }
            out.push_str(
                &o.s("status", if is_known { "known" } else { "unknown" })
                    .end(),
            );
            out.push('\n');
        }
        i = end + 1;
    }
    (out, n)
}

/// The closing summary row.
pub fn summary(n: Counts, unique_unknown: usize) -> String {
    let mut s = obj()
        .b("summary", true)
        .n("spans", n.spans)
        .n("skipped", n.skipped)
        .n("known", n.known)
        .n("unknown", n.unknown)
        .n("unknown_body", n.unknown_body)
        .n("unknown_body_unmarked", n.unknown_body_unmarked)
        .n("unique_unknown", unique_unknown)
        .end();
    s.push('\n');
    s
}
