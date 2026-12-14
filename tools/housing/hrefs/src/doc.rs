//! legalize-kr 마크다운 한 파일을 조·항·호 지도로 바꾼다. 본칙은 `## 부칙` 줄 앞까지다.

use std::collections::BTreeMap;

use crate::scan::{is_hangul, parse_frag, quote_name_ending, Unit};
use crate::Error;

pub type ArtNo = (u32, u32);
pub type ItemNo = (u32, u32);

pub const MOK_CHARS: [char; 14] = [
    '가', '나', '다', '라', '마', '바', '사', '아', '자', '차', '카', '타', '파', '하',
];

#[derive(Debug, Default, Clone)]
pub struct Para {
    pub deleted: bool,
    /// 호 번호 → 삭제 여부
    pub items: BTreeMap<ItemNo, bool>,
    /// (호 번호, 목 글자) → 삭제 여부
    pub subitems: BTreeMap<(ItemNo, char), bool>,
}

#[derive(Debug, Clone)]
pub struct Article {
    pub line: usize,
    /// 조 제목(괄호 안 글, 없으면 빈 문자열)
    pub title: String,
    /// 본문 첫 줄이 `삭제`이거나 본문이 없음
    pub deleted: bool,
    pub paras: BTreeMap<u32, Para>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loc {
    pub art: ArtNo,
    pub para: u32,
}

#[derive(Debug, Clone)]
pub struct Doc {
    /// `폴더/파일`
    pub key: String,
    pub doc_id: String,
    pub kind: String,
    pub title: String,
    pub ef_date: String,
    pub lines: Vec<String>,
    pub body_end: usize,
    pub articles: BTreeMap<ArtNo, Article>,
    /// 줄마다 속한 조·항(본칙 조문 본문 줄만 Some)
    pub line_loc: Vec<Option<Loc>>,
}

pub fn art_path(a: ArtNo) -> String {
    if a.1 == 0 {
        a.0.to_string()
    } else {
        format!("{}_{}", a.0, a.1)
    }
}

pub fn item_path(i: ItemNo) -> String {
    art_path(i)
}

pub fn art_label(a: ArtNo) -> String {
    if a.1 == 0 {
        format!("제{}조", a.0)
    } else {
        format!("제{}조의{}", a.0, a.1)
    }
}

pub fn item_label(i: ItemNo) -> String {
    if i.1 == 0 {
        format!("제{}호", i.0)
    } else {
        format!("제{}호의{}", i.0, i.1)
    }
}

/// `20261211` → `2026-12-11`
pub fn dash(d: &str) -> String {
    if d.len() == 8 && d.chars().all(|c| c.is_ascii_digit()) {
        format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8])
    } else {
        d.to_string()
    }
}

pub fn norm(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn fm_err(path: &str, msg: &str) -> Error {
    Error::FrontMatter {
        path: path.to_string(),
        msg: msg.to_string(),
    }
}

pub fn front_matter(
    path: &str,
    lines: &[String],
) -> Result<(BTreeMap<String, String>, usize), Error> {
    let first = lines
        .first()
        .map(|l| l.trim_start_matches('\u{feff}').trim());
    if first != Some("---") {
        return Err(fm_err(path, "첫 줄이 '---'가 아님"));
    }
    let mut map = BTreeMap::new();
    for (i, l) in lines.iter().enumerate().skip(1) {
        if l.trim() == "---" {
            return Ok((map, i + 1));
        }
        if l.starts_with(' ') || l.starts_with('-') {
            continue;
        }
        if let Some((k, v)) = l.split_once(':') {
            let v = v.trim().trim_matches('\'').trim_matches('"').to_string();
            map.entry(k.trim().to_string()).or_insert(v);
        }
    }
    Err(fm_err(path, "닫는 '---'가 없음"))
}

fn date8(path: &str, raw: Option<&String>) -> Result<String, Error> {
    let raw = raw.ok_or_else(|| fm_err(path, "시행일자 없음"))?;
    let d: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if d.len() != 8 {
        return Err(fm_err(path, &format!("시행일자 꼴이 이상함: {raw}")));
    }
    Ok(d)
}

fn body_end(lines: &[String], start: usize) -> usize {
    lines
        .iter()
        .enumerate()
        .skip(start)
        .find(|(_, l)| l.trim_start().starts_with("## 부칙"))
        .map(|(i, _)| i)
        .unwrap_or(lines.len())
}

/// (시행일자, 본칙 글, 부칙 글)
pub fn split_body(path: &str, text: &str) -> Result<(String, String, String), Error> {
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    let (fm, start) = front_matter(path, &lines)?;
    let date = date8(path, fm.get("시행일자"))?;
    let end = body_end(&lines, start);
    let body = lines
        .get(start..end)
        .map(|s| s.join("\n"))
        .unwrap_or_default();
    let rest = lines.get(end..).map(|s| s.join("\n")).unwrap_or_default();
    Ok((date, body, rest))
}

fn heading_art(t: &str) -> Option<(ArtNo, String)> {
    if !t.starts_with("#####") {
        return None;
    }
    let r = t.trim_start_matches('#').trim_start();
    let c: Vec<char> = r.chars().collect();
    match parse_frag(&c, 0) {
        Some((f, end)) if f.first == Unit::Jo => {
            let rest: String = c.get(end..).unwrap_or(&[]).iter().collect();
            let rest = rest.trim();
            let title = if let Some(inner) = rest.strip_prefix('(') {
                inner
                    .find(')')
                    .map(|p| inner[..p].trim().to_string())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            f.art.map(|a| (a, title))
        }
        _ => None,
    }
}

/// 조 제목 비교용 정규화: 공백 제거 후 끝의 `등` 제거.
pub fn norm_title(s: &str) -> String {
    let n = norm(s);
    n.strip_suffix('등').unwrap_or(&n).to_string()
}

pub fn circled(c: char) -> Option<u32> {
    let u = c as u32;
    match u {
        0x2460..=0x2473 => Some(u - 0x2460 + 1),
        0x3251..=0x325F => Some(u - 0x3251 + 21),
        0x32B1..=0x32BF => Some(u - 0x32B1 + 36),
        _ => None,
    }
}

fn para_marker(t: &str) -> Option<(u32, &str)> {
    let (r, bold) = match t.strip_prefix("**") {
        Some(r) => (r, true),
        None => (t, false),
    };
    let mut ch = r.chars();
    let n = circled(ch.next()?)?;
    let rest = ch.as_str();
    if bold {
        rest.strip_prefix("**").map(|x| (n, x))
    } else {
        Some((n, rest))
    }
}

fn item_marker(raw: &str) -> Option<(ItemNo, &str)> {
    let t = raw.trim_start();
    let lead = raw.len() - t.len();
    if lead == 0 || lead > 3 {
        return None;
    }
    let digits: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let n: u32 = digits.parse().ok()?;
    let mut r = &t[digits.len()..];
    let mut m = 0;
    if let Some(x) = r.strip_prefix('의') {
        let d2: String = x.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !d2.is_empty() {
            m = d2.parse().ok()?;
            r = &x[d2.len()..];
        }
    }
    let rest = r.strip_prefix("\\.").or_else(|| r.strip_prefix('.'))?;
    Some(((n, m), rest))
}

fn subitem_marker(raw: &str) -> Option<(char, &str)> {
    let t = raw.trim_start();
    let lead = raw.len() - t.len();
    if !(4..=6).contains(&lead) {
        return None;
    }
    let mut chs = t.chars();
    let ch = chs.next()?;
    if !MOK_CHARS.contains(&ch) {
        return None;
    }
    let r = chs.as_str();
    let rest = r.strip_prefix("\\.").or_else(|| r.strip_prefix('.'))?;
    Some((ch, rest))
}

impl Doc {
    /// `key` = `폴더/파일`, `doc_id` = bundle의 id(`KR:kind:법령ID:시행일자`).
    pub fn parse(key: &str, doc_id: &str, text: &str) -> Result<Doc, Error> {
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        let (fm, start) = front_matter(key, &lines)?;
        let title = fm
            .get("제목")
            .cloned()
            .ok_or_else(|| fm_err(key, "제목 없음"))?;
        let law_id = fm
            .get("법령ID")
            .cloned()
            .ok_or_else(|| fm_err(key, "법령ID 없음"))?;
        let ef_date = date8(key, fm.get("시행일자"))?;
        let parts: Vec<&str> = doc_id.split(':').collect();
        if parts.len() != 4 || parts[0] != "KR" {
            return Err(Error::Bundle(format!("{key}: id 꼴이 이상함: {doc_id}")));
        }
        let kind = match parts[1] {
            "act" | "decree" | "rule" => parts[1].to_string(),
            other => return Err(Error::Bundle(format!("{key}: 모르는 종류 {other}"))),
        };
        if parts[2] != law_id {
            return Err(fm_err(
                key,
                &format!("법령ID {law_id}가 bundle id {doc_id}와 다름"),
            ));
        }
        if parts[3] != ef_date {
            return Err(fm_err(
                key,
                &format!("시행일자 {ef_date}가 bundle id {doc_id}와 다름"),
            ));
        }
        let end = body_end(&lines, start);
        let mut articles: BTreeMap<ArtNo, Article> = BTreeMap::new();
        let mut line_loc: Vec<Option<Loc>> = vec![None; lines.len()];
        let mut cur: Option<ArtNo> = None;
        let mut cur_para = 0u32;
        let mut cur_item: Option<ItemNo> = None;
        let mut first_seen = true;
        let mut in_img = false;
        for (i, raw) in lines.iter().enumerate().take(end).skip(start) {
            let t = raw.trim();
            if in_img {
                if t.contains("</img>") {
                    in_img = false;
                }
                continue;
            }
            if t.starts_with("<img") {
                if !t.contains("</img>") {
                    in_img = true;
                }
                continue;
            }
            if t.starts_with('#') {
                cur = None;
                cur_item = None;
                if let Some((no, title)) = heading_art(t) {
                    first_seen = articles.contains_key(&no);
                    articles.entry(no).or_insert(Article {
                        line: i,
                        title,
                        deleted: true,
                        paras: BTreeMap::new(),
                    });
                    cur = Some(no);
                    cur_para = 0;
                }
                continue;
            }
            let Some(no) = cur else { continue };
            let Some(art) = articles.get_mut(&no) else {
                continue;
            };
            line_loc[i] = Some(Loc {
                art: no,
                para: cur_para,
            });
            if t.is_empty() {
                continue;
            }
            if !first_seen {
                first_seen = true;
                art.deleted = t.starts_with("삭제");
            }
            if let Some((p, rest)) = para_marker(t) {
                cur_para = p;
                cur_item = None;
                let e = art.paras.entry(p).or_default();
                e.deleted = rest.trim_start().starts_with("삭제");
                line_loc[i] = Some(Loc { art: no, para: p });
            } else if let Some((it, rest)) = item_marker(raw) {
                cur_item = Some(it);
                art.paras
                    .entry(cur_para)
                    .or_default()
                    .items
                    .insert(it, rest.trim_start().starts_with("삭제"));
            } else if let Some((mk, rest)) = subitem_marker(raw) {
                if let Some(it) = cur_item {
                    art.paras
                        .entry(cur_para)
                        .or_default()
                        .subitems
                        .insert((it, mk), rest.trim_start().starts_with("삭제"));
                }
            }
        }
        Ok(Doc {
            key: key.to_string(),
            doc_id: doc_id.to_string(),
            kind,
            title,
            ef_date,
            lines,
            body_end: end,
            articles,
            line_loc,
        })
    }

    pub fn node_id(&self, loc: Loc) -> String {
        format!("{}#{}-{}", self.doc_id, art_path(loc.art), loc.para)
    }
}

/// 본칙에 적힌 `「이름」(이하 "법"이라 한다)` 꼴의 줄임말 → 그 이름의 파일 열쇠(못 찾으면 None).
pub fn definitions(d: &Doc, titles: &BTreeMap<String, String>) -> BTreeMap<String, Option<String>> {
    let pat: Vec<char> = "(이하 \"".chars().collect();
    let mut out: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (i, loc) in d.line_loc.iter().enumerate() {
        if loc.is_none() {
            continue;
        }
        let Some(line) = d.lines.get(i) else { continue };
        let c: Vec<char> = line.chars().collect();
        let mut k = 0;
        while k + pat.len() <= c.len() {
            if c[k..k + pat.len()] != pat[..] {
                k += 1;
                continue;
            }
            let s = k + pat.len();
            let Some(e) = (s..c.len()).find(|&x| c[x] == '"') else {
                break;
            };
            let abbr: String = c[s..e].iter().collect();
            let tail: String = c[e + 1..c.len().min(e + 8)].iter().collect();
            let is_def = tail.starts_with("이라 한다") || tail.starts_with("라 한다");
            if is_def
                && !abbr.is_empty()
                && abbr.chars().count() <= 4
                && abbr.chars().all(is_hangul)
                && k > 0
                && c[k - 1] == '」'
            {
                if let Some(name) = quote_name_ending(&c, k - 1) {
                    out.entry(abbr)
                        .or_insert_with(|| titles.get(&norm(&name)).cloned());
                }
            }
            k = e + 1;
        }
    }
    out
}
