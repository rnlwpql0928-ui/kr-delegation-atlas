//! 조 표지(「제21조의2(…)」)와 문구 맨 앞 표지(①·8.·나.·3))를 읽는다. 순수 함수.

/// 조 번호. 「제21조의2」= main 21, branch 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArticleNo {
    pub main: u32,
    pub branch: Option<u32>,
}

impl ArticleNo {
    /// `get_delegated_ordinances`의 `no` 인자: 「21의2」.
    pub fn no(&self) -> String {
        match self.branch {
            Some(b) => format!("{}의{b}", self.main),
            None => self.main.to_string(),
        }
    }

    /// 파일·노드 열쇠: 「21_2」.
    pub fn key(&self) -> String {
        match self.branch {
            Some(b) => format!("{}_{b}", self.main),
            None => self.main.to_string(),
        }
    }
}

fn take_digits(cs: &[char], start: usize) -> (Option<u32>, usize) {
    let mut i = start;
    let mut v: u32 = 0;
    while let Some(d) = cs.get(i).and_then(|c| c.to_digit(10)) {
        if !cs[i].is_ascii_digit() {
            break;
        }
        v = match v.checked_mul(10).and_then(|x| x.checked_add(d)) {
            Some(x) => x,
            None => return (None, i),
        };
        i += 1;
    }
    if i == start { (None, i) } else { (Some(v), i) }
}

/// 「제9조(노상주차장의 …)」「제21조의2」→ 조 번호. 꼴이 다르면 None.
pub fn parse_article_label(label: &str) -> Option<ArticleNo> {
    let cs: Vec<char> = label.trim().chars().collect();
    if cs.first() != Some(&'제') {
        return None;
    }
    let (main, mut i) = take_digits(&cs, 1);
    let main = main?;
    if cs.get(i) != Some(&'조') {
        return None;
    }
    i += 1;
    let mut branch = None;
    if cs.get(i) == Some(&'의') {
        let (b, j) = take_digits(&cs, i + 1);
        branch = Some(b?);
        i = j;
    }
    match cs.get(i) {
        None => {}
        Some(c) if *c == '(' || c.is_whitespace() => {}
        Some(_) => return None,
    }
    Some(ArticleNo { main, branch })
}

/// 문구 맨 앞 표지.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marker {
    /// 원문자 ①…⑳·㉑…㊿ → 항 번호.
    Paragraph(u32),
    /// 「8.」「3의2.」 — 어느 항의 호인지 문구만으로는 모른다.
    Item(String),
    /// 「나.」「3)」 — 목 이하. 위 노드를 모른다.
    SubItem(String),
    /// 「?」·깨진 글자로 시작.
    Unreadable,
    /// 표지 없음 → 항 0.
    Plain,
}

/// 원문자 숫자 값.
pub fn circled_number(c: char) -> Option<u32> {
    let u = c as u32;
    match u {
        0x2460..=0x2473 => Some(u - 0x2460 + 1),
        0x3251..=0x325F => Some(u - 0x3251 + 21),
        0x32B1..=0x32BF => Some(u - 0x32B1 + 36),
        _ => None,
    }
}

fn is_hangul_syllable(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c)
}

/// 문구 맨 앞 표지를 읽는다.
pub fn leading_marker(wording: &str) -> Marker {
    let cs: Vec<char> = wording.trim_start().chars().take(16).collect();
    let Some(&first) = cs.first() else {
        return Marker::Plain;
    };
    if first == '?' || first == '\u{FFFD}' {
        return Marker::Unreadable;
    }
    if let Some(n) = circled_number(first) {
        return Marker::Paragraph(n);
    }
    let mut i = 0;
    while i < cs.len() && cs[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 {
        let mut j = i;
        if cs.get(j) == Some(&'의') && cs.get(j + 1).is_some_and(|c| c.is_ascii_digit()) {
            j += 1;
            while j < cs.len() && cs[j].is_ascii_digit() {
                j += 1;
            }
        }
        if cs.get(j) == Some(&'.') && !cs.get(j + 1).is_some_and(|c| c.is_ascii_digit()) {
            return Marker::Item(cs[..j].iter().collect());
        }
        if cs.get(j) == Some(&')') {
            return Marker::SubItem(cs[..=j].iter().collect());
        }
        return Marker::Plain;
    }
    if is_hangul_syllable(first) && cs.get(1) == Some(&'.') {
        return Marker::SubItem(first.to_string());
    }
    Marker::Plain
}

/// 항 번호(표지 없으면 0) 또는 노드를 정하지 못한 이유(`node_note`에 적을 글).
pub fn paragraph_of(marker: &Marker) -> Result<u32, String> {
    match marker {
        Marker::Paragraph(n) => Ok(*n),
        Marker::Plain => Ok(0),
        Marker::Item(l) => Err(format!("item_without_paragraph:{l}")),
        Marker::SubItem(l) => Err(format!("subitem_without_paragraph:{l}")),
        Marker::Unreadable => Err("unreadable_marker".to_string()),
    }
}
