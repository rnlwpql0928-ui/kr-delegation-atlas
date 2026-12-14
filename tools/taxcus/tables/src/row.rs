//! 표 한 줄(조건 칸·세율 칸)을 누진 구간으로 읽는다. Lean `TaxCus.Bracket`과 같은 칸이다.

use crate::money::{parse_last_rate, parse_money, Ratio};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bracket {
    pub lo: u128,
    pub lo_incl: bool,
    pub hi: Option<u128>,
    pub hi_incl: bool,
    pub base: u128,
    pub rate: Ratio,
    pub anchor: u128,
    pub anchor_stated: bool,
    /// 원문 조건 칸 글
    pub cond_text: String,
    /// 원문 세율 칸 글
    pub rate_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Le,
    Lt,
    Gt,
    Ge,
}

const OPS: [(&str, Op); 4] = [
    ("이하", Op::Le),
    ("미만", Op::Lt),
    ("초과", Op::Gt),
    ("이상", Op::Ge),
];

/// 조건 칸에서 (금액, 말) 짝을 차례대로 읽는다. 금액이 아닌 조건(나이·퍼센트)이면 빈 목록.
fn cond_pairs(cond: &str) -> Vec<(u128, Op)> {
    let mut out = Vec::new();
    let mut rest = cond;
    loop {
        let next = OPS
            .iter()
            .filter_map(|(w, op)| rest.find(w).map(|p| (p, *w, *op)))
            .min_by_key(|(p, _, _)| *p);
        let Some((p, w, op)) = next else { break };
        let seg = rest[..p].trim();
        match parse_money(seg) {
            Some(v) => out.push((v, op)),
            None => return Vec::new(),
        }
        rest = &rest[p + w.len()..];
    }
    if !rest.trim().is_empty() {
        return Vec::new();
    }
    out
}

/// 칸 앞의 목록 표시(「가.」「1.」)를 뗀다.
fn strip_marker(s: &str) -> &str {
    let t = s.trim_start();
    let mut it = t.char_indices();
    if let Some((_, c)) = it.next() {
        let is_ga = ('가'..='하').contains(&c) && t[c.len_utf8()..].starts_with('.');
        if is_ga {
            return t[c.len_utf8() + 1..].trim_start();
        }
        if c.is_ascii_digit() {
            let end = t.find(|ch: char| !ch.is_ascii_digit()).unwrap_or(t.len());
            if t[end..].starts_with(". ") {
                return t[end + 1..].trim_start();
            }
        }
    }
    t
}

/// 조건 칸 → (아래 경계, 포함, 위 경계, 포함). 금액 조건이 아니면 `None`.
pub fn parse_cond(cond: &str) -> Option<(u128, bool, Option<u128>, bool)> {
    let pairs = cond_pairs(strip_marker(cond));
    let (mut lo, mut lo_incl, mut hi, mut hi_incl) = (0u128, true, None, true);
    let (mut seen_lo, mut seen_hi) = (false, false);
    for (v, op) in &pairs {
        match op {
            Op::Gt | Op::Ge if !seen_lo => {
                lo = *v;
                lo_incl = *op == Op::Ge;
                seen_lo = true;
            }
            Op::Le | Op::Lt if !seen_hi => {
                hi = Some(*v);
                hi_incl = *op == Op::Le;
                seen_hi = true;
            }
            _ => return None,
        }
    }
    if !seen_lo && !seen_hi {
        return None;
    }
    Some((lo, lo_incl, hi, hi_incl))
}

/// 세율 칸에서 「○○원을 초과하는 금액」「○○원 초과 금액」「○○원 초과금액」의 ○○을 찾는다.
fn find_anchor(s: &str) -> Option<u128> {
    let compact: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '(' && *c != ')')
        .collect();
    // 「(수입금액 － 100억원) × 0.2퍼센트」 꼴: 빼기 표 뒤의 금액.
    for minus in ['－', '−', '-'] {
        if let Some(p) = compact.find(minus) {
            let tail = &compact[p + minus.len_utf8()..];
            if let Some(q) = tail.find('원') {
                if let Some(v) = parse_money(&tail[..q + '원'.len_utf8()]) {
                    return Some(v);
                }
            }
        }
    }
    for key in [
        "을초과하는금액",
        "를초과하는금액",
        "초과하는금액",
        "초과금액",
    ] {
        if let Some(p) = compact.find(key) {
            let head = &compact[..p];
            // 앞쪽에서 「원」으로 끝나는 가장 긴 금액 꼬리를 찾는다.
            let chars: Vec<char> = head.chars().collect();
            for start in 0..chars.len() {
                let cand: String = chars[start..].iter().collect();
                if let Some(v) = parse_money(&cand) {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// 세율 칸 → (누적 세액, 세율, 기준 금액, 기준 금액이 적혀 있음). `lo`는 그 줄 아래 경계(고정 금액 줄의 기준).
pub fn parse_rate_cell(cell: &str, lo: u128) -> Result<(u128, Ratio, u128, bool), String> {
    let norm: String = cell.replace('＋', "+");
    let anchor = find_anchor(&norm);
    let rate = parse_last_rate(&norm);
    let (base_part, has_plus) = match norm.split_once('+') {
        Some((b, _)) => (b.trim().to_string(), true),
        None => (String::new(), false),
    };
    match (rate, has_plus) {
        (Some(r), true) => {
            let base = parse_money(&base_part)
                .ok_or_else(|| format!("누적 세액을 읽지 못함: {base_part}"))?;
            match anchor {
                Some(a) => Ok((base, r, a, true)),
                None => Err(format!("「초과하는 금액」 기준을 읽지 못함: {cell}")),
            }
        }
        (Some(r), false) => match anchor {
            Some(a) => Ok((0, r, a, true)),
            None => Ok((0, r, 0, false)),
        },
        (None, _) => match parse_money(&norm) {
            Some(v) => Ok((v, Ratio { num: 0, den: 1 }, lo, false)),
            None => Err(format!("세율 칸을 읽지 못함: {cell}")),
        },
    }
}

/// 표 하나를 구간 목록으로 읽는다. 금액 조건이 없는 줄(머리 줄)은 건너뛴다.
/// 조건 칸은 왼쪽부터 처음으로 금액 조건이 읽히는 칸, 세율 칸은 그 바로 오른쪽 칸이다.
pub fn read_table(rows: &[Vec<String>]) -> Result<Vec<Bracket>, String> {
    let mut out = Vec::new();
    for (k, row) in rows.iter().enumerate() {
        let Some(ci) = row.iter().position(|c| parse_cond(c).is_some()) else {
            continue;
        };
        let cond = &row[ci];
        let rate_cell = row
            .get(ci + 1)
            .ok_or_else(|| format!("{k}번째 줄에 세율 칸이 없음"))?;
        let (lo, lo_incl, hi, hi_incl) =
            parse_cond(cond).ok_or_else(|| format!("{k}번째 줄 조건을 읽지 못함"))?;
        let (base, rate, anchor, anchor_stated) =
            parse_rate_cell(rate_cell, lo).map_err(|e| format!("{k}번째 줄: {e}"))?;
        out.push(Bracket {
            lo,
            lo_incl,
            hi,
            hi_incl,
            base,
            rate,
            anchor,
            anchor_stated,
            cond_text: cond.clone(),
            rate_text: rate_cell.clone(),
        });
    }
    if out.is_empty() {
        return Err("금액 조건 줄이 없음(금액 표가 아님)".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cond_forms() {
        assert_eq!(
            parse_cond("1,400만원 이하"),
            Some((0, true, Some(14_000_000), true))
        );
        assert_eq!(
            parse_cond("1,400만원 초과 5,000만원 이하"),
            Some((14_000_000, false, Some(50_000_000), true))
        );
        assert_eq!(
            parse_cond("10억원 초과"),
            Some((1_000_000_000, false, None, true))
        );
        assert_eq!(
            parse_cond("1억원 이상 3억원 미만"),
            Some((100_000_000, true, Some(300_000_000), false))
        );
        assert_eq!(
            parse_cond("나. 100억원 초과 500억원 이하"),
            Some((10_000_000_000, false, Some(50_000_000_000), true))
        );
        assert_eq!(
            parse_cond("5천만원 이상 5억원 이하"),
            Some((50_000_000, true, Some(500_000_000), true))
        );
    }

    #[test]
    fn cond_rejects() {
        assert_eq!(parse_cond("만 65세 이상 만 70세 미만"), None);
        assert_eq!(parse_cond("10퍼센트 초과 40퍼센트 이하"), None);
        assert_eq!(parse_cond("과세표준"), None);
        assert_eq!(parse_cond("1억원 초과 2억원 초과"), None);
    }

    #[test]
    fn rate_cells() {
        assert_eq!(
            parse_rate_cell("과세표준의 6퍼센트", 0),
            Ok((0, Ratio { num: 6, den: 100 }, 0, false))
        );
        assert_eq!(
            parse_rate_cell(
                "1억7,406만원 + (5억원을 초과하는 금액의 42퍼센트)",
                500_000_000
            ),
            Ok((174_060_000, Ratio { num: 42, den: 100 }, 500_000_000, true))
        );
        assert_eq!(
            parse_rate_cell("10만원＋5,000만원 초과금액의 1,000분의 3", 50_000_000),
            Ok((100_000, Ratio { num: 3, den: 1000 }, 50_000_000, true))
        );
        assert_eq!(
            parse_rate_cell("3천만원+2억원을 초과하는 금액의 100분의 10", 200_000_000),
            Ok((30_000_000, Ratio { num: 10, den: 100 }, 200_000_000, true))
        );
        assert_eq!(
            parse_rate_cell("25만원", 1_250_000),
            Ok((250_000, Ratio { num: 0, den: 1 }, 1_250_000, false))
        );
        assert_eq!(
            parse_rate_cell(
                "3천만원 + (수입금액 － 100억원) × 0.2퍼센트",
                10_000_000_000
            ),
            Ok((
                30_000_000,
                Ratio { num: 2, den: 1000 },
                10_000_000_000,
                true
            ))
        );
        assert_eq!(
            parse_rate_cell(
                "3천만원 ＋ [(수입금액 － 100억원) × 1만분의 20]",
                10_000_000_000
            ),
            Ok((
                30_000_000,
                Ratio {
                    num: 20,
                    den: 10_000
                },
                10_000_000_000,
                true
            ))
        );
    }

    #[test]
    fn rate_cell_errors() {
        assert!(parse_rate_cell("기준가격 × (하락률 － 10퍼센트포인트)", 0).is_err());
        assert!(parse_rate_cell("가나다 + 15퍼센트", 0).is_err());
    }

    #[test]
    fn table_errors() {
        let rows = vec![
            vec!["나이".to_string(), "율".to_string()],
            vec!["만 70세 이상".to_string(), "100분의 40".to_string()],
        ];
        assert!(read_table(&rows).is_err());
        let no_rate = vec![vec!["1억원 이하".to_string()]];
        assert!(read_table(&no_rate).is_err());
    }
}
