//! 한국어 수·단위·비교말 읽기. 모두 판단만 하는 순수 함수다.

/// 원문 비교말. Lean `Housing.Cmp`의 넷과 같다(이상 ge, 초과 gt, 이하 le, 미만 lt).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cmp {
    Ge,
    Gt,
    Le,
    Lt,
}

impl Cmp {
    /// Lean 생성자 꼴(`.ge`).
    pub fn lean(self) -> &'static str {
        match self {
            Cmp::Ge => ".ge",
            Cmp::Gt => ".gt",
            Cmp::Le => ".le",
            Cmp::Lt => ".lt",
        }
    }

    /// JSON 칸 이름.
    pub fn code(self) -> &'static str {
        match self {
            Cmp::Ge => "ge",
            Cmp::Gt => "gt",
            Cmp::Le => "le",
            Cmp::Lt => "lt",
        }
    }

    /// Lean `Cmp.holds`와 같은 뜻: 값 `x`가 문턱 `t`를 만족한다.
    pub fn holds(self, t: u64, x: u64) -> bool {
        match self {
            Cmp::Ge => t <= x,
            Cmp::Gt => t < x,
            Cmp::Le => x <= t,
            Cmp::Lt => x < t,
        }
    }
}

/// 비교말 낱말과 뜻. 「이내」는 「이하」와 같은 닫힌 위 끝으로 읽는다(적힌 낱말은 따로 남긴다).
pub const CMP_WORDS: [(&str, Cmp); 5] = [
    ("이상", Cmp::Ge),
    ("초과", Cmp::Gt),
    ("이하", Cmp::Le),
    ("미만", Cmp::Lt),
    ("이내", Cmp::Le),
];

/// 읽는 단위. 「만원」「억원」은 수의 `만`·`억`과 단위 `원`으로 나뉘어 읽힌다.
pub const UNITS: [&str; 11] = [
    "제곱미터",
    "퍼센트",
    "개월",
    "세대",
    "미터",
    "원",
    "호",
    "층",
    "명",
    "년",
    "일",
];

/// 한글 음절인가.
pub fn is_hangul(c: char) -> bool {
    ('가'..='힣').contains(&c)
}

/// 앞 빈칸(띄어쓰기·탭·줄바꿈 없는 빈칸)을 건너뛴다.
pub fn skip_ws(s: &str) -> &str {
    s.trim_start_matches(char::is_whitespace)
}

/// 소수 자리 `d`를 가진 수: 값 = m / 10^d.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dec {
    pub m: u64,
    pub d: u32,
}

impl Dec {
    pub const ZERO: Dec = Dec { m: 0, d: 0 };

    pub fn int(m: u64) -> Dec {
        Dec { m, d: 0 }
    }

    /// 소수 자리 `d`로 늘린 정수. 자리가 줄거나 넘치면 None.
    pub fn scaled(self, d: u32) -> Option<u64> {
        let k = d.checked_sub(self.d)?;
        self.m.checked_mul(10u64.checked_pow(k)?)
    }

    fn add(self, o: Dec) -> Option<Dec> {
        let d = self.d.max(o.d);
        Some(Dec {
            m: self.scaled(d)?.checked_add(o.scaled(d)?)?,
            d,
        })
    }

    fn mul_int(self, k: u64) -> Option<Dec> {
        Some(Dec {
            m: self.m.checked_mul(k)?,
            d: self.d,
        })
    }

    fn normalized(mut self) -> Dec {
        while self.d > 0 && self.m.is_multiple_of(10) {
            self.m /= 10;
            self.d -= 1;
        }
        self
    }

    /// 사람이 읽는 꼴(m=25, d=1 → "2.5").
    pub fn show(self) -> String {
        if self.d == 0 {
            return self.m.to_string();
        }
        match 10u64.checked_pow(self.d) {
            Some(p) => format!(
                "{}.{:0width$}",
                self.m / p,
                self.m % p,
                width = self.d as usize
            ),
            None => format!("{}e-{}", self.m, self.d),
        }
    }
}

/// 아라비아 숫자(쉼표·소수점 포함) 하나를 읽는다.
fn take_plain(s: &str) -> Option<(Dec, &str)> {
    let b = s.as_bytes();
    if !b.first().is_some_and(u8::is_ascii_digit) {
        return None;
    }
    let mut i = 0;
    let mut m: u64 = 0;
    let mut d: u32 = 0;
    let mut frac = false;
    while let Some(&c) = b.get(i) {
        let next_digit = b.get(i + 1).is_some_and(u8::is_ascii_digit);
        if c.is_ascii_digit() {
            m = m.checked_mul(10)?.checked_add(u64::from(c - b'0'))?;
            if frac {
                d += 1;
            }
            i += 1;
        } else if c == b',' && !frac && next_digit {
            i += 1;
        } else if c == b'.' && !frac && next_digit {
            frac = true;
            i += 1;
        } else {
            break;
        }
    }
    Some((Dec { m, d }, &s[i..]))
}

/// 한국어 수 표기를 읽는다: 「5천만」=50000000, 「1억3천만」=130000000, 「5천500만」=55000000, 「1,000」=1000, 「2.5」.
/// 첫 글자가 숫자가 아니면 None.
pub fn parse_number(s: &str) -> Option<(Dec, &str)> {
    let (first, mut rest) = take_plain(s)?;
    let mut total = Dec::ZERO;
    let mut group = Dec::ZERO;
    let mut cur = Some(first);
    loop {
        let mut chars = rest.chars();
        let Some(c) = chars.next() else { break };
        let small = match c {
            '십' => Some(10u64),
            '백' => Some(100),
            '천' => Some(1000),
            _ => None,
        };
        if let Some(k) = small {
            group = group.add(cur.unwrap_or(Dec::int(1)).mul_int(k)?)?;
            cur = None;
            rest = chars.as_str();
        } else if c == '만' || c == '억' {
            let k: u64 = if c == '만' { 10_000 } else { 100_000_000 };
            let g = group.add(cur.unwrap_or(Dec::ZERO))?;
            total = total.add(g.mul_int(k)?)?;
            group = Dec::ZERO;
            cur = None;
            rest = chars.as_str();
        } else if cur.is_none() {
            match take_plain(rest) {
                Some((n, r)) => {
                    cur = Some(n);
                    rest = r;
                }
                None => break,
            }
        } else {
            break;
        }
    }
    let v = total.add(group)?.add(cur.unwrap_or(Dec::ZERO))?;
    Some((v.normalized(), rest))
}

/// 단위 하나를 읽는다.
pub fn take_unit(s: &str) -> Option<(&'static str, &str)> {
    UNITS
        .iter()
        .find_map(|u| s.strip_prefix(*u).map(|r| (*u, r)))
}

fn take_cmp(s: &str) -> Option<(Cmp, &'static str, &str)> {
    CMP_WORDS
        .iter()
        .find_map(|(w, c)| s.strip_prefix(*w).map(|r| (*c, *w, r)))
}

/// 수 + 단위를 읽는다(사이 빈칸 허용). 단위가 없으면 None.
pub fn parse_quantity(s: &str) -> Option<(Dec, &'static str, &str)> {
    let (v, r) = parse_number(s)?;
    let (u, r) = take_unit(skip_ws(r))?;
    Some((v, u, r))
}

/// 경계 하나: 수, 단위, 비교말.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    pub value: Dec,
    pub unit: &'static str,
    pub cmp: Cmp,
    pub word: &'static str,
}

enum BoundRead<'a> {
    NotQty,
    QtyNoCmp,
    Ok(Bound, &'a str),
}

fn read_bound(s: &str) -> BoundRead<'_> {
    let Some((value, unit, r)) = parse_quantity(s) else {
        return BoundRead::NotQty;
    };
    match take_cmp(skip_ws(r)) {
        Some((cmp, word, r2)) => BoundRead::Ok(
            Bound {
                value,
                unit,
                cmp,
                word,
            },
            r2,
        ),
        None => BoundRead::QtyNoCmp,
    }
}

/// 칸·호 글머리의 수 조건.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lead {
    /// 수 조건으로 시작하지 않는다.
    No,
    /// 적힌 순서대로 한두 경계.
    Cond(Vec<Bound>),
    /// 수 조건으로 시작하지만 끝까지 읽지 못했다(묶음 전체를 `unparsed`로 둔다).
    Bad { unit: &'static str, why: String },
}

/// 글머리가 「N단위 비교말」 한두 개(사이에 빈칸이나 `～`·`~`)로 시작하는지 읽는다.
pub fn parse_lead(text: &str) -> Lead {
    let s = skip_ws(text);
    let (b1, r) = match read_bound(s) {
        BoundRead::Ok(b, r) => (b, r),
        _ => return Lead::No,
    };
    let r1 = skip_ws(r);
    let (sep, r2) = match r1.strip_prefix(['～', '~', '∼']) {
        Some(x) => (true, skip_ws(x)),
        None => (false, r1),
    };
    match read_bound(r2) {
        BoundRead::Ok(b2, _) if b2.unit == b1.unit => Lead::Cond(vec![b1, b2]),
        BoundRead::Ok(b2, _) => Lead::Bad {
            unit: b1.unit,
            why: format!("두 경계의 단위가 다르다({}·{})", b1.unit, b2.unit),
        },
        BoundRead::QtyNoCmp => Lead::Bad {
            unit: b1.unit,
            why: "뒤 수에 읽을 수 있는 비교말이 없다".to_string(),
        },
        BoundRead::NotQty if sep => Lead::Bad {
            unit: b1.unit,
            why: "물결표 뒤를 읽지 못했다".to_string(),
        },
        BoundRead::NotQty => Lead::Cond(vec![b1]),
    }
}

/// 글 안에서 찾은 수 + 단위.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub value: Dec,
    pub unit: &'static str,
    pub start: usize,
    pub end: usize,
}

/// 글 안의 「수+단위」를 모두 찾는다. 「제N호」 같은 번호와 「2019년 10월 22일」 같은 날짜는 뺀다.
pub fn scan_quantities(text: &str) -> Vec<Found> {
    let mut out = Vec::new();
    let mut next = 0usize;
    for (pos, c) in text.char_indices() {
        if pos < next || !c.is_ascii_digit() {
            continue;
        }
        let before = &text[..pos];
        let prev = before.chars().next_back();
        if prev.is_some_and(|p| p.is_ascii_digit() || p == ',' || p == '.' || p == '제') {
            continue;
        }
        let Some((value, unit, rest)) = parse_quantity(&text[pos..]) else {
            continue;
        };
        let end = text.len() - rest.len();
        next = end;
        if unit == "년" {
            let r = skip_ws(rest);
            let n = r.bytes().take_while(u8::is_ascii_digit).count();
            if n > 0 && r[n..].starts_with('월') {
                continue;
            }
        }
        if unit == "일" && before.trim_end().ends_with('월') {
            continue;
        }
        out.push(Found {
            value,
            unit,
            start: pos,
            end,
        });
    }
    out
}
