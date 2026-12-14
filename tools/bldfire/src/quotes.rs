//! `bfscan quotes`: check Lean `⟨"별표N <path>", …, "<quote>"⟩` tuples
//! against the annex text.
//!
//! Each quote fragment (split on `…`) must occur, whitespace-stripped, in the
//! keyed item's own text or in the own text of one of its ancestors. Numeric
//! atoms must equal a `ths` threshold inside the keyed item's own span.

use crate::items::{ancestors, parse_items, Item};
use crate::json::{obj, str_array};
use crate::scan::{scan_ths, Cmp, Threshold};
use crate::text::{at, split_lines, strip_ws};

/// One annex text, already split into items and thresholds.
pub struct AnnexDoc {
    pub name: String,
    pub lines: Vec<String>,
    pub items: Vec<Item>,
    pub ths: Vec<Threshold>,
}

impl AnnexDoc {
    pub fn new(name: &str, src: &str) -> AnnexDoc {
        let lines = split_lines(src);
        let items = parse_items(&lines);
        let ths = scan_ths(&lines, &items);
        AnnexDoc {
            name: name.to_string(),
            lines,
            items,
            ths,
        }
    }
}

/// A Lean tuple: first line, string literals in order, code outside strings.
#[derive(Debug, Clone)]
pub struct Tuple {
    pub line: usize,
    pub strings: Vec<String>,
    pub code: String,
}

#[derive(Debug, Clone)]
pub enum Scanned {
    Tuple(Tuple),
    Unclosed { line: usize, key: Option<String> },
}

struct Open {
    line: usize,
    depth: usize,
    strings: Vec<String>,
    code: String,
}

/// Body of a Lean string literal starting after the opening quote.
/// Returns (content, index after the closing quote, newlines inside).
fn read_string(cs: &[char], mut i: usize) -> (String, usize, usize) {
    let mut s = String::new();
    let mut nl = 0;
    while let Some(&c) = cs.get(i) {
        match c {
            '"' => return (s, i + 1, nl),
            '\\' => {
                match cs.get(i + 1) {
                    Some('n') => s.push('\n'),
                    Some('t') => s.push('\t'),
                    Some('r') => s.push('\r'),
                    Some(&other) => {
                        if other == '\n' {
                            nl += 1;
                        }
                        s.push(other);
                    }
                    None => {}
                }
                i += 2;
            }
            _ => {
                if c == '\n' {
                    nl += 1;
                }
                s.push(c);
                i += 1;
            }
        }
    }
    (s, i, nl)
}

/// Find every tuple that starts with `⟨"별표`, skipping comments.
pub fn scan_lean(src: &str) -> Vec<Scanned> {
    let cs: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut cur: Option<Open> = None;
    let mut line = 1usize;
    let mut i = 0usize;
    while let Some(&c) = cs.get(i) {
        let next = cs.get(i + 1).copied();
        if c == '-' && next == Some('-') {
            while cs.get(i).is_some_and(|&x| x != '\n') {
                i += 1;
            }
            continue;
        }
        if c == '/' && next == Some('-') {
            let mut depth = 1usize;
            i += 2;
            while depth > 0 {
                let Some(&x) = cs.get(i) else {
                    break;
                };
                let y = cs.get(i + 1).copied();
                if x == '/' && y == Some('-') {
                    depth += 1;
                    i += 2;
                } else if x == '-' && y == Some('/') {
                    depth -= 1;
                    i += 2;
                } else {
                    if x == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
            continue;
        }
        if c == '"' {
            let (s, j, nl) = read_string(&cs, i + 1);
            if let Some(t) = cur.as_mut() {
                t.strings.push(s);
                t.code.push_str("\"\"");
            }
            line += nl;
            i = j;
            continue;
        }
        if c == '⟨' && next == Some('"') && at(&cs, i + 2, "별표") {
            if let Some(t) = cur.take() {
                out.push(Scanned::Unclosed {
                    line: t.line,
                    key: t.strings.first().cloned(),
                });
            }
            cur = Some(Open {
                line,
                depth: 1,
                strings: Vec::new(),
                code: String::from("⟨"),
            });
            i += 1;
            continue;
        }
        if c == '\n' {
            line += 1;
        }
        let mut closed = false;
        if let Some(t) = cur.as_mut() {
            t.code.push(c);
            if c == '⟨' {
                t.depth += 1;
            } else if c == '⟩' {
                t.depth -= 1;
                closed = t.depth == 0;
            }
        }
        if closed {
            if let Some(t) = cur.take() {
                out.push(Scanned::Tuple(Tuple {
                    line: t.line,
                    strings: t.strings,
                    code: t.code,
                }));
            }
        }
        i += 1;
    }
    if let Some(t) = cur {
        out.push(Scanned::Unclosed {
            line: t.line,
            key: t.strings.first().cloned(),
        });
    }
    out
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.' || c == '\''
}

fn skip_ws(cs: &[char], mut i: usize) -> usize {
    while cs.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    i
}

fn digits(cs: &[char], i: usize) -> Option<(String, usize)> {
    let mut j = i;
    let mut v: u128 = 0;
    while let Some(d) = cs
        .get(j)
        .filter(|c| c.is_ascii_digit())
        .and_then(|c| c.to_digit(10))
    {
        v = v.checked_mul(10)?.checked_add(u128::from(d))?;
        j += 1;
    }
    (j > i).then(|| (v.to_string(), j))
}

fn cmp_word(cs: &[char], i: usize) -> Option<(Cmp, usize)> {
    let words = [
        ("lt", Cmp::Lt),
        ("le", Cmp::Le),
        ("gt", Cmp::Gt),
        ("ge", Cmp::Ge),
    ];
    for (w, c) in words {
        if at(cs, i, w) && !cs.get(i + 2).is_some_and(|&x| is_ident(x)) {
            return Some((c, i + 2));
        }
    }
    None
}

/// `A .lt N`, `A1 .ge N`, `A 0 .lt N` (cursor just after `A`).
fn atom_a(cs: &[char], mut j: usize) -> Option<(Cmp, String, usize)> {
    while cs.get(j).is_some_and(|c| c.is_ascii_digit()) {
        j += 1;
    }
    if !cs.get(j)?.is_whitespace() {
        return None;
    }
    j = skip_ws(cs, j);
    if cs.get(j)?.is_ascii_digit() {
        let (_, k) = digits(cs, j)?;
        j = skip_ws(cs, k);
    }
    if cs.get(j) != Some(&'.') {
        return None;
    }
    let (c, k) = cmp_word(cs, j + 1)?;
    let k2 = skip_ws(cs, k);
    if k2 == k {
        return None;
    }
    let (v, k3) = digits(cs, k2)?;
    Some((c, v, k3))
}

/// `⟨0, .ge, 5⟩` (cursor just after `.atom`).
fn atom_raw(cs: &[char], j: usize) -> Option<(Cmp, String, usize)> {
    let mut j = skip_ws(cs, j);
    if cs.get(j) != Some(&'⟨') {
        return None;
    }
    j = skip_ws(cs, j + 1);
    let (_, k) = digits(cs, j)?;
    j = skip_ws(cs, k);
    if cs.get(j) != Some(&',') {
        return None;
    }
    j = skip_ws(cs, j + 1);
    if cs.get(j) != Some(&'.') {
        return None;
    }
    let (c, k) = cmp_word(cs, j + 1)?;
    j = skip_ws(cs, k);
    if cs.get(j) != Some(&',') {
        return None;
    }
    j = skip_ws(cs, j + 1);
    let (v, k) = digits(cs, j)?;
    Some((c, v, k))
}

/// Numeric atoms in tuple code (string literals already blanked).
pub fn atoms(code: &str) -> Vec<(Cmp, String)> {
    let cs: Vec<char> = code.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&c) = cs.get(i) {
        let prev_ok = i == 0 || cs.get(i - 1).is_some_and(|&p| !is_ident(p));
        if c == 'A' && prev_ok {
            if let Some((cmp, v, j)) = atom_a(&cs, i + 1) {
                out.push((cmp, v));
                i = j;
                continue;
            }
        }
        if at(&cs, i, ".atom") && !cs.get(i + 5).is_some_and(|&x| is_ident(x)) {
            if let Some((cmp, v, j)) = atom_raw(&cs, i + 5) {
                out.push((cmp, v));
                i = j;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Per-run counts for the summary line.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub tuples: usize,
    pub quote_ok: usize,
    pub quote_fail: usize,
    pub numbers_found: usize,
    pub numbers_inherited: usize,
    pub numbers_missing: usize,
    pub numbers_derived: usize,
    pub errors: usize,
}

fn error_line(kind: &str, line: usize, key: Option<&str>) -> String {
    obj()
        .s("error", kind)
        .n("file_line", line)
        .os("key", key)
        .end()
}

fn check_tuple(t: &Tuple, docs: &[AnnexDoc], counts: &mut Counts) -> String {
    let (Some(key), Some(quote)) = (t.strings.first(), t.strings.last()) else {
        counts.errors += 1;
        return error_line("no_strings", t.line, None);
    };
    if t.strings.len() < 2 {
        counts.errors += 1;
        return error_line("no_quote", t.line, Some(key));
    }
    let Some((annex, path)) = key.split_once(' ') else {
        counts.errors += 1;
        return error_line("bad_key", t.line, Some(key));
    };
    let path = path.trim();
    let Some(doc) = docs.iter().find(|d| d.name == annex) else {
        counts.errors += 1;
        return error_line("no_doc", t.line, Some(key));
    };
    let Some(idx) = doc
        .items
        .iter()
        .position(|it| it.path == path && !it.is_empty())
    else {
        counts.errors += 1;
        return error_line("no_item", t.line, Some(key));
    };
    let anc = ancestors(&doc.items, idx);
    let own_text = |i: usize| -> String {
        doc.items
            .get(i)
            .map(|it| it.own(&doc.lines).text())
            .unwrap_or_default()
    };
    let item_path = |i: usize| -> String {
        doc.items
            .get(i)
            .map(|it| it.path.clone())
            .unwrap_or_default()
    };
    let texts: Vec<(usize, String)> = std::iter::once(idx)
        .chain(anc.iter().copied())
        .map(|i| (i, own_text(i)))
        .collect();

    let fragments: Vec<String> = quote
        .split('…')
        .map(strip_ws)
        .filter(|f| !f.is_empty())
        .collect();
    let mut missing = Vec::new();
    let mut matched_in = Vec::new();
    for f in &fragments {
        match texts.iter().find(|(_, txt)| txt.contains(f.as_str())) {
            Some((i, _)) => matched_in.push(item_path(*i)),
            None => missing.push(f.clone()),
        }
    }
    let quote_ok = !fragments.is_empty() && missing.is_empty();
    counts.tuples += 1;
    if quote_ok {
        counts.quote_ok += 1;
    } else {
        counts.quote_fail += 1;
    }

    let derived = t.code.contains(".not");
    let mut nums = Vec::new();
    for (cmp, value) in atoms(&t.code) {
        let matches = |i: usize| {
            doc.ths
                .iter()
                .find(|th| th.item == i && th.cmp == Some(cmp) && th.value == value)
        };
        let (status, line, in_ancestor) = if derived {
            counts.numbers_derived += 1;
            ("derived", None, None)
        } else if let Some(th) = matches(idx) {
            counts.numbers_found += 1;
            ("found", Some(th.line), None)
        } else if let Some((a, th)) = anc.iter().find_map(|&a| matches(a).map(|th| (a, th))) {
            counts.numbers_inherited += 1;
            ("inherited", Some(th.line), Some(item_path(a)))
        } else {
            counts.numbers_missing += 1;
            ("missing", None, None)
        };
        nums.push(
            obj()
                .s("cmp", cmp.code())
                .s("value", &value)
                .s("status", status)
                .on("line", line)
                .os("in_ancestor", in_ancestor.as_deref())
                .end(),
        );
    }
    obj()
        .s("key", key)
        .n("file_line", t.line)
        .b("quote_ok", quote_ok)
        .n("fragments", fragments.len())
        .arr("missing_fragments", &missing)
        .raw("matched_in", &str_array(&matched_in))
        .raw("numbers", &format!("[{}]", nums.join(",")))
        .end()
}

/// JSONL for `bfscan quotes`, ending with one summary line.
pub fn check(lean_src: &str, docs: &[AnnexDoc]) -> (String, Counts) {
    let mut counts = Counts::default();
    let mut out = String::new();
    for sc in scan_lean(lean_src) {
        let line = match sc {
            Scanned::Tuple(t) => check_tuple(&t, docs, &mut counts),
            Scanned::Unclosed { line, key } => {
                counts.errors += 1;
                error_line("unclosed_tuple", line, key.as_deref())
            }
        };
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str(
        &obj()
            .b("summary", true)
            .n("tuples", counts.tuples)
            .n("quote_ok", counts.quote_ok)
            .n("quote_fail", counts.quote_fail)
            .n("numbers_found", counts.numbers_found)
            .n("numbers_inherited", counts.numbers_inherited)
            .n("numbers_missing", counts.numbers_missing)
            .n("numbers_derived", counts.numbers_derived)
            .n("errors", counts.errors)
            .end(),
    );
    out.push('\n');
    (out, counts)
}
