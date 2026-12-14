use std::collections::BTreeMap;

use crate::id::{circled_para_num, format_node_id, validate_doc_id, MOK_CHARS};
use crate::sha256::sha256_hex;

pub type ArtNo = (u32, u32);
pub type ItemNo = (u32, u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loc {
    pub art: ArtNo,
    pub para: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Para {
    pub deleted: bool,
    pub items: BTreeMap<ItemNo, bool>,
    pub subitems: BTreeMap<(ItemNo, char), bool>,
}

#[derive(Debug, Clone, Default)]
pub struct Article {
    pub title: String,
    pub deleted: bool,
    pub paras: BTreeMap<u32, Para>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByeolpyoEntry {
    pub num: String,
    pub title: String,
    pub byl_seq: String,
}

#[derive(Debug, Clone)]
pub struct Doc {
    pub key: String,
    pub doc_id: String,
    pub kind: String,
    pub law_id: String,
    pub mst: String,
    pub ef_yd: String,
    pub title: String,
    pub family: String,
    pub rule_form: String,
    pub source_sha256: String,
    pub lines: Vec<String>,
    pub line_loc: Vec<Option<Loc>>,
    pub articles: BTreeMap<ArtNo, Article>,
    pub buchik_text: String,
    pub byeolpyo: Vec<ByeolpyoEntry>,
}

impl Doc {
    pub fn node_id(&self, loc: Loc) -> Result<String, String> {
        format_node_id(&self.doc_id, loc.art, Some(loc.para), None, None)
    }
}

pub fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, 'ㆍ' | '·' | ',' | '.' | '「' | '」'))
        .collect()
}

pub fn norm_title(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, 'ㆍ' | '·' | ',' | '.' | '등'))
        .collect()
}

pub fn strip_scripts_and_styles(raw: &str) -> String {
    let mut s = raw.to_string();
    for tag in ["script", "style"] {
        let open_pat = format!("<{tag}");
        let close_pat = format!("</{tag}>");
        loop {
            let lower = s.to_ascii_lowercase();
            let Some(start) = lower.find(&open_pat) else {
                break;
            };
            let end = lower[start..]
                .find(&close_pat)
                .map_or(s.len(), |rel| start + rel + close_pat.len());
            s.replace_range(start..end, "");
        }
    }
    s
}

pub fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(semi) = bytes[i + 1..bytes.len().min(i + 12)]
                .iter()
                .position(|&b| b == b';')
            {
                let entity = &s[i + 1..i + 1 + semi];
                let decoded = match entity {
                    "nbsp" => Some(" ".to_string()),
                    "amp" => Some("&".to_string()),
                    "lt" => Some("<".to_string()),
                    "gt" => Some(">".to_string()),
                    "quot" => Some("\"".to_string()),
                    "apos" => Some("'".to_string()),
                    "middot" => Some("·".to_string()),
                    "ldquo" => Some("“".to_string()),
                    "rdquo" => Some("”".to_string()),
                    _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                        u32::from_str_radix(&entity[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                            .map(|c| c.to_string())
                    }
                    _ if entity.starts_with('#') => entity[1..]
                        .parse::<u32>()
                        .ok()
                        .and_then(char::from_u32)
                        .map(|c| c.to_string()),
                    _ => None,
                };
                if let Some(rep) = decoded {
                    out.push_str(&rep);
                    i += semi + 2;
                    continue;
                }
            }
        }
        let Some(ch) = s[i..].chars().next() else {
            break;
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn starts_ascii_ci(s: &str, pat: &str) -> bool {
    s.len() >= pat.len()
        && s.is_char_boundary(pat.len())
        && s[..pat.len()].eq_ignore_ascii_case(pat)
}

pub fn html_to_clean_lines(section_html: &str) -> Vec<String> {
    let cleaned = strip_scripts_and_styles(section_html);
    let mut raw_text = String::with_capacity(cleaned.len() / 2);
    let bytes = cleaned.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            let rest = &cleaned[i..];
            if rest.starts_with("<!--") {
                if let Some(end) = rest.find("-->") {
                    i += end + 3;
                    continue;
                }
                i += 4;
                continue;
            }
            let next_b = bytes.get(i + 1).copied().unwrap_or(0);
            if next_b.is_ascii_alphabetic() || next_b == b'/' {
                let is_break = starts_ascii_ci(rest, "<br")
                    || starts_ascii_ci(rest, "</p")
                    || starts_ascii_ci(rest, "</div")
                    || starts_ascii_ci(rest, "</li")
                    || starts_ascii_ci(rest, "</tr")
                    || starts_ascii_ci(rest, "</h1")
                    || starts_ascii_ci(rest, "</h2")
                    || starts_ascii_ci(rest, "</h3")
                    || starts_ascii_ci(rest, "</h4")
                    || starts_ascii_ci(rest, "</h5")
                    || starts_ascii_ci(rest, "</h6")
                    || starts_ascii_ci(rest, "<p ")
                    || starts_ascii_ci(rest, "<p>");

                let is_img_open = starts_ascii_ci(rest, "<img")
                    && bytes
                        .get(i + 4)
                        .is_some_and(|&b| matches!(b, b' ' | b'\t' | b'/' | b'>' | b'\r' | b'\n'));

                let mut j = i + 1;
                let mut closed = false;
                while j < bytes.len() {
                    let b = bytes[j];
                    if b == b'>' {
                        closed = true;
                        j += 1;
                        break;
                    }
                    if b == b'\n' || b == b'<' {
                        break;
                    }
                    j += 1;
                }

                if is_img_open && closed {
                    let tag_slice = &cleaned[i..j];
                    let self_closed = tag_slice.trim_end().ends_with("/>");
                    if !self_closed {
                        let after = &cleaned[j..];
                        let after_lower = after.to_ascii_lowercase();
                        if let Some(close_img) = after_lower.find("</img>") {
                            let inner = &after[..close_img];
                            if !inner.contains("<p ")
                                && !inner.contains("<div ")
                                && !inner.contains("class=\"pty1_")
                            {
                                i = j + close_img + "</img>".len();
                                raw_text.push(' ');
                                continue;
                            }
                        }
                    }
                }

                if is_break {
                    raw_text.push('\n');
                }
                i = j;
                continue;
            }
        }
        let Some(ch) = cleaned[i..].chars().next() else {
            break;
        };
        raw_text.push(ch);
        i += ch.len_utf8();
    }

    let decoded = decode_entities(&raw_text);
    let mut lines = Vec::new();
    for ln in decoded.lines() {
        let mut collapsed = String::new();
        let mut prev_space = true;
        for ch in ln.chars() {
            if ch.is_whitespace() || ch == '\u{00a0}' {
                if !prev_space {
                    collapsed.push(' ');
                    prev_space = true;
                }
            } else {
                collapsed.push(ch);
                prev_space = false;
            }
        }
        let trimmed = collapsed.trim().to_string();
        if !trimmed.is_empty() {
            lines.push(trimmed);
        }
    }
    lines
}

pub fn split_sections(raw_html: &str) -> (&str, &str, &str) {
    let ar_idx = ["id=\"arDivArea\"", "<!-- 부칙 영역 시작 -->", "<!-- 부칙"]
        .iter()
        .filter_map(|m| raw_html.find(m))
        .min();
    let byl_idx = ["id=\"bylDivArea\"", "<!-- 별표"]
        .iter()
        .filter_map(|m| raw_html.find(m))
        .min();

    let main_end = match (ar_idx, byl_idx) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        (None, None) => raw_html.len(),
    };
    let main_html = &raw_html[..main_end];
    let buchik_html = match (ar_idx, byl_idx) {
        (Some(a), Some(b)) if a < b => &raw_html[a..b],
        (Some(a), None) => &raw_html[a..],
        _ => "",
    };
    let byl_html = byl_idx.map_or("", |b| &raw_html[b..]);
    (main_html, buchik_html, byl_html)
}

fn floor_char_boundary(s: &str, max_bytes: usize) -> usize {
    let mut end = s.len().min(max_bytes);
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    end
}

pub fn extract_byeolpyo_list(byl_html: &str) -> Vec<ByeolpyoEntry> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut pos = 0;
    while let Some(rel) = byl_html[pos..].find("[별표") {
        let start = pos + rel;
        let slice = &byl_html[start..];
        let Some(rb) = slice.find(']') else {
            pos = start + "[별표".len();
            continue;
        };
        let num_raw = slice["[별표".len()..rb].trim();
        let after = &slice[rb + 1..];
        let title_end = after
            .find("</a>")
            .unwrap_or_else(|| floor_char_boundary(after, 200));
        let title = decode_entities(&after[..title_end])
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let window = &after[..floor_char_boundary(after, 900)];
        let byl_seq = window
            .find("bylSeq=")
            .map(|p| {
                window[p + 7..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
            })
            .unwrap_or_default();
        if !num_raw.is_empty() && !byl_seq.is_empty() && seen.insert(num_raw.to_string()) {
            out.push(ByeolpyoEntry {
                num: num_raw.to_string(),
                title,
                byl_seq,
            });
        }
        pos = start + rb + 1;
    }
    out
}

fn parse_u32_prefix(chars: &[char], start: usize) -> Option<(u32, usize)> {
    let mut i = start;
    let mut v = 0u32;
    while let Some(d) = chars.get(i).and_then(|c| c.to_digit(10)) {
        v = v.checked_mul(10)?.checked_add(d)?;
        i += 1;
    }
    if i == start {
        None
    } else {
        Some((v, i))
    }
}

fn parse_branch_num(chars: &[char], start: usize) -> Option<((u32, u32), usize)> {
    let (main, mut i) = parse_u32_prefix(chars, start)?;
    let mut sub = 0u32;
    if chars.get(i) == Some(&'의') {
        if let Some((m, j)) = parse_u32_prefix(chars, i + 1) {
            sub = m;
            i = j;
        }
    }
    Some(((main, sub), i))
}

fn parse_article_head(line: &str) -> Option<(ArtNo, String, String)> {
    let c: Vec<char> = line.chars().collect();
    if c.first() != Some(&'제') {
        return None;
    }
    let (main, mut i) = parse_u32_prefix(&c, 1)?;
    if c.get(i) != Some(&'조') {
        return None;
    }
    i += 1;
    let mut sub = 0u32;
    if c.get(i) == Some(&'의') {
        if let Some((m, j)) = parse_u32_prefix(&c, i + 1) {
            sub = m;
            i = j;
        }
    }
    while c.get(i) == Some(&' ') {
        i += 1;
    }
    let mut title = String::new();
    if c.get(i) == Some(&'(') {
        let mut depth = 0u32;
        let start = i + 1;
        let mut end = None;
        for (k, &ch) in c.iter().enumerate().skip(i) {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        end = Some(k);
                        break;
                    }
                }
                _ => {}
            }
        }
        let close = end?;
        title = c[start..close]
            .iter()
            .collect::<String>()
            .trim()
            .to_string();
        i = close + 1;
    } else {
        let rest: String = c[i..].iter().collect();
        if !rest.starts_with("삭제") {
            return None;
        }
    }
    while c.get(i) == Some(&' ') {
        i += 1;
    }
    let rest: String = c[i..].iter().collect();
    Some(((main, sub), title, rest))
}

fn parse_bare_article_head(line: &str) -> Option<ArtNo> {
    let c: Vec<char> = line.trim().chars().collect();
    if c.first() != Some(&'제') {
        return None;
    }
    let (main, mut i) = parse_u32_prefix(&c, 1)?;
    if c.get(i) != Some(&'조') {
        return None;
    }
    i += 1;
    let mut sub = 0u32;
    if c.get(i) == Some(&'의') {
        if let Some((m, j)) = parse_u32_prefix(&c, i + 1) {
            sub = m;
            i = j;
        }
    }
    if i == c.len() {
        Some((main, sub))
    } else {
        None
    }
}

fn is_deleted_marker(rest: &str) -> bool {
    let t = rest.trim();
    t == "삭제" || t.starts_with("삭제 ") || t.starts_with("삭제<") || t.starts_with("삭제.")
}

fn is_next_line_moved_or_deleted(next_line: &str) -> bool {
    let t = next_line.trim();
    is_deleted_marker(t)
        || (t.starts_with("[종전 ") && (t.contains("이동") || t.contains("삭제")))
        || t.starts_with("[삭제")
}

fn parse_item_prefix(line: &str) -> Option<(ItemNo, String)> {
    let c: Vec<char> = line.chars().collect();
    let (num, i) = parse_branch_num(&c, 0)?;
    if num.0 == 0 || num.0 > 999 || c.get(i) != Some(&'.') {
        return None;
    }
    if c.get(i + 1).is_some_and(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let rest: String = c[i + 1..].iter().collect();
    Some((num, rest.trim().to_string()))
}

fn parse_subitem_prefix(line: &str) -> Option<(char, String)> {
    let c: Vec<char> = line.chars().collect();
    let &ch = c.first()?;
    if !MOK_CHARS.contains(&ch) {
        return None;
    }
    if c.get(1) != Some(&'.') {
        return None;
    }
    let rest: String = c[2..].iter().collect();
    Some((ch, rest.trim().to_string()))
}

#[allow(clippy::too_many_arguments)]
pub fn parse_html_doc(
    key: &str,
    doc_id: &str,
    kind: &str,
    law_id: &str,
    mst: &str,
    ef_yd: &str,
    title: &str,
    raw_bytes: &[u8],
) -> Result<Doc, String> {
    parse_html_doc_with_family(
        key, doc_id, kind, law_id, mst, ef_yd, title, title, "", raw_bytes,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn parse_html_doc_with_family(
    key: &str,
    doc_id: &str,
    kind: &str,
    law_id: &str,
    mst: &str,
    ef_yd: &str,
    title: &str,
    family: &str,
    rule_form: &str,
    raw_bytes: &[u8],
) -> Result<Doc, String> {
    validate_doc_id(doc_id)?;
    let source_sha256 = sha256_hex(raw_bytes);
    let raw_html = String::from_utf8_lossy(raw_bytes);
    let (main_html, buchik_html, byl_html) = split_sections(&raw_html);

    let lines = html_to_clean_lines(main_html);
    let buchik_text = html_to_clean_lines(buchik_html).join("\n");
    let byeolpyo = extract_byeolpyo_list(byl_html);

    let mut line_loc = Vec::with_capacity(lines.len());
    let mut articles: BTreeMap<ArtNo, Article> = BTreeMap::new();
    let mut cur_art: Option<ArtNo> = None;
    let mut cur_para: u32 = 0;
    let mut cur_item: Option<ItemNo> = None;

    for (idx, ln) in lines.iter().enumerate() {
        if let Some((art_no, art_title, rest)) = parse_article_head(ln) {
            cur_art = Some(art_no);
            cur_item = None;
            let art_deleted = is_deleted_marker(&rest);
            let entry = articles.entry(art_no).or_default();
            if entry.title.is_empty() {
                entry.title = art_title;
            }
            if art_deleted {
                entry.deleted = true;
                cur_para = 0;
            } else if let Some(first_ch) = rest.chars().next() {
                if let Some(pnum) = circled_para_num(first_ch) {
                    cur_para = pnum;
                    let after_p = rest[first_ch.len_utf8()..].trim();
                    let p_del = is_deleted_marker(after_p);
                    let p = entry.paras.entry(pnum).or_default();
                    if p_del {
                        p.deleted = true;
                    }
                } else {
                    cur_para = 0;
                    entry.paras.entry(0).or_default();
                }
            } else {
                cur_para = 0;
                entry.paras.entry(0).or_default();
            }
            line_loc.push(Some(Loc {
                art: art_no,
                para: cur_para,
            }));
            continue;
        }

        if let Some(art_no) = parse_bare_article_head(ln) {
            if lines
                .get(idx + 1)
                .is_some_and(|nx| is_next_line_moved_or_deleted(nx))
            {
                cur_art = Some(art_no);
                cur_para = 0;
                cur_item = None;
                let entry = articles.entry(art_no).or_default();
                entry.deleted = true;
                line_loc.push(Some(Loc {
                    art: art_no,
                    para: 0,
                }));
                continue;
            }
        }

        let Some(art_no) = cur_art else {
            line_loc.push(None);
            continue;
        };

        if let Some(first_ch) = ln.chars().next() {
            if let Some(pnum) = circled_para_num(first_ch) {
                cur_para = pnum;
                cur_item = None;
                let after_p = ln[first_ch.len_utf8()..].trim();
                let p_del = is_deleted_marker(after_p);
                let art = articles.entry(art_no).or_default();
                let p = art.paras.entry(pnum).or_default();
                if p_del {
                    p.deleted = true;
                }
                line_loc.push(Some(Loc {
                    art: art_no,
                    para: cur_para,
                }));
                continue;
            }
        }

        if let Some((item_no, rest)) = parse_item_prefix(ln) {
            cur_item = Some(item_no);
            let i_del = is_deleted_marker(&rest);
            let art = articles.entry(art_no).or_default();
            let p = art.paras.entry(cur_para).or_default();
            p.items.insert(item_no, i_del);
            line_loc.push(Some(Loc {
                art: art_no,
                para: cur_para,
            }));
            continue;
        }

        if let Some((mk, rest)) = parse_subitem_prefix(ln) {
            if let Some(it) = cur_item {
                let m_del = is_deleted_marker(&rest);
                let art = articles.entry(art_no).or_default();
                let p = art.paras.entry(cur_para).or_default();
                p.subitems.insert((it, mk), m_del);
            }
            line_loc.push(Some(Loc {
                art: art_no,
                para: cur_para,
            }));
            continue;
        }

        line_loc.push(Some(Loc {
            art: art_no,
            para: cur_para,
        }));
    }

    Ok(Doc {
        key: key.to_string(),
        doc_id: doc_id.to_string(),
        kind: kind.to_string(),
        law_id: law_id.to_string(),
        mst: mst.to_string(),
        ef_yd: ef_yd.to_string(),
        title: title.to_string(),
        family: family.to_string(),
        rule_form: rule_form.to_string(),
        source_sha256,
        lines,
        line_loc,
        articles,
        buchik_text,
        byeolpyo,
    })
}

pub fn definitions(
    doc: &Doc,
    titles: &BTreeMap<String, String>,
) -> BTreeMap<String, Option<String>> {
    let mut defs: BTreeMap<String, Option<String>> = BTreeMap::new();
    for line in &doc.lines {
        let c: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < c.len() {
            if c[i] == '「' {
                if let Some(close_rel) = c[i + 1..].iter().position(|&ch| ch == '」') {
                    let close = i + 1 + close_rel;
                    let law_name: String = c[i + 1..close].iter().collect();
                    let after: String = c[close + 1..].iter().take(48).collect();
                    let trimmed = after.trim_start();
                    if let Some(paren_start) = trimmed.strip_prefix("(이하") {
                        if let Some(abbr) = extract_quoted_abbr(paren_start) {
                            let resolved = titles.get(&norm(&law_name)).cloned();
                            defs.entry(abbr).or_insert(resolved);
                        }
                    }
                    i = close + 1;
                    continue;
                }
            }
            i += 1;
        }
    }
    defs
}

fn extract_quoted_abbr(s: &str) -> Option<String> {
    let quotes = [('"', '"'), ('“', '”'), ('\'', '\'')];
    for (open, close) in quotes {
        if let Some(pos) = s.find(open) {
            let rest = &s[pos + open.len_utf8()..];
            if let Some(end) = rest.find(close) {
                let tok = rest[..end].trim();
                let after = &rest[end + close.len_utf8()..];
                if !tok.is_empty()
                    && (after.starts_with("이라 한다") || after.starts_with("라 한다"))
                {
                    return Some(tok.to_string());
                }
            }
        }
    }
    None
}
