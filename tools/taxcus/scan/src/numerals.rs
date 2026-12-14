//! 한글 수사 읽기(일~구·십·백·천·만·억, 열·스물 같은 고유어 최소한)와 「숫자(한글 수)」 짝 찾기.

use crate::util::Pat;

/// (분자, 분모)
pub type Ratio = (i128, i128);

const UNITS: [&str; 16] = [
    "일",
    "년",
    "개월",
    "월",
    "명",
    "배",
    "회",
    "시간",
    "원",
    "주",
    "세",
    "개",
    "퍼센트",
    "층",
    "건",
    "가지",
];
const DAYS: [(&str, i128); 11] = [
    ("하루", 1),
    ("이틀", 2),
    ("사흘", 3),
    ("나흘", 4),
    ("닷새", 5),
    ("엿새", 6),
    ("이레", 7),
    ("여드레", 8),
    ("아흐레", 9),
    ("열흘", 10),
    ("보름", 15),
];
const TENS: [(&str, i128); 10] = [
    ("스물", 20),
    ("스무", 20),
    ("서른", 30),
    ("마흔", 40),
    ("쉰", 50),
    ("예순", 60),
    ("일흔", 70),
    ("여든", 80),
    ("아흔", 90),
    ("열", 10),
];
const ONES: [(&str, i128); 15] = [
    ("하나", 1),
    ("한", 1),
    ("둘", 2),
    ("두", 2),
    ("셋", 3),
    ("세", 3),
    ("석", 3),
    ("넷", 4),
    ("네", 4),
    ("넉", 4),
    ("다섯", 5),
    ("여섯", 6),
    ("일곱", 7),
    ("여덟", 8),
    ("아홉", 9),
];

fn sino_digit(c: char) -> Option<i128> {
    match c {
        '영' => Some(0),
        '일' => Some(1),
        '이' => Some(2),
        '삼' => Some(3),
        '사' => Some(4),
        '오' => Some(5),
        '육' | '륙' => Some(6),
        '칠' => Some(7),
        '팔' => Some(8),
        '구' => Some(9),
        _ => None,
    }
}

fn small_unit(c: char) -> Option<i128> {
    match c {
        '십' => Some(10),
        '백' => Some(100),
        '천' => Some(1000),
        _ => None,
    }
}

fn big_unit(c: char) -> Option<i128> {
    match c {
        '만' => Some(10_000),
        '억' => Some(100_000_000),
        _ => None,
    }
}

/// 한자어 수: `삼천오백` → 3500. 숫자 글자가 둘 잇따르면 읽지 않는다.
pub fn sino(s: &str) -> Option<i128> {
    if s.is_empty() {
        return None;
    }
    let (mut total, mut section) = (0i128, 0i128);
    let mut digit: Option<i128> = None;
    for c in s.chars() {
        if let Some(d) = sino_digit(c) {
            if digit.is_some() {
                return None;
            }
            digit = Some(d);
            continue;
        }
        if let Some(u) = small_unit(c) {
            section += digit.take().unwrap_or(1) * u;
            continue;
        }
        let u = big_unit(c)?;
        section += digit.take().unwrap_or(0);
        if section == 0 {
            section = 1;
        }
        total += section * u;
        section = 0;
    }
    Some(total + section + digit.unwrap_or(0))
}

/// 고유어 수: `열다섯` → 15, `스물` → 20.
pub fn native(s: &str) -> Option<i128> {
    let mut rest = s;
    let mut v = 0i128;
    let mut any = false;
    for (w, n) in TENS {
        if let Some(r) = rest.strip_prefix(w) {
            v += n;
            rest = r;
            any = true;
            break;
        }
    }
    if !rest.is_empty() {
        let n = ONES.iter().find(|(w, _)| *w == rest).map(|(_, n)| *n)?;
        v += n;
        any = true;
    }
    if any {
        Some(v)
    } else {
        None
    }
}

fn int_vals(s: &str, allow_unit: bool) -> Vec<i128> {
    let mut out = Vec::new();
    let cuts: Vec<usize> = s
        .char_indices()
        .map(|(i, _)| i)
        .skip(1)
        .chain(std::iter::once(s.len()))
        .collect();
    for &k in cuts.iter().rev() {
        let (head, tail) = s.split_at(k);
        if !tail.is_empty() && (!allow_unit || !UNITS.contains(&tail)) {
            continue;
        }
        if let Some(v) = sino(head) {
            out.push(v);
        }
        if let Some(v) = native(head) {
            out.push(v);
        }
    }
    out
}

/// 한글로 풀어 쓴 수의 가능한 값들(단위 글자 `일`이 숫자 `일`과 겹치면 둘 다).
pub fn korean_values(s: &str) -> Vec<Ratio> {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let mut out: Vec<Ratio> = Vec::new();
    if t.is_empty() || !t.chars().all(|c| ('가'..='힣').contains(&c)) {
        return out;
    }
    if let Some((den, num)) = t.split_once("분의") {
        for d in int_vals(den, false) {
            for n in int_vals(num, true) {
                if d != 0 {
                    out.push((n, d));
                }
            }
        }
    } else {
        for v in int_vals(&t, true) {
            out.push((v, 1));
        }
        for (w, n) in DAYS {
            if t == w || matches!(t.strip_prefix(w), Some("간") | Some("동안")) {
                out.push((n, 1));
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn ratio_eq(a: Ratio, b: Ratio) -> bool {
    match (a.0.checked_mul(b.1), b.0.checked_mul(a.1)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

fn num_str(s: &str) -> Option<Ratio> {
    let s = s.replace(',', "");
    match s.split_once('.') {
        Some((a, b)) => {
            let den = 10i128.checked_pow(u32::try_from(b.len()).ok()?)?;
            let whole: i128 = a.parse().ok()?;
            let frac: i128 = b.parse().ok()?;
            Some((whole.checked_mul(den)?.checked_add(frac)?, den))
        }
        None => s.parse::<i128>().ok().map(|v| (v, 1)),
    }
}

fn arabic_value(c: &regex::Captures) -> Option<Ratio> {
    if let (Some(d), Some(n)) = (c.get(1), c.get(2)) {
        let (dv, _) = num_str(d.as_str())?;
        let (nv, _) = num_str(n.as_str())?;
        if dv == 0 {
            return None;
        }
        return Some((nv, dv));
    }
    c.get(3).and_then(|m| num_str(m.as_str()))
}

fn korean_tails(before: &str) -> Vec<String> {
    let toks: Vec<&str> = before.split_whitespace().collect();
    let ok = |s: &str| s.chars().count() >= 2 && s.chars().all(|c| ('가'..='힣').contains(&c));
    let mut v = Vec::new();
    if let Some(l) = toks.last() {
        if ok(l) {
            v.push((*l).to_string());
        }
    }
    if toks.len() >= 2 {
        let j = format!("{}{}", toks[toks.len() - 2], toks[toks.len() - 1]);
        if ok(&j) && j.contains("분의") {
            v.push(j);
        }
    }
    v
}

#[derive(Clone, Debug)]
pub struct Pair {
    pub arabic: String,
    pub korean: String,
    pub value: Ratio,
    pub korean_values: Vec<Ratio>,
}

impl Pair {
    pub fn matches(&self) -> bool {
        self.korean_values.iter().any(|k| ratio_eq(*k, self.value))
    }
}

/// 한 줄에서 「아라비아 숫자(한글 수)」와 「한글 수(아라비아 숫자)」 짝을 찾는다.
pub fn find_pairs(p: &Pat, s: &str) -> Vec<Pair> {
    let mut out = Vec::new();
    for c in p.paren.captures_iter(s) {
        let (Some(all), Some(inner)) = (c.get(0), c.get(1)) else {
            continue;
        };
        let before = &s[..all.start()];
        let inner_s = inner.as_str();
        if inner_s.chars().any(|ch| ch.is_ascii_digit()) {
            let Some(a) = p.arabic_inner.captures(inner_s) else {
                continue;
            };
            let Some(v) = arabic_value(&a) else {
                continue;
            };
            for tail in korean_tails(before) {
                let ks = korean_values(&tail);
                if !ks.is_empty() {
                    out.push(Pair {
                        arabic: inner_s.trim().to_string(),
                        korean: tail,
                        value: v,
                        korean_values: ks,
                    });
                    break;
                }
            }
        } else {
            let Some(a) = p.arabic_tail.captures(before) else {
                continue;
            };
            let Some(v) = arabic_value(&a) else {
                continue;
            };
            let ks = korean_values(inner_s);
            if !ks.is_empty() {
                out.push(Pair {
                    arabic: a
                        .get(0)
                        .map(|m| m.as_str().trim().to_string())
                        .unwrap_or_default(),
                    korean: inner_s.trim().to_string(),
                    value: v,
                    korean_values: ks,
                });
            }
        }
    }
    out
}
