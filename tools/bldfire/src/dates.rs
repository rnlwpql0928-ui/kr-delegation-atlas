//! `bfscan dates`: detect expired explicit review/deadline dates (`YYYY년 M월 D일`)
//! against `--as-of YYYYMMDD`, while skipping revision tags (`<개정 ...>`) and
//! historical-reference qualifiers (`전`, `이전`, `이후`, `당시`, `공포`, `시행`, `개정`, `제정`).

use crate::json::obj;
use crate::names::days_in_month;
use crate::text::{at, split_lines, Stripped};

/// Qualifiers immediately after `YYYY년 M월 D일` that indicate a historical
/// reference rather than an active deadline or review base date.
const HISTORICAL_AFTER: [&str; 10] = [
    "이전", "이후", "전", "당시", "현재", "공포", "시행", "개정", "제정", "기준",
];

fn read_uint(cs: &[char], i: usize, max_len: usize) -> Option<(u32, usize)> {
    let mut j = i;
    let mut v = 0u32;
    while let Some(d) = cs
        .get(j)
        .filter(|c| c.is_ascii_digit())
        .and_then(|c| c.to_digit(10))
    {
        v = v * 10 + d;
        j += 1;
        if j - i > max_len {
            return None;
        }
    }
    (j > i).then_some((v, j))
}

/// Parse `YYYY년M월D일` starting at `i` in whitespace-stripped text.
/// Returns `(YYYYMMDD, end_idx)`.
fn parse_kr_date(cs: &[char], i: usize) -> Option<(String, usize)> {
    if i > 0 && cs.get(i - 1).is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let (y, j1) = read_uint(cs, i, 4)?;
    if !(1900..=2100).contains(&y) || cs.get(j1) != Some(&'년') {
        return None;
    }
    let (m, j2) = read_uint(cs, j1 + 1, 2)?;
    if !(1..=12).contains(&m) || cs.get(j2) != Some(&'월') {
        return None;
    }
    let (d, j3) = read_uint(cs, j2 + 1, 2)?;
    let max_d = days_in_month(y, m)?;
    if !(1..=max_d).contains(&d) || cs.get(j3) != Some(&'일') {
        return None;
    }
    Some((format!("{y:04}{m:02}{d:02}"), j3 + 1))
}

/// True if `i` sits inside an angle-bracket revision tag `<...>`.
fn in_revision_tag(cs: &[char], i: usize) -> bool {
    for k in (0..i).rev() {
        match cs.get(k) {
            Some('>') => return false,
            Some('<') => return true,
            _ => {}
        }
    }
    false
}

/// True if the date at `[start..end]` looks like a scheduled/deadline/review date
/// (preceded by `:` or followed by `까지` or clause end) and not a historical date.
fn is_scheduled_date(cs: &[char], start: usize, end: usize) -> bool {
    if in_revision_tag(cs, start) {
        return false;
    }
    if HISTORICAL_AFTER.iter().any(|q| at(cs, end, q)) {
        return false;
    }
    let colon_before = start > 0 && matches!(cs.get(start - 1), Some(':') | Some('：'));
    let until_after = at(cs, end, "까지");
    let end_of_clause = matches!(cs.get(end), None | Some('.'));
    colon_before || until_after || end_of_clause
}

/// Scan one text for explicit scheduled/review dates compared to `as_of` (`YYYYMMDD`).
pub fn scan_text(text: &str, as_of: &str, item: Option<usize>) -> String {
    let lines = split_lines(text);
    let s = Stripped::of_lines(&lines, 1, lines.len(), 0);
    let cs = &s.chars;
    let mut out = String::new();
    let mut i = 0usize;
    while i < cs.len() {
        if let Some((date_str, end)) = parse_kr_date(cs, i) {
            if is_scheduled_date(cs, i, end) {
                let flag = if date_str.as_str() < as_of {
                    "expired"
                } else {
                    "valid_then"
                };
                let mut o = obj();
                if let Some(it) = item {
                    o = o.n("item", it);
                }
                out.push_str(
                    &o.n("line", s.line(i))
                        .s("date", &date_str)
                        .s("raw", &s.slice(i, end))
                        .s("as_of", as_of)
                        .s("flag", flag)
                        .end(),
                );
                out.push('\n');
            }
            i = end;
            continue;
        }
        i += 1;
    }
    out
}
