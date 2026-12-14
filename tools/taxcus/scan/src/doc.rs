//! legalize-kr 마크다운 한 파일을 읽어 YAML 머리, 조·항·호·목 뼈대, 줄마다 자리를 만든다.
//! 본문은 `## 부칙` 앞까지다.

use crate::util::{circled_para_num, read_text, strip_tags, Error, Pat, Result};
use std::path::Path;

/// 조·호·목 번호. `제5조의2` → (5, 2), `제5조` → (5, 0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Num {
    pub main: u32,
    pub sub: u32,
}

impl Num {
    pub fn new(main: u32, sub: u32) -> Self {
        Num { main, sub }
    }
    pub fn jo(&self) -> String {
        if self.sub == 0 {
            format!("제{}조", self.main)
        } else {
            format!("제{}조의{}", self.main, self.sub)
        }
    }
    pub fn ho(&self) -> String {
        if self.sub == 0 {
            format!("제{}호", self.main)
        } else {
            format!("제{}호의{}", self.main, self.sub)
        }
    }
    /// `spec/ids.md`의 번호 칸: `12`, 가지번호는 `12_3`.
    pub fn id(&self) -> String {
        if self.sub == 0 {
            self.main.to_string()
        } else {
            format!("{}_{}", self.main, self.sub)
        }
    }
}

/// `spec/ids.md` 꼴 노드 id: `{법령 id}#{조}[-{항}[-{호}[-{목}]]]`.
/// 항·호가 모두 없으면 조 노드다. 항 없이 호를 가리키면 항 0이다. 호 없이 목은 붙이지 않는다.
pub fn node_join(
    law_node: &str,
    art: Num,
    para: Option<u32>,
    item: Option<Num>,
    mok: Option<Num>,
) -> String {
    let mut s = format!("{law_node}#{}", art.id());
    if para.is_none() && item.is_none() {
        return s;
    }
    s.push('-');
    s.push_str(&para.unwrap_or(0).to_string());
    if let Some(it) = item {
        s.push('-');
        s.push_str(&it.id());
        if let Some(m) = mok {
            s.push('-');
            s.push_str(&m.id());
        }
    }
    s
}

/// 목 글자 차례(가=1 …). 이 표에 없는 글자는 번호를 지어내지 않는다.
const MOK_ORDER: [char; 28] = [
    '가', '나', '다', '라', '마', '바', '사', '아', '자', '차', '카', '타', '파', '하', '거', '너',
    '더', '러', '머', '버', '서', '어', '저', '처', '커', '터', '퍼', '허',
];

fn mok_num(ch: char) -> Option<u32> {
    MOK_ORDER
        .iter()
        .position(|&c| c == ch)
        .and_then(|i| u32::try_from(i + 1).ok())
}

#[derive(Clone, Debug)]
pub struct Attachment {
    pub kind: String,
    pub title: String,
}

#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub title: String,
    pub mst: String,
    pub law_id: String,
    pub prom_date: String,
    pub attachments: Vec<Attachment>,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub num: Num,
    pub line: usize,
    pub deleted: bool,
}

#[derive(Clone, Debug)]
pub struct Para {
    pub num: u32,
    pub line: usize,
    pub deleted: bool,
    pub items: Vec<Item>,
    pub list_intro: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Article {
    pub num: Num,
    pub title: Option<String>,
    pub line: usize,
    pub deleted: bool,
    pub paras: Vec<Para>,
    pub items: Vec<Item>,
    pub list_intro: Option<usize>,
}

/// 한 줄이 어느 조·항·호·목 안에 있는지(색인, 목은 번호).
#[derive(Clone, Copy, Debug, Default)]
pub struct Ctx {
    pub art: Option<usize>,
    pub para: Option<usize>,
    pub item: Option<usize>,
    pub mok: Option<Num>,
}

#[derive(Clone, Debug)]
pub struct Doc {
    pub rel_path: String,
    pub meta: Meta,
    pub lines: Vec<String>,
    pub body_start: usize,
    pub body_end: usize,
    pub articles: Vec<Article>,
    pub ctx: Vec<Ctx>,
    /// `<img ...> ... </img>` 수식·표 블록 안의 줄.
    pub in_img: Vec<bool>,
    /// `[법률 제...` 여러 줄 부칙·연혁 주석 블록 안의 줄.
    pub skipped: Vec<bool>,
}

impl Doc {
    pub fn article(&self, n: Num) -> Option<&Article> {
        self.articles.iter().find(|a| a.num == n)
    }

    pub fn line(&self, idx: usize) -> &str {
        self.lines.get(idx).map(|s| s.as_str()).unwrap_or("")
    }

    /// 그 줄이 든 가장 깊은 자리의 노드 id(`spec/ids.md`).
    /// 조 머리 줄은 `#5`, 항 없는 조의 글은 `#5-0`, 그 아래 호는 `#5-0-3`, 목은 `#5-2-3-1`.
    /// 조 밖 줄은 법령 판 id 그대로다.
    pub fn node_path(&self, law_node: &str, idx: usize) -> String {
        let c = self.ctx.get(idx).copied().unwrap_or_default();
        let Some(a) = c.art.and_then(|ai| self.articles.get(ai)) else {
            return law_node.to_string();
        };
        if a.line == idx + 1 {
            return node_join(law_node, a.num, None, None, None);
        }
        let (para, items) = match c.para.and_then(|pi| a.paras.get(pi)) {
            Some(pa) => (pa.num, pa.items.as_slice()),
            None => (0, a.items.as_slice()),
        };
        let item = c.item.and_then(|ii| items.get(ii)).map(|it| it.num);
        node_join(law_node, a.num, Some(para), item, c.mok)
    }
}

pub fn load_doc(p: &Pat, path: &Path, rel: &str) -> Result<Doc> {
    let text = read_text(path)?;
    parse_doc(p, rel, &text)
}

fn is_deleted(p: &Pat, s: &str) -> bool {
    strip_tags(p, s).trim() == "삭제"
}

fn is_buchik_head(l: &str) -> bool {
    let t = l.trim();
    t.starts_with('#') && t.trim_start_matches('#').trim().starts_with("부칙")
}

fn cap_u32(c: &regex::Captures, i: usize) -> u32 {
    c.get(i)
        .and_then(|m| m.as_str().parse::<u32>().ok())
        .unwrap_or(0)
}

pub fn parse_doc(p: &Pat, rel_path: &str, text: &str) -> Result<Doc> {
    let perr = |m: &str| Error::Parse {
        what: rel_path.to_string(),
        msg: m.to_string(),
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.trim().is_empty() {
        return Err(perr("빈 파일"));
    }
    let lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    let first = lines
        .iter()
        .position(|l| !l.trim().is_empty())
        .ok_or_else(|| perr("빈 파일"))?;
    if lines[first].trim() != "---" {
        return Err(perr("YAML 머리 없음"));
    }
    let close = lines
        .iter()
        .enumerate()
        .skip(first + 1)
        .find(|(_, l)| l.trim() == "---")
        .map(|(i, _)| i)
        .ok_or_else(|| perr("YAML 머리가 닫히지 않음"))?;
    let meta = parse_meta(&lines[first + 1..close]);
    if meta.title.is_empty() || meta.mst.is_empty() || meta.law_id.is_empty() {
        return Err(perr("YAML에 제목·법령MST·법령ID 중 빠진 칸"));
    }
    let body_start = close + 1;
    let body_end = (body_start..lines.len())
        .find(|&i| is_buchik_head(&lines[i]))
        .unwrap_or(lines.len());

    let mut articles: Vec<Article> = Vec::new();
    let mut ctx = vec![Ctx::default(); lines.len()];
    let mut in_img = vec![false; lines.len()];
    let mut skipped = vec![false; lines.len()];
    let mut cur_art: Option<usize> = None;
    let mut cur_para: Option<usize> = None;
    let mut cur_item: Option<usize> = None;
    let mut cur_mok: Option<Num> = None;
    let mut lead: Vec<String> = Vec::new();
    let mut in_img_block = false;
    let mut in_ho_table = false;
    let mut in_heavy_table = false;
    let mut skip_bracket_until: Option<usize> = None;

    for (i, raw) in lines.iter().enumerate().take(body_end).skip(body_start) {
        let t = raw.trim();
        let ln = i + 1;
        if t.starts_with('#') {
            if let Some(ai) = cur_art {
                finish_article(&mut articles[ai], &lead);
            }
            lead.clear();
            cur_para = None;
            cur_item = None;
            cur_mok = None;
            cur_art = None;
            in_img_block = false;
            in_ho_table = false;
            in_heavy_table = false;
            skip_bracket_until = None;
            if let Some(c) = p.art_head.captures(t) {
                let title = c
                    .get(3)
                    .map(|m| m.as_str().trim().to_string())
                    .filter(|s| !s.is_empty());
                articles.push(Article {
                    num: Num::new(cap_u32(&c, 1), cap_u32(&c, 2)),
                    title,
                    line: ln,
                    deleted: false,
                    paras: Vec::new(),
                    items: Vec::new(),
                    list_intro: None,
                });
                cur_art = Some(articles.len() - 1);
            }
            ctx[i] = Ctx {
                art: cur_art,
                para: None,
                item: None,
                mok: None,
            };
            continue;
        }
        let Some(ai) = cur_art else {
            continue;
        };
        if let Some(end) = skip_bracket_until {
            skipped[i] = true;
            if i >= end {
                skip_bracket_until = None;
            }
            ctx[i] = Ctx {
                art: Some(ai),
                para: cur_para,
                item: cur_item,
                mok: cur_mok,
            };
            continue;
        }
        // 여러 줄 `[법률 제... < 아 래 > ...]` 부칙·유예 주석 블록은 닫는 `]`가 200줄 안에 있을 때만 건너뛴다.
        if p.bracket_block_start.is_match(t) {
            let bal = bracket_delta(t);
            if bal > 0 {
                if let Some(end) = find_bracket_close(&lines, i, body_end, 200) {
                    skipped[i] = true;
                    skip_bracket_until = Some(end);
                    ctx[i] = Ctx {
                        art: Some(ai),
                        para: cur_para,
                        item: cur_item,
                        mok: cur_mok,
                    };
                    continue;
                }
            }
        }
        // `<img ...> ... </img>` 및 자체 종결 `<img .../>` 구간 표시(표 줄의 호 파싱은 그대로 수행).
        // `<img` 앞에 본문 문장이 있으면(`**①** 법 제74조에 따라 ... <img alt=...`) 해당 줄의 앞 본문은 스캔 대상에 남긴다.
        // `</img>` 닫힘 태그가 뒤따르지 않는 HTML void `<img ...>`는 다음 항까지 블록으로 삼키지 않는다.
        let starts_img = t.contains("<img ") || t.starts_with("<img>");
        let ends_img = t.contains("</img>") || (starts_img && t.contains("/>"));
        if starts_img {
            let has_prose_before = !t.split("<img").next().unwrap_or("").trim().is_empty();
            if !has_prose_before {
                in_img[i] = true;
            }
            if !ends_img && find_img_close(&lines, i + 1, body_end, 60).is_some() {
                in_img_block = true;
            }
        } else if in_img_block {
            in_img[i] = true;
            if ends_img {
                in_img_block = false;
            }
        }
        if !t.is_empty() {
            let is_box_line = starts_with_box(t);
            if !is_box_line && !starts_img && !ends_img {
                in_ho_table = false;
                in_heavy_table = false;
            }
            let art = &mut articles[ai];
            if let Some(c) = p.para.captures(t) {
                in_ho_table = false;
                in_heavy_table = false;
                let circled = c.get(1).and_then(|m| m.as_str().chars().next());
                let num = match circled.and_then(circled_para_num) {
                    Some(n) => n,
                    None => cap_u32(&c, 2),
                };
                let mut rest = c.get(3).map(|m| m.as_str()).unwrap_or("");
                // legalize-kr의 `**㉑** ㉑ ...` 중복 원문자를 떼어 낸다.
                if let Some(ch) = circled {
                    let trimmed = rest.trim_start();
                    if let Some(after) = trimmed.strip_prefix(ch) {
                        rest = after.trim_start();
                    }
                }
                let clean = strip_tags(p, rest);
                art.paras.push(Para {
                    num,
                    line: ln,
                    deleted: clean.trim() == "삭제",
                    items: Vec::new(),
                    list_intro: clean.contains("다음 각 호").then_some(ln),
                });
                cur_para = Some(art.paras.len() - 1);
                cur_item = None;
                cur_mok = None;
            } else if let Some(c) = p.item.captures(t) {
                let rest = c.get(3).map(|m| m.as_str()).unwrap_or("");
                let item = Item {
                    num: Num::new(cap_u32(&c, 1), cap_u32(&c, 2)),
                    line: ln,
                    deleted: is_deleted(p, rest),
                };
                match cur_para.and_then(|pi| art.paras.get_mut(pi)) {
                    Some(pa) => {
                        pa.items.push(item);
                        cur_item = Some(pa.items.len() - 1);
                    }
                    None => {
                        art.items.push(item);
                        cur_item = Some(art.items.len() - 1);
                    }
                }
                cur_mok = None;
            } else if p.table_ho_header.is_match(t) {
                in_ho_table = true;
            } else if t.starts_with('┏') || t.starts_with('┎') {
                in_heavy_table = true;
            } else if t.starts_with('└')
                || t.starts_with('┗')
                || t.starts_with('┖')
                || t.starts_with('┕')
            {
                in_ho_table = false;
                in_heavy_table = false;
            } else if in_ho_table {
                if let Some(c) = p.table_ho_row.captures(t) {
                    let col2 = c.get(3).map(|m| m.as_str()).unwrap_or("");
                    let item = Item {
                        num: Num::new(cap_u32(&c, 1), cap_u32(&c, 2)),
                        line: ln,
                        deleted: is_deleted(p, col2),
                    };
                    match cur_para.and_then(|pi| art.paras.get_mut(pi)) {
                        Some(pa) => {
                            pa.items.push(item);
                            cur_item = Some(pa.items.len() - 1);
                        }
                        None => {
                            art.items.push(item);
                            cur_item = Some(art.items.len() - 1);
                        }
                    }
                    cur_mok = None;
                }
            } else if in_heavy_table {
                if let Some(c) = p.table_dot_item.captures(t) {
                    let rest = c
                        .get(3)
                        .or_else(|| c.get(4))
                        .map(|m| m.as_str())
                        .unwrap_or("");
                    let col1 = rest.split('│').next().unwrap_or(rest);
                    let item = Item {
                        num: Num::new(cap_u32(&c, 1), cap_u32(&c, 2)),
                        line: ln,
                        deleted: is_deleted(p, col1),
                    };
                    match cur_para.and_then(|pi| art.paras.get_mut(pi)) {
                        Some(pa) => {
                            pa.items.push(item);
                            cur_item = Some(pa.items.len() - 1);
                        }
                        None => {
                            art.items.push(item);
                            cur_item = Some(art.items.len() - 1);
                        }
                    }
                    cur_mok = None;
                }
            } else if let Some(c) = p.mok.captures(t) {
                // 목은 번호 검사 대상이 아니고 노드 자리로만 쓴다. 호 아래에서 차례를 아는 글자만.
                cur_mok = if cur_item.is_some() {
                    c.get(1)
                        .and_then(|m| m.as_str().chars().next())
                        .and_then(mok_num)
                        .map(|n| Num::new(n, cap_u32(&c, 2)))
                } else {
                    None
                };
            } else if cur_item.is_none() && !in_img[i] {
                let clean = strip_tags(p, t);
                match cur_para.and_then(|pi| art.paras.get_mut(pi)) {
                    Some(pa) => {
                        if pa.list_intro.is_none() && clean.contains("다음 각 호") {
                            pa.list_intro = Some(ln);
                        }
                    }
                    None => {
                        if art.list_intro.is_none() && clean.contains("다음 각 호") {
                            art.list_intro = Some(ln);
                        }
                        lead.push(clean);
                    }
                }
            }
        }
        ctx[i] = Ctx {
            art: Some(ai),
            para: cur_para,
            item: cur_item,
            mok: cur_mok,
        };
    }
    if let Some(ai) = cur_art {
        finish_article(&mut articles[ai], &lead);
    }
    Ok(Doc {
        rel_path: rel_path.to_string(),
        meta,
        lines,
        body_start,
        body_end,
        articles,
        ctx,
        in_img,
        skipped,
    })
}

fn starts_with_box(t: &str) -> bool {
    matches!(
        t.chars().next(),
        Some(
            '┌' | '├'
                | '│'
                | '└'
                | '┏'
                | '┠'
                | '┣'
                | '┃'
                | '┖'
                | '┎'
                | '┕'
                | '┗'
                | '─'
                | '━'
                | '┳'
                | '┻'
                | '╋'
                | '┡'
                | '┢'
                | '╇'
                | '╈'
        )
    )
}

fn bracket_delta(s: &str) -> i32 {
    let mut d = 0i32;
    for ch in s.chars() {
        match ch {
            '[' => d += 1,
            ']' => d -= 1,
            _ => {}
        }
    }
    d
}

fn find_bracket_close(
    lines: &[String],
    start: usize,
    body_end: usize,
    max_span: usize,
) -> Option<usize> {
    let limit = body_end.min(start + max_span);
    let mut bal = 0i32;
    for (j, line) in lines.iter().enumerate().take(limit).skip(start) {
        let t = line.trim();
        if j > start && t.starts_with('#') {
            return None;
        }
        bal += bracket_delta(t);
        if bal <= 0 {
            return Some(j);
        }
    }
    None
}

/// 항·호 없이 본문이 「삭제」뿐인 조를 삭제 조로 적는다.
fn finish_article(art: &mut Article, lead: &[String]) {
    art.deleted = art.paras.is_empty()
        && art.items.is_empty()
        && !lead.is_empty()
        && lead.iter().all(|l| l.trim() == "삭제");
}

fn split_kv(s: &str) -> (String, String) {
    match s.split_once(':') {
        Some((k, v)) => (k.trim().to_string(), unquote(v)),
        None => (s.trim().to_string(), String::new()),
    }
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    let inner = s
        .strip_prefix('\'')
        .and_then(|x| x.strip_suffix('\''))
        .or_else(|| s.strip_prefix('"').and_then(|x| x.strip_suffix('"')))
        .unwrap_or(s);
    inner.to_string()
}

/// `start` 이후 `limit`줄 안에서 `</img>` 닫는 태그가 있는지 본다(새 조 제목 `#`을 만나면 중단).
fn find_img_close(lines: &[String], start: usize, end: usize, limit: usize) -> Option<usize> {
    let stop = end.min(start.saturating_add(limit));
    for (idx, ln) in lines.iter().enumerate().take(stop).skip(start) {
        let tr = ln.trim();
        if tr.starts_with('#') {
            return None;
        }
        if tr.contains("</img>") {
            return Some(idx);
        }
    }
    None
}

fn parse_meta(lines: &[String]) -> Meta {
    let mut m = Meta::default();
    let mut in_att = false;
    let mut cur: Option<Attachment> = None;
    for l in lines {
        if l.trim().is_empty() {
            continue;
        }
        let top = !(l.starts_with(' ') || l.starts_with('-') || l.starts_with('\t'));
        if top {
            if let Some(a) = cur.take() {
                m.attachments.push(a);
            }
            let (k, v) = split_kv(l);
            in_att = k == "첨부파일";
            match k.as_str() {
                "제목" => m.title = v,
                "법령MST" => m.mst = v,
                "법령ID" => m.law_id = v,
                "공포일자" => m.prom_date = v,
                _ => {}
            }
        } else if in_att {
            let mut s = l.trim_start();
            if let Some(r) = s.strip_prefix("- ") {
                if let Some(a) = cur.take() {
                    m.attachments.push(a);
                }
                cur = Some(Attachment {
                    kind: String::new(),
                    title: String::new(),
                });
                s = r;
            }
            let (k, v) = split_kv(s);
            if let Some(a) = cur.as_mut() {
                match k.as_str() {
                    "별표구분" => a.kind = v,
                    "제목" => a.title = v,
                    _ => {}
                }
            }
        }
    }
    if let Some(a) = cur.take() {
        m.attachments.push(a);
    }
    m
}
