//! legalize-kr 마크다운 한 파일을 줄 단위로 읽는다(본칙만, `## 부칙`부터는 뺀다).

use crate::num::is_hangul;

/// 줄의 종류.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineKind {
    Heading,
    Para,
    Item1(String),
    Item2(String),
    Table,
    Blank,
    Other,
}

/// 본문 한 줄과 그 자리(조·항).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub no: usize,
    pub text: String,
    pub article: Option<String>,
    pub para: u32,
    pub kind: LineKind,
}

/// 파일 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub rel: String,
    pub doc_id: String,
    pub title: String,
    pub lines: Vec<Line>,
}

impl Doc {
    /// `act`·`decree`·`rule`.
    pub fn kind(&self) -> &str {
        self.doc_id.split(':').nth(1).unwrap_or("")
    }

    /// 줄이 속한 조·항의 노드 id(`spec/ids.md`): `{doc_id}#{조}-{항}`.
    pub fn node_id(&self, line: &Line) -> String {
        match &line.article {
            None => self.doc_id.clone(),
            Some(a) if line.para > 0 => format!("{}#{}-{}", self.doc_id, a, line.para),
            Some(a) => format!("{}#{}", self.doc_id, a),
        }
    }
}

/// 판 id 꼴 검사: `KR:(act|decree|rule):6자리:8자리`.
pub fn valid_doc_id(id: &str) -> bool {
    let p: Vec<&str> = id.split(':').collect();
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    p.len() == 4
        && p[0] == "KR"
        && matches!(p[1], "act" | "decree" | "rule")
        && digits(p[2], 6)
        && digits(p[3], 8)
}

fn take_ascii_digits(s: &str) -> (&str, &str) {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    s.split_at(n)
}

/// `##### 제12조의3 (제목)` → `12_3`.
pub fn article_path(line: &str) -> Option<String> {
    let rest = line.trim_end().strip_prefix("##### 제")?;
    let (num, rest) = take_ascii_digits(rest);
    if num.is_empty() {
        return None;
    }
    let rest = rest.strip_prefix('조')?;
    match rest.strip_prefix('의') {
        Some(r) => {
            let (b, _) = take_ascii_digits(r);
            if b.is_empty() {
                None
            } else {
                Some(format!("{num}_{b}"))
            }
        }
        None => Some(num.to_string()),
    }
}

/// 조 경로를 원문 꼴로: `12_3` → `제12조의3`.
pub fn article_label(path: &str) -> String {
    match path.split_once('_') {
        Some((a, b)) => format!("제{a}조의{b}"),
        None => format!("제{path}조"),
    }
}

/// `**①**`로 시작하는 항 머리면 항 번호.
pub fn para_number(line: &str) -> Option<u32> {
    let rest = line.strip_prefix("**")?;
    let c = rest.chars().next()?;
    let n = c as u32;
    let k = if (0x2460..=0x2473).contains(&n) {
        n - 0x2460 + 1
    } else if (0x3251..=0x325F).contains(&n) {
        n - 0x3251 + 21
    } else {
        return None;
    };
    rest[c.len_utf8()..].starts_with("**").then_some(k)
}

/// 호(`  1\. `)·목(`    가\. `) 머리면 (깊이, 번호, 내용).
pub fn item_label(line: &str) -> Option<(u8, String, &str)> {
    if let Some(r) = line.strip_prefix("    ") {
        let mut cs = r.chars();
        let c = cs.next()?;
        if !is_hangul(c) {
            return None;
        }
        let content = cs.as_str().strip_prefix("\\.")?;
        return Some((2, c.to_string(), content.trim_start()));
    }
    let r = line.strip_prefix("  ")?;
    let (num, rest) = take_ascii_digits(r);
    if num.is_empty() {
        return None;
    }
    let (label, rest) = match rest.strip_prefix('의') {
        Some(x) => {
            let (b, y) = take_ascii_digits(x);
            if b.is_empty() {
                return None;
            }
            (format!("{num}의{b}"), y)
        }
        None => (num.to_string(), rest),
    };
    let content = rest.strip_prefix("\\.")?;
    Some((1, label, content.trim_start()))
}

fn is_box(c: char) -> bool {
    ('\u{2500}'..='\u{257F}').contains(&c)
}

/// 표 줄(상자 그림 글자나 `|`로 시작).
pub fn is_table_line(line: &str) -> bool {
    line.chars().any(is_box) || line.trim_start().starts_with('|')
}

/// 칸 내용이 없는 테두리 줄.
pub fn is_border(line: &str) -> bool {
    line.chars()
        .all(|c| c.is_whitespace() || is_box(c) || "-+:|=".contains(c))
}

/// 표 줄의 칸들(바깥 테두리 바깥은 버림).
pub fn table_cells(line: &str) -> Vec<&str> {
    let parts: Vec<&str> = if line.contains('│') || line.contains('┃') {
        line.split(['│', '┃']).collect()
    } else {
        line.split('|').collect()
    };
    if parts.len() < 3 {
        return Vec::new();
    }
    parts[1..parts.len() - 1].to_vec()
}

fn unquote(v: &str) -> String {
    let t = v.trim();
    for q in ['\'', '"'] {
        if let Some(x) = t.strip_prefix(q).and_then(|x| x.strip_suffix(q)) {
            return x.to_string();
        }
    }
    t.to_string()
}

/// 파일 글을 읽는다. 앞머리(`---`)가 없거나 닫히지 않거나 제목이 없으면 파일 이름을 담은 오류.
pub fn parse_doc(rel: &str, doc_id: &str, text: &str) -> Result<Doc, String> {
    let mut it = text.lines().enumerate();
    match it.next() {
        Some((_, l)) if l.trim_end() == "---" => {}
        _ => return Err(format!("{rel}: 앞머리 첫 줄 `---`가 없다")),
    }
    let mut title = String::new();
    let mut closed = false;
    for (_, l) in it.by_ref() {
        if l.trim_end() == "---" {
            closed = true;
            break;
        }
        if let Some(v) = l.strip_prefix("제목:") {
            title = unquote(v);
        }
    }
    if !closed {
        return Err(format!("{rel}: 앞머리를 닫는 `---`가 없다"));
    }
    if title.is_empty() {
        return Err(format!("{rel}: 앞머리에 `제목`이 없다"));
    }
    let mut lines = Vec::new();
    let mut article: Option<String> = None;
    let mut para = 0u32;
    for (i, l) in it {
        let no = i + 1;
        if l.starts_with('#') {
            if l.trim_start_matches('#').trim().starts_with("부칙") {
                break;
            }
            article = article_path(l);
            para = 0;
            lines.push(Line {
                no,
                text: l.to_string(),
                article: article.clone(),
                para,
                kind: LineKind::Heading,
            });
            continue;
        }
        let kind = if l.trim().is_empty() {
            LineKind::Blank
        } else if let Some(p) = para_number(l) {
            para = p;
            LineKind::Para
        } else if let Some((lv, label, _)) = item_label(l) {
            if lv == 1 {
                LineKind::Item1(label)
            } else {
                LineKind::Item2(label)
            }
        } else if is_table_line(l) {
            LineKind::Table
        } else {
            LineKind::Other
        };
        lines.push(Line {
            no,
            text: l.to_string(),
            article: article.clone(),
            para,
            kind,
        });
    }
    Ok(Doc {
        rel: rel.to_string(),
        doc_id: doc_id.to_string(),
        title,
        lines,
    })
}
