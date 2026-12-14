//! Lean `TaxCus/Bracket.lean`의 확인 함수를 같은 뜻으로 옮긴 것. 생성기가 정리의 꼴(성립 / 성립하지 않음과
//! 처음 어긋난 값)을 고르는 데만 쓰고, 참·거짓의 근거는 Lean 커널이다. 두 쪽이 다르면 `lake build`가 깨진다.
//! 뺄셈은 Lean `Nat`처럼 0 아래로 내려가지 않고, 0으로 나누면 0이다.

use crate::row::Bracket;

fn nat_div(a: u128, b: u128) -> u128 {
    a.checked_div(b).unwrap_or(0)
}

fn nat_mod(a: u128, b: u128) -> u128 {
    a.checked_rem(b).unwrap_or(a)
}

pub fn apply(b: &Bracket, w: u128) -> u128 {
    nat_div(w * b.rate.num, b.rate.den)
}

fn exact_on(b: &Bracket, w: u128) -> bool {
    b.rate.den != 0 && nat_mod(w * b.rate.num, b.rate.den) == 0
}

pub fn tax_at(b: &Bracket, x: u128) -> u128 {
    b.base + apply(b, x.saturating_sub(b.anchor))
}

fn iv(b: &Bracket) -> (u128, Option<u128>) {
    let lo = if b.lo_incl { b.lo } else { b.lo + 1 };
    let hi =
        b.hi.map(|h| if b.hi_incl { h } else { h.saturating_sub(1) });
    (lo, hi)
}

fn iv_chain(s: u128, l: &[(u128, Option<u128>)]) -> bool {
    match l {
        [] => false,
        [i] => i.0 == s && i.1.is_none(),
        [i, rest @ ..] => i.0 == s && matches!(i.1, Some(h) if s <= h && iv_chain(h + 1, rest)),
    }
}

fn one_sided(l: &[Bracket]) -> bool {
    match l {
        [] => true,
        [b] => b.hi.is_none(),
        [a, b, ..] => a.hi == Some(b.lo) && a.hi_incl != b.lo_incl && one_sided(&l[1..]),
    }
}

/// Lean `startOf`: 첫 줄 정수 구간의 아래 끝.
pub fn start_of(l: &[Bracket]) -> u128 {
    l.first().map_or(0, |b| iv(b).0)
}

pub fn wf(l: &[Bracket]) -> bool {
    let ivs: Vec<_> = l.iter().map(iv).collect();
    one_sided(l) && iv_chain(start_of(l), &ivs)
}

fn join_at(a: &Bracket, b: &Bracket, h: u128) -> bool {
    exact_on(a, h.saturating_sub(a.anchor))
        && exact_on(b, h.saturating_sub(b.anchor))
        && tax_at(a, h) == tax_at(b, h)
}

fn cont_ok(l: &[Bracket]) -> bool {
    match l {
        [] | [_] => true,
        [a, b, ..] => matches!(a.hi, Some(h) if join_at(a, b, h)) && cont_ok(&l[1..]),
    }
}

pub fn cont(l: &[Bracket]) -> bool {
    !l.is_empty() && cont_ok(l)
}

/// Lean `contBad 0 rows`와 같은 값.
pub fn cont_bad(l: &[Bracket]) -> Option<(usize, u128, u128)> {
    for i in 0..l.len().saturating_sub(1) {
        let (a, b) = (&l[i], &l[i + 1]);
        match a.hi {
            None => return Some((i + 1, b.base, 0)),
            Some(h) => {
                if !join_at(a, b, h) {
                    return Some((i + 1, tax_at(b, h), tax_at(a, h)));
                }
            }
        }
    }
    None
}

pub fn anchors_ok(l: &[Bracket]) -> bool {
    l.iter().all(|b| !b.anchor_stated || b.anchor == b.lo)
}

pub fn rates_mono(l: &[Bracket]) -> bool {
    l.windows(2)
        .all(|w| w[0].rate.num * w[1].rate.den <= w[1].rate.num * w[0].rate.den)
}

fn row_scaled(k: u128, a: &Bracket, b: &Bracket) -> bool {
    a.lo == b.lo
        && a.lo_incl == b.lo_incl
        && a.hi == b.hi
        && a.hi_incl == b.hi_incl
        && a.anchor == b.anchor
        && b.base * k == a.base
        && b.rate.num * a.rate.den * k == a.rate.num * b.rate.den
}

pub fn scaled_eq(k: u128, t: &[Bracket], u: &[Bracket]) -> bool {
    t.len() == u.len() && t.iter().zip(u).all(|(a, b)| row_scaled(k, a, b))
}

/// Lean `scaledBad k 0 t u`와 같은 값.
pub fn scaled_bad(k: u128, t: &[Bracket], u: &[Bracket]) -> Option<usize> {
    for i in 0..t.len().max(u.len()) {
        match (t.get(i), u.get(i)) {
            (Some(a), Some(b)) if row_scaled(k, a, b) => {}
            (None, None) => return None,
            _ => return Some(i),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::Ratio;

    fn br(lo: u128, lo_incl: bool, hi: Option<u128>, base: u128, n: u128, anchor: u128) -> Bracket {
        Bracket {
            lo,
            lo_incl,
            hi,
            hi_incl: true,
            base,
            rate: Ratio { num: n, den: 100 },
            anchor,
            anchor_stated: anchor != 0,
            cond_text: String::new(),
            rate_text: String::new(),
        }
    }

    fn good() -> Vec<Bracket> {
        vec![
            br(0, true, Some(100), 0, 10, 0),
            br(100, false, Some(300), 10, 20, 100),
            br(300, false, None, 50, 30, 300),
        ]
    }

    #[test]
    fn good_table_passes() {
        let g = good();
        assert!(wf(&g) && cont(&g) && anchors_ok(&g) && rates_mono(&g));
        assert_eq!(cont_bad(&g), None);
    }

    #[test]
    fn bad_tables_fail_like_lean_tests() {
        let mut b = good();
        b[1].base = 12;
        assert!(!cont(&b));
        assert_eq!(cont_bad(&b), Some((1, 12, 10)));
        let mut c = good();
        c[1].lo_incl = true;
        assert!(!wf(&c));
        let mut d = good();
        d[1].anchor = 120;
        assert!(!anchors_ok(&d));
    }

    #[test]
    fn scaled_tenth() {
        let g = good();
        let mut t = vec![
            br(0, true, Some(100), 0, 1, 0),
            br(100, false, Some(300), 1, 2, 100),
            br(300, false, None, 5, 3, 300),
        ];
        assert!(scaled_eq(10, &g, &t));
        t[2].base = 6;
        assert_eq!(scaled_bad(10, &g, &t), Some(2));
        assert_eq!(scaled_bad(10, &g, &t[..2]), Some(2));
    }
}
