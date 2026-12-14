//! 글 조각 → 값·위치. 모두 순수 함수다(파일·시계·네트워크 없음).
//!
//! - 값은 `Range.lean`의 `Frac` 꼴(분자·분모 자연수)이다. 퍼센트는 `/100`, 「100분의 N」은 `N/100`, 「N배」는 `N/1`.
//!   약분하지 않는다(원문에 적힌 수 그대로).
//! - 수 앞 글자가 「제」면(「제9조제3항」) 수로 읽지 않는다. 조문 번호는 값이 아니다.
use std::fmt;

/// 음이 아닌 분수 `num / den`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Frac {
    pub num: u64,
    pub den: u64,
}

impl fmt::Display for Frac {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}

pub fn prev_char(s: &str, i: usize) -> Option<char> {
    s.get(..i)?.chars().next_back()
}

pub fn next_char(s: &str, i: usize) -> Option<char> {
    s.get(i..)?.chars().next()
}

pub fn is_hangul(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c)
}

fn skip_spaces(s: &str, mut i: usize) -> usize {
    while let Some(c) = next_char(s, i) {
        if c == ' ' || c == '\u{a0}' {
            i += c.len_utf8();
        } else {
            break;
        }
    }
    i
}

fn skip_ws(s: &str, mut i: usize) -> usize {
    while let Some(c) = next_char(s, i) {
        if c.is_whitespace() {
            i += c.len_utf8();
        } else {
            break;
        }
    }
    i
}

/// 공백을 모두 뺀 글(문구 맞대기용).
pub fn strip_ws(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// `start`(바이트)에서 시작하는 수 하나. 받는 꼴: 「250」「1,500」「1천500」「5만」「12.5」. 반환: (값, 끝 바이트).
pub fn read_number(s: &str, start: usize) -> Option<(Frac, usize)> {
    let rest = s.get(start..)?;
    let (mut big, mut section, mut cur) = (0u64, 0u64, 0u64);
    let mut digits_now = 0usize;
    let mut den = 1u64;
    let (mut in_frac, mut used_unit, mut any) = (false, false, false);
    let mut end = start;
    for (i, c) in rest.char_indices() {
        let after = start + i + c.len_utf8();
        match c {
            '0'..='9' => {
                let d = u64::from(c as u32 - '0' as u32);
                cur = cur.checked_mul(10)?.checked_add(d)?;
                if in_frac {
                    den = den.checked_mul(10)?;
                }
                digits_now += 1;
                any = true;
                end = after;
            }
            ',' if digits_now > 0 && !in_frac => {
                let tail: Vec<char> = rest.get(i + 1..)?.chars().take(4).collect();
                let ok = tail.len() >= 3
                    && tail[..3].iter().all(char::is_ascii_digit)
                    && tail.get(3).is_none_or(|x| !x.is_ascii_digit());
                if !ok {
                    break;
                }
            }
            '.' if digits_now > 0 && !in_frac && !used_unit => {
                if next_char(rest, i + 1).is_some_and(|x| x.is_ascii_digit()) {
                    in_frac = true;
                } else {
                    break;
                }
            }
            '십' | '백' | '천' if digits_now > 0 && !in_frac => {
                let unit = match c {
                    '십' => 10,
                    '백' => 100,
                    _ => 1000,
                };
                section = section.checked_add(cur.checked_mul(unit)?)?;
                cur = 0;
                digits_now = 0;
                used_unit = true;
                end = after;
            }
            '만' | '억' if (digits_now > 0 || section > 0) && !in_frac => {
                let unit = if c == '만' { 10_000 } else { 100_000_000 };
                big = big.checked_add(section.checked_add(cur)?.checked_mul(unit)?)?;
                section = 0;
                cur = 0;
                digits_now = 0;
                used_unit = true;
                end = after;
            }
            _ => break,
        }
    }
    if !any {
        return None;
    }
    let num = big.checked_add(section)?.checked_add(cur)?;
    Some((Frac { num, den }, end))
}

/// 수가 여기서 시작해도 되는가: 숫자로 시작하고, 앞 글자가 숫자·쉼표·점·「제」가 아니다.
fn starts_number(s: &str, i: usize) -> bool {
    next_char(s, i).is_some_and(|c| c.is_ascii_digit())
        && !prev_char(s, i).is_some_and(|p| p.is_ascii_digit() || p == ',' || p == '.' || p == '제')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokKind {
    /// 「50퍼센트」「50%」
    Percent,
    /// 「100분의 50」「1천분의 2.5」
    Fraction,
    /// 「4배」
    Times,
    /// 「1만원」「10,000원」
    Won,
}

/// 값 낱말 하나와 그 자리(바이트).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tok {
    pub kind: TokKind,
    pub value: Frac,
    pub start: usize,
    pub end: usize,
}

fn classify(s: &str, start: usize, n: Frac, e: usize) -> Option<Tok> {
    let j = skip_spaces(s, e);
    let rest = s.get(j..)?;
    if rest.starts_with("퍼센트") {
        let den = n.den.checked_mul(100)?;
        let end = j + "퍼센트".len();
        return Some(Tok {
            kind: TokKind::Percent,
            value: Frac { num: n.num, den },
            start,
            end,
        });
    }
    if rest.starts_with('%') && j == e {
        let den = n.den.checked_mul(100)?;
        return Some(Tok {
            kind: TokKind::Percent,
            value: Frac { num: n.num, den },
            start,
            end: j + 1,
        });
    }
    if rest.starts_with("분의") {
        if n.den != 1 || n.num == 0 {
            return None;
        }
        let k = skip_spaces(s, j + "분의".len());
        if !next_char(s, k).is_some_and(|c| c.is_ascii_digit()) {
            return None;
        }
        let (m, e2) = read_number(s, k)?;
        let den = m.den.checked_mul(n.num)?;
        return Some(Tok {
            kind: TokKind::Fraction,
            value: Frac { num: m.num, den },
            start,
            end: e2,
        });
    }
    if rest.starts_with('배') && j == e {
        let after = j + '배'.len_utf8();
        let ok = next_char(s, after)
            .is_none_or(|c| !is_hangul(c) || "를의에로이까와과을는도".contains(c));
        if ok {
            return Some(Tok {
                kind: TokKind::Times,
                value: n,
                start,
                end: after,
            });
        }
    }
    if rest.starts_with('원') && j == e {
        return Some(Tok {
            kind: TokKind::Won,
            value: n,
            start,
            end: j + '원'.len_utf8(),
        });
    }
    None
}

/// 글 안의 값 낱말을 앞에서부터 모두.
pub fn tokens(s: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(c) = next_char(s, i) {
        if starts_number(s, i) {
            if let Some((n, e)) = read_number(s, i) {
                match classify(s, i, n, e) {
                    Some(t) => {
                        i = t.end;
                        out.push(t);
                    }
                    None => i = e,
                }
                continue;
            }
        }
        i += c.len_utf8();
    }
    out
}

/// 값 바로 뒤 테두리 낱말: 이하·이내(`le`), 미만(`lt`), 이상(`ge`), 초과(`gt`). 반환: (op, 끝 바이트).
pub fn qualifier(s: &str, end: usize) -> Option<(&'static str, usize)> {
    let j = skip_spaces(s, end);
    let rest = s.get(j..)?;
    for (w, op) in [
        ("이하", "le"),
        ("이내", "le"),
        ("미만", "lt"),
        ("이상", "ge"),
        ("초과", "gt"),
    ] {
        if rest.starts_with(w) {
            return Some((op, j + w.len()));
        }
    }
    None
}

/// 용도지역 이름 맞춤 열쇠: 공백·가운뎃점·괄호 글자만 뺀다(괄호 안 글은 남긴다).
pub fn norm_name(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_whitespace() && !matches!(c, '·' | 'ㆍ' | '･' | '・' | '(' | ')' | '（' | '）')
        })
        .collect()
}

/// 글머리 번호(「1.」「1의2.」「가.」「①」)를 건너뛴 위치. 번호가 없으면 None.
pub fn after_designation(s: &str) -> Option<usize> {
    let i = skip_ws(s, 0);
    let c = next_char(s, i)?;
    if ('\u{2460}'..='\u{2473}').contains(&c) {
        return Some(skip_ws(s, i + c.len_utf8()));
    }
    let mut j = i;
    if c.is_ascii_digit() {
        while next_char(s, j).is_some_and(|x| x.is_ascii_digit()) {
            j += 1;
        }
        if s.get(j..).is_some_and(|r| r.starts_with('의')) {
            let k = j + '의'.len_utf8();
            if next_char(s, k).is_some_and(|x| x.is_ascii_digit()) {
                j = k;
                while next_char(s, j).is_some_and(|x| x.is_ascii_digit()) {
                    j += 1;
                }
            }
        }
    } else if is_hangul(c) {
        j += c.len_utf8();
    } else {
        return None;
    }
    if next_char(s, j) == Some('.') {
        Some(skip_ws(s, j + 1))
    } else {
        None
    }
}

/// 「1. 제1종전용주거지역 : 50퍼센트 이하」 꼴 한 줄을 읽은 것.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneItem {
    /// 원문 이름.
    pub name: String,
    /// `norm_name(name)`.
    pub key: String,
    /// `le`·`lt`·`ge`·`gt`·`between`·`eq`(테두리 낱말 없음).
    pub op: &'static str,
    /// 값(`between`이면 위 끝).
    pub value: Frac,
    /// `between`의 아래 끝.
    pub lo: Option<Frac>,
    pub quote_start: usize,
    pub quote_end: usize,
    /// 읽고 남은 값 낱말 수(「다만 … 80퍼센트」 같은 덧붙은 값).
    pub extra_values: usize,
}

const ZONE_TAILS: [&str; 5] = ["지역", "지구", "구역", "단지", "공원"];

pub fn parse_zone_item(s: &str) -> Option<ZoneItem> {
    let quote_start = skip_ws(s, 0);
    let name_start = after_designation(s)?;
    let vt: Vec<Tok> = tokens(s)
        .into_iter()
        .filter(|t| t.start >= name_start && matches!(t.kind, TokKind::Percent | TokKind::Fraction))
        .collect();
    let first = *vt.first()?;
    let head = s.get(name_start..first.start)?;
    let name = match head.find([':', '：']) {
        Some(k) => {
            let gap = head.get(k..)?;
            if gap.chars().count() > 12 {
                return None;
            }
            head.get(..k)?.trim()
        }
        None => {
            let n = head.trim();
            if !ZONE_TAILS.iter().any(|t| n.ends_with(t)) {
                return None;
            }
            n
        }
    };
    if name.is_empty() || name.chars().count() > 30 {
        return None;
    }
    let (op1, e1) = qualifier(s, first.end).unwrap_or(("eq", first.end));
    let mut picked = (op1, first.value, None, e1, 1usize);
    if op1 == "ge" {
        if let Some(second) = vt.get(1) {
            let gap_empty = s.get(e1..second.start).is_some_and(|g| g.trim().is_empty());
            if gap_empty {
                if let Some((op2, e2)) = qualifier(s, second.end) {
                    if op2 == "le" {
                        picked = ("between", second.value, Some(first.value), e2, 2);
                    }
                }
            }
        }
    }
    let (op, value, lo, quote_end, used) = picked;
    Some(ZoneItem {
        name: name.to_owned(),
        key: norm_name(name),
        op,
        value,
        lo,
        quote_start,
        quote_end,
        extra_values: vt.len() - used,
    })
}

/// `pos`를 품은 문장 범위(「다.」 뒤에서 끊음). 앞뒤 공백은 뺀다.
pub fn sentence_at(s: &str, pos: usize) -> (usize, usize) {
    let bounds: Vec<usize> = s.match_indices("다.").map(|(i, m)| i + m.len()).collect();
    let mut start = bounds
        .iter()
        .copied()
        .filter(|&b| b <= pos)
        .max()
        .unwrap_or(0);
    let mut end = bounds
        .iter()
        .copied()
        .filter(|&b| b > pos)
        .min()
        .unwrap_or(s.len());
    start = skip_ws(s, start);
    while end > start && prev_char(s, end).is_some_and(char::is_whitespace) {
        end -= prev_char(s, end).map_or(1, char::len_utf8);
    }
    (start, end)
}

/// 뽑은 값 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub value: Frac,
    /// `ratio`(퍼센트·분수·배) 또는 `won`.
    pub unit: &'static str,
    /// 값이 원문에서 하는 일(고정 낱말, 아래 각 함수 설명).
    pub op: &'static str,
    pub start: usize,
    pub end: usize,
    pub quote_start: usize,
    pub quote_end: usize,
}

/// 노상주차장 가산금: 「가산금」이 든 문장의 「N배」(`times_of_fee`)·「100분의 N」(`fraction_of_fee`).
/// 과징금·체납액 가산금 및 부설주차장 개방 조항은 제외한다.
pub fn parking_values(s: &str) -> Vec<Found> {
    tokens(s)
        .into_iter()
        .filter_map(|t| {
            let (qs, qe) = sentence_at(s, t.start);
            let sent = s.get(qs..qe)?;
            if !sent.contains("가산금") {
                return None;
            }
            if ["과징금", "체납", "가산세", "부설주차장", "학교운동장"]
                .iter()
                .any(|k| sent.contains(k))
            {
                return None;
            }
            let op = match t.kind {
                TokKind::Times => "times_of_fee",
                TokKind::Fraction => {
                    if !sent.contains("주차요금") {
                        return None;
                    }
                    "fraction_of_fee"
                }
                _ => return None,
            };
            Some(Found {
                value: t.value,
                unit: "ratio",
                op,
                start: t.start,
                end: t.end,
                quote_start: qs,
                quote_end: qe,
            })
        })
        .collect()
}

fn first_chars(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => s.get(..i).unwrap_or(s),
        None => s,
    }
}

fn last_chars(s: &str, n: usize) -> &str {
    let count = s.chars().count();
    if count <= n {
        return s;
    }
    match s.char_indices().nth(count - n) {
        Some((i, _)) => s.get(i..).unwrap_or(s),
        None => s,
    }
}

fn has_add(w: &str) -> bool {
    if ["가산한", "가산하여", "가산하는", "가산 한"]
        .iter()
        .any(|k| w.contains(k))
    {
        return true;
    }
    ["합한", "합하여", "합하는"].iter().any(|k| {
        w.match_indices(k)
            .any(|(i, _)| !matches!(prev_char(w, i), Some('종' | '결' | '혼' | '적' | '부')))
    })
}

/// 「감한」「감하여」「감산」(「가감」의 「감」과 「경감」의 「감」은 뺀다).
fn has_sub(w: &str) -> bool {
    ["감한", "감하여", "감하는", "감산"].iter().any(|k| {
        w.match_indices(k)
            .any(|(i, _)| !matches!(prev_char(w, i), Some('가' | '경')))
    })
}

/// 값 바로 뒤가 「으로」「로」(「…로 한다」): 세율을 그 수로 정한 자리.
fn sets_value(after: &str) -> bool {
    let a = after.trim_start();
    a.starts_with("으로") || a.starts_with("로")
}

/// 지방세 표준세율 가감: `add`(「100분의 N을 가산한」), `sub`(「100분의 N을 감한」), `of`(「표준세율의 100분의 N」),
/// `direct`(세율 문장 안의 「1천분의 N」·「N원」). 테두리를 다시 적은 자리(뒤에 「범위」)는 넣지 않는다.
pub fn tax_values(s: &str) -> Vec<Found> {
    let toks = tokens(s);
    let mut out = Vec::new();
    for (k, t) in toks.iter().enumerate() {
        let (qs, qe) = sentence_at(s, t.start);
        let Some(sent) = s.get(qs..qe) else { continue };
        let limit = toks.get(k + 1).map_or(qe, |n| n.start.min(qe)).max(t.end);
        let after = first_chars(s.get(t.end..limit).unwrap_or(""), 30);
        let before = last_chars(s.get(qs..t.start).unwrap_or(""), 10).trim_end();
        let rate_word = sent.contains("세율");
        let op = match t.kind {
            TokKind::Fraction | TokKind::Percent => {
                let glued_item = t.kind == TokKind::Fraction
                    && s.get(t.end..).is_some_and(|r| r.starts_with('.'));
                let is_heavy_base =
                    before.ends_with("중과기준세율의") || before.ends_with("중과세율의");
                if glued_item || after.contains("범위") || is_heavy_base {
                    None
                } else if has_add(after) {
                    Some("add")
                } else if has_sub(after) {
                    Some("sub")
                } else if before.ends_with("세율의") {
                    Some("of")
                } else if t.kind == TokKind::Fraction
                    && t.value.den >= 1000
                    && rate_word
                    && sets_value(after)
                {
                    Some("direct")
                } else {
                    None
                }
            }
            TokKind::Won if rate_word && sets_value(after) => Some("direct"),
            _ => None,
        };
        if let Some(op) = op {
            let unit = if t.kind == TokKind::Won {
                "won"
            } else {
                "ratio"
            };
            out.push(Found {
                value: t.value,
                unit,
                op,
                start: t.start,
                end: t.end,
                quote_start: qs,
                quote_end: qe,
            });
        }
    }
    out
}

/// 「법 제N조(의M)」·「지방세법 제N조」 인용 자리와 조 키(「111」「84_3」). 「영 제N조」「지방세기본법 제N조」는 넣지 않는다.
pub fn law_cites(s: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (i, _) in s.match_indices('제') {
        let j = i + '제'.len_utf8();
        let mut k = j;
        while next_char(s, k).is_some_and(|c| c.is_ascii_digit()) {
            k += 1;
        }
        if k == j || !s.get(k..).is_some_and(|r| r.starts_with('조')) {
            continue;
        }
        let Some(digits) = s.get(j..k) else { continue };
        let mut key = digits.to_owned();
        let after = k + '조'.len_utf8();
        if s.get(after..).is_some_and(|r| r.starts_with('의')) {
            let m0 = after + '의'.len_utf8();
            let mut m = m0;
            while next_char(s, m).is_some_and(|c| c.is_ascii_digit()) {
                m += 1;
            }
            if let Some(br) = s.get(m0..m).filter(|b| !b.is_empty()) {
                key = format!("{key}_{br}");
            }
        }
        let before = s.get(..i).unwrap_or("").trim_end_matches([' ', '\u{a0}']);
        let is_law = if before.ends_with("지방세법」") || before.ends_with("지방세법") {
            true
        } else if let Some(b) = before.strip_suffix('법') {
            !b.chars().next_back().is_some_and(is_hangul)
        } else {
            false
        };
        if is_law {
            out.push((i, key));
        }
    }
    out
}
