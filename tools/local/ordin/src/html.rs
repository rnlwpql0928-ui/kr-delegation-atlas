//! 원본: kr-law-atlas/tools/lawgen/src/parse.rs (Tag·tag·tag_end·normalize·scan·link를 베낌).
//! 바꾼 점: html-escape 크레이트 대신 `decode`를 손으로 쓴다(허용 의존성 serde·serde_json·sha2 밖이라서).
//! 모든 <p> 줄을 남기고(중앙 파서는 lawgen과 같은 조건으로 다시 거른다), 숨은 칸·subtit1·h2·별표 목록·감싼 div 클래스를 모은다.
//! 한 줄 글 = 그 <p>의 태그를 걷고 엔터티를 풀고, 그림은 [그림:{flSeq}]로 바꾸고, 공백류 연속을 공백 하나로 줄이고 앞뒤를 자른 것.
use crate::{Result, digits};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone)]
pub struct Tag {
    pub name: String,
    pub attrs: BTreeMap<String, String>,
    pub end: bool,
    pub empty: bool,
}

impl Tag {
    pub fn attr(&self, key: &str) -> &str {
        self.attrs.get(key).map(String::as_str).unwrap_or("")
    }
    pub fn class(&self, class: &str) -> bool {
        self.attr("class")
            .split_ascii_whitespace()
            .any(|s| s == class)
    }
}

fn entity(name: &str) -> Option<char> {
    let c = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "middot" => '\u{b7}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "hellip" => '\u{2026}',
        "times" => '\u{d7}',
        "bull" => '\u{2022}',
        "ndash" => '\u{2013}',
        "mdash" => '\u{2014}',
        _ => {
            let n = name.strip_prefix('#')?;
            let v = match n.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok()?,
                None => n.parse::<u32>().ok()?,
            };
            return char::from_u32(v);
        }
    };
    Some(c)
}

/// HTML 엔터티 풀기. 모르는 엔터티는 글자 그대로 둔다.
pub fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let semi = tail
            .char_indices()
            .take(12)
            .find(|&(_, c)| c == ';')
            .map(|(j, _)| j);
        match semi.and_then(|j| entity(&tail[1..j]).map(|c| (c, j))) {
            Some((c, j)) => {
                out.push(c);
                rest = &tail[j + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn normalize(s: &str) -> String {
    s.split(|c: char| c.is_ascii_whitespace() || c == '\u{a0}')
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn tag(raw: &str) -> Tag {
    let raw = raw.trim();
    let end = raw.starts_with('/');
    let raw = raw.trim_start_matches('/').trim_start();
    let name_end = raw
        .find(|c: char| c.is_ascii_whitespace() || c == '/')
        .unwrap_or(raw.len());
    let mut t = Tag {
        name: raw[..name_end].to_ascii_lowercase(),
        end,
        empty: raw.ends_with('/'),
        ..Default::default()
    };
    let mut rest = raw[name_end..].trim_start();
    while !rest.is_empty() && !rest.starts_with('/') {
        let n = rest
            .find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '/')
            .unwrap_or(rest.len());
        if n == 0 {
            break;
        }
        let key = rest[..n].to_ascii_lowercase();
        rest = rest[n..].trim_start();
        let mut val = "";
        if let Some(r) = rest.strip_prefix('=') {
            rest = r.trim_start();
            if rest.starts_with(['"', '\'']) {
                let q = rest.as_bytes()[0] as char;
                rest = &rest[1..];
                let v = rest.find(q).unwrap_or(rest.len());
                val = &rest[..v];
                rest = rest.get(v + 1..).unwrap_or("").trim_start();
            } else {
                let v = rest.find(char::is_whitespace).unwrap_or(rest.len());
                val = &rest[..v];
                rest = rest[v..].trim_start();
            }
        }
        t.attrs.insert(key, decode(val));
    }
    t
}

fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (Some(q), c) if q == c => quote = None,
            (None, '\'' | '"') => quote = Some(c),
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}

#[derive(Debug, Clone, Default)]
pub struct Line {
    pub index: usize,
    pub class: String,
    /// 이 <p>를 감싼 가장 가까운 div의 class(없으면 빈 글).
    pub container: String,
    pub text: String,
    pub label: String,
    pub jo: String,
    /// `<a name="J…">`(lawgen과 같음).
    pub anchor: String,
    /// `<a id="J…">`(자치법규 본문이 쓰는 꼴).
    pub anchor_id: String,
    pub data_jo: String,
    pub links: Vec<Value>,
    pub images: Vec<String>,
    pub lawcon: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Annex {
    pub title: String,
    pub byl_seq: String,
    pub fl_seq: String,
}

#[derive(Debug, Default)]
pub struct Document {
    /// `<input type="hidden" id=…>` 값. 같은 id가 또 나오면 처음 값을 둔다.
    pub inputs: BTreeMap<String, String>,
    pub lines: Vec<Line>,
    pub diagnostics: Vec<Value>,
    pub subtit1: String,
    pub h2: String,
    pub annexes: Vec<Annex>,
}

pub fn diag(d: &mut Vec<Value>, code: &str, p: usize, detail: &str) {
    d.push(json!({"code":code,"p_index":p,"detail":detail}));
}

fn args_of(script: &str, func: &str) -> Option<Vec<String>> {
    let (_, r) = script.split_once(func)?;
    Some(
        r.split(')')
            .next()?
            .split(',')
            .map(|x| x.trim().trim_matches(['\'', '"']).to_owned())
            .collect(),
    )
}

fn link(t: &Tag) -> Option<Value> {
    let script = t.attr("onclick");
    let (kind, args): (&str, Vec<String>) = if let Some(a) = args_of(script, "fncLsLawPop(") {
        ("law", a.into_iter().take(2).collect())
    } else if let Some(a) = args_of(script, "fncLsPttnLinkPop(") {
        ("delegation", a.into_iter().take(1).collect())
    } else if let Some(a) = args_of(script, "fncOrdinLawPop(") {
        ("ordin_law", a)
    } else if t.class("delegatedOrdin_link") {
        (
            "ordinance_delegation",
            args_of(script, "(").unwrap_or_default(),
        )
    } else if t.class("delegatedAdmRul_link") {
        (
            "administrative_rule_delegation",
            args_of(script, "(").unwrap_or_default(),
        )
    } else {
        return None;
    };
    Some(json!({"kind":kind,"arguments":args,"onclick":script}))
}

fn finish_line(doc: &mut Document, line: Option<Line>) {
    if let Some(mut p) = line {
        p.text = normalize(&p.text);
        p.label = normalize(&p.label);
        doc.lines.push(p);
    }
}

pub fn scan(html: &str) -> Result<Document> {
    let mut doc = Document::default();
    let mut rest = html;
    let mut current: Option<Line> = None;
    let mut label = false;
    let mut anchor = String::new();
    let mut anchor_id = String::new();
    let mut divs: Vec<(bool, String)> = Vec::new();
    let mut law_depth = 0usize;
    let mut index = 0usize;
    let mut subtit: Option<usize> = None;
    let mut in_h2 = false;
    let mut in_annex = false;
    while !rest.is_empty() {
        let i = rest.find('<').unwrap_or(rest.len());
        if i > 0 {
            let txt = decode(&rest[..i]);
            if let Some(p) = current.as_mut() {
                p.text.push_str(&txt);
                if label {
                    p.label.push_str(&txt);
                }
            }
            if subtit.is_some() {
                doc.subtit1.push_str(&txt);
            }
            if in_h2 {
                doc.h2.push_str(&txt);
            }
            if in_annex && let Some(a) = doc.annexes.last_mut() {
                a.title.push_str(&txt);
            }
        }
        rest = &rest[i..];
        if rest.is_empty() {
            break;
        }
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.split_once("-->").ok_or("unclosed HTML comment")?.1;
            continue;
        }
        let Some(end) = tag_end(&rest[1..]) else {
            return Err("unclosed HTML tag".into());
        };
        let t = tag(&rest[1..end + 1]);
        rest = &rest[end + 2..];
        if !t.end && (t.name == "script" || t.name == "style") {
            let closing = format!("</{}", t.name);
            rest = rest
                .get(rest.find(&closing).ok_or("unclosed raw HTML element")?..)
                .ok_or("invalid raw HTML element")?;
            continue;
        }
        match (t.name.as_str(), t.end) {
            ("div", false) if !t.empty => {
                let is_law = t.class("lawcon");
                if is_law {
                    law_depth += 1;
                }
                divs.push((is_law, t.attr("class").to_owned()));
                if t.class("subtit1") && subtit.is_none() {
                    subtit = Some(divs.len());
                }
                if t.class("d_cont_bx") {
                    let byl = t.attr("id").strip_prefix("svByl").unwrap_or("");
                    let name = t.attr("name");
                    if digits(name)
                        && let Some(a) = doc.annexes.iter_mut().rev().find(|a| a.byl_seq == byl)
                    {
                        a.fl_seq = name.to_owned();
                    }
                }
            }
            ("div", true) => {
                if subtit == Some(divs.len()) {
                    subtit = None;
                }
                if let Some((true, _)) = divs.pop() {
                    law_depth = law_depth.saturating_sub(1);
                    if current.is_some() {
                        diag(
                            &mut doc.diagnostics,
                            "unclosed_p",
                            index,
                            "lawcon closed before p",
                        );
                        finish_line(&mut doc, current.take());
                    }
                }
            }
            ("p", false) => {
                if current.is_some() {
                    diag(
                        &mut doc.diagnostics,
                        "unclosed_p",
                        index,
                        "new p before prior close",
                    );
                    finish_line(&mut doc, current.take());
                }
                index += 1;
                label = false;
                let container = divs
                    .iter()
                    .rev()
                    .find(|(_, c)| !c.is_empty())
                    .map(|(_, c)| c.clone())
                    .unwrap_or_default();
                current = Some(Line {
                    index,
                    class: t.attr("class").to_owned(),
                    container,
                    anchor: anchor.clone(),
                    anchor_id: anchor_id.clone(),
                    data_jo: t.attr("data-joidfull").to_owned(),
                    lawcon: law_depth > 0,
                    ..Default::default()
                });
            }
            ("p", true) => {
                finish_line(&mut doc, current.take());
                label = false;
            }
            ("input", false) => {
                let id = t.attr("id");
                if t.attr("type") == "hidden" && !id.is_empty() {
                    doc.inputs
                        .entry(id.to_owned())
                        .or_insert_with(|| t.attr("value").to_owned());
                }
                if t.attr("name") == "joNoList"
                    && let Some(p) = current.as_mut()
                {
                    p.jo = t.attr("value").to_owned();
                }
            }
            ("label", end) => label = !end,
            ("h2", end) => in_h2 = !end && doc.h2.is_empty(),
            ("a", false) => {
                if t.attr("name").starts_with('J') {
                    anchor = t.attr("name").to_owned();
                }
                if t.attr("id").starts_with('J') {
                    anchor_id = t.attr("id").to_owned();
                }
                if let Some(p) = current.as_mut()
                    && let Some(l) = link(&t)
                {
                    p.links.push(l);
                }
                if t.class("blu")
                    && let Some(a) = args_of(t.attr("onclick"), "bylInfoDiv(")
                {
                    doc.annexes.push(Annex {
                        byl_seq: a.into_iter().next().unwrap_or_default(),
                        ..Default::default()
                    });
                    in_annex = true;
                } else if current.is_none()
                    && let Some((_, tail)) = t.attr("href").split_once("flSeq=")
                    && let Some(last) = doc.annexes.last_mut()
                    && last.fl_seq.is_empty()
                {
                    let id = tail.split(['&', '#']).next().unwrap_or("");
                    if digits(id) {
                        last.fl_seq = id.to_owned();
                    }
                }
            }
            ("a", true) => in_annex = false,
            ("img", false) => {
                if let Some(p) = current.as_mut() {
                    if let Some((_, tail)) = t.attr("src").split_once("flSeq=") {
                        let id = tail.split(['&', '#']).next().unwrap_or("");
                        if digits(id) {
                            p.text.push_str(&format!("[그림:{id}]"));
                            p.images.push(id.to_owned());
                        } else {
                            diag(
                                &mut doc.diagnostics,
                                "image_missing_flseq",
                                p.index,
                                t.attr("src"),
                            );
                        }
                    } else if p.lawcon {
                        diag(
                            &mut doc.diagnostics,
                            "image_missing_flseq",
                            p.index,
                            t.attr("src"),
                        );
                    }
                }
            }
            _ => {}
        }
    }
    if current.is_some() {
        diag(&mut doc.diagnostics, "unclosed_p", index, "end of HTML");
        finish_line(&mut doc, current.take());
    }
    if law_depth != 0 {
        diag(
            &mut doc.diagnostics,
            "unclosed_lawcon",
            index,
            "end of HTML",
        );
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_entities_and_unknown() {
        assert_eq!(
            decode("&lt;개정 2023.3.2.&gt; &amp; &#8220;x&#x201D;"),
            "<개정 2023.3.2.> & “x”"
        );
        assert_eq!(decode("a & b &zz; &"), "a & b &zz; &");
    }

    #[test]
    fn scan_collects_header_fields() {
        let html = r#"<input type="hidden" id="ordinId" value="2145180" /><input type="hidden" id="ordinId" value="1" />
<h2>시험 조례</h2><div class="subtit1">[시행 2026. 2. 27.] [가조례 제1호, 2026. 2. 27., 제정]</div>
<div class="cont_subtit"><p>서울특별시 광진구(과), 02</p></div>
<a class="blu" onclick="bylInfoDiv('22');"> [별표 1] 표 </a><a href="flDownload.do?flSeq=33&amp;x=1">h</a><div class="d_cont_bx" id="svByl22" name="44"></div>"#;
        let doc = scan(html).expect("scan");
        assert_eq!(
            doc.inputs.get("ordinId").map(String::as_str),
            Some("2145180")
        );
        assert_eq!(normalize(&doc.h2), "시험 조례");
        assert!(doc.subtit1.contains("[시행 2026. 2. 27.]"));
        assert_eq!(doc.lines[0].container, "cont_subtit");
        assert_eq!(doc.annexes.len(), 1);
        assert_eq!(normalize(&doc.annexes[0].title), "[별표 1] 표");
        assert_eq!(doc.annexes[0].byl_seq, "22");
        assert_eq!(doc.annexes[0].fl_seq, "44");
    }

    #[test]
    fn malformed_html_is_error_not_panic() {
        assert!(scan("<p class=\"x").is_err());
        assert!(scan("<!-- open").is_err());
        assert!(scan("").is_ok());
    }
}
