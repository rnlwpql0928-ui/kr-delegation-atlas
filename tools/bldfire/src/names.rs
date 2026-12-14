//! `bfscan names`: find old law names written as `「old_name」`.
//!
//! Matching is on whitespace-stripped text with middle-dot variants folded to
//! one char, so `설치ㆍ유지` (U+318D) and `설치·유지` (U+00B7) are the same name.

use crate::json::obj;
use crate::text::{find_chars, split_lines, Stripped};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rename {
    pub old: String,
    pub invalid_from: String,
    pub new_names: Vec<String>,
}

/// True if `y` is a Gregorian leap year.
pub fn is_leap_year(y: u32) -> bool {
    (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400)
}

/// Number of calendar days in `(y, m)`, or `None` if `m` is outside `1..=12`.
pub fn days_in_month(y: u32, m: u32) -> Option<u32> {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 => Some(if is_leap_year(y) { 29 } else { 28 }),
        _ => None,
    }
}

/// Valid calendar date `YYYYMMDD` (`1900..=2100`, real month/day bounds).
pub fn valid_date(s: &str) -> bool {
    if s.len() != 8 || !s.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let (Ok(y), Ok(m), Ok(d)) = (
        s[0..4].parse::<u32>(),
        s[4..6].parse::<u32>(),
        s[6..8].parse::<u32>(),
    ) else {
        return false;
    };
    (1900..=2100).contains(&y) && days_in_month(y, m).is_some_and(|max_d| (1..=max_d).contains(&d))
}

/// `old_name<TAB>invalid_from<TAB>new;names`. Blank lines and `#` lines are skipped.
pub fn parse_tsv(src: &str) -> Result<Vec<Rename>, String> {
    let mut out = Vec::new();
    for (i, line) in split_lines(src).iter().enumerate() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [old, date, news] = cols.as_slice() else {
            return Err(format!(
                "renames line {}: expected 3 tab-separated columns",
                i + 1
            ));
        };
        let old = old.trim();
        let date = date.trim();
        if old.is_empty() {
            return Err(format!("renames line {}: empty old_name", i + 1));
        }
        if !valid_date(date) {
            return Err(format!(
                "renames line {}: invalid_from must be YYYYMMDD",
                i + 1
            ));
        }
        let new_names: Vec<String> = news
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        out.push(Rename {
            old: old.to_string(),
            invalid_from: date.to_string(),
            new_names,
        });
    }
    Ok(out)
}

/// Fold middle-dot look-alikes to U+00B7.
pub fn fold_dot(c: char) -> char {
    match c {
        '\u{318D}' | '\u{119E}' | '\u{30FB}' | '\u{FF65}' | '\u{2027}' | '\u{2219}'
        | '\u{22C5}' => '\u{00B7}',
        c => c,
    }
}

fn pattern(name: &str) -> Vec<char> {
    let mut p = vec!['「'];
    p.extend(name.chars().filter(|c| !c.is_whitespace()).map(fold_dot));
    p.push('」');
    p
}

/// JSONL hits for one text. `item` is the index for `--text-json` input.
pub fn scan_text(text: &str, renames: &[Rename], as_of: &str, item: Option<usize>) -> String {
    let lines = split_lines(text);
    let s = Stripped::of_lines(&lines, 1, lines.len(), 0);
    let hay: Vec<char> = s.chars.iter().map(|&c| fold_dot(c)).collect();
    let mut hits: Vec<(usize, usize)> = Vec::new();
    for (ri, r) in renames.iter().enumerate() {
        let pat = pattern(&r.old);
        let mut from = 0usize;
        while let Some(rest) = hay.get(from..) {
            let Some(p) = find_chars(rest, &pat) else {
                break;
            };
            hits.push((from + p, ri));
            from += p + 1;
        }
    }
    hits.sort_unstable();
    let mut out = String::new();
    for (pos, ri) in hits {
        let Some(r) = renames.get(ri) else {
            continue;
        };
        let flag = if as_of >= r.invalid_from.as_str() {
            "stale"
        } else {
            "valid_then"
        };
        let mut o = obj();
        if let Some(i) = item {
            o = o.n("item", i);
        }
        out.push_str(
            &o.n("line", s.line(pos))
                .s("old_name", &r.old)
                .s("invalid_from", &r.invalid_from)
                .arr("new_names", &r.new_names)
                .s("flag", flag)
                .end(),
        );
        out.push('\n');
    }
    out
}
