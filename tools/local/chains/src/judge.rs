//! 위임 문구 한 줄 판정. 모두 순수 함수이고, 글은 글자(char) 단위로만 다룬다.
//!
//! 차례: 숫자 테두리 → 「각 호의 범위」(bounds_in_items) → 하위 법령에 넘긴 범위
//! (range_in_lower_law) → 숫자 없는 기준 바꾸기(other) → 사항만 넘김(matter).

use serde_json::{Value, json};

/// 사슬 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    NumericRange,
    Other,
    Matter,
}

impl Class {
    pub fn as_str(self) -> &'static str {
        match self {
            Class::NumericRange => "numeric_range",
            Class::Other => "other",
            Class::Matter => "matter",
        }
    }

    pub fn parse(s: &str) -> Option<Class> {
        match s {
            "numeric_range" => Some(Class::NumericRange),
            "other" => Some(Class::Other),
            "matter" => Some(Class::Matter),
            _ => None,
        }
    }
}

/// 범위 꼴.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeOp {
    Le,
    Lt,
    Ge,
    Gt,
    Between,
    Pm,
    Scope,
}

impl RangeOp {
    pub fn as_str(self) -> &'static str {
        match self {
            RangeOp::Le => "le",
            RangeOp::Lt => "lt",
            RangeOp::Ge => "ge",
            RangeOp::Gt => "gt",
            RangeOp::Between => "between",
            RangeOp::Pm => "pm",
            RangeOp::Scope => "scope",
        }
    }
}

/// 문구가 넘기는 자치법규 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalKind {
    Unknown,
    Ordinance,
    Rule,
    Both,
}

impl LocalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            LocalKind::Unknown => "",
            LocalKind::Ordinance => "ordinance",
            LocalKind::Rule => "rule",
            LocalKind::Both => "both",
        }
    }
}

/// 숫자 테두리.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    pub op: RangeOp,
    /// 아래 끝(분수 글자 `분자/분모`). 없으면 빈 글.
    pub lo: String,
    /// 위 끝. scope·pm은 여기에 크기를 둔다.
    pub hi: String,
    pub unit: String,
    /// 문구 안의 연속 부분 글 그대로.
    pub text: String,
}

/// 판정 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judgment {
    pub class: Class,
    pub range: Option<Range>,
    pub notes: Vec<String>,
    pub local_kind: LocalKind,
}

impl Judgment {
    pub fn to_json(&self) -> Value {
        let range = self.range.as_ref().map(|r| {
            json!({"op": r.op.as_str(), "lo": r.lo, "hi": r.hi, "unit": r.unit, "text": r.text})
        });
        json!({
            "class": self.class.as_str(),
            "range": range,
            "notes": self.notes,
            "local_kind": self.local_kind.as_str(),
        })
    }
}

// ---------------------------------------------------------------- 글자 도우미

fn at(c: &[char], i: usize, s: &str) -> bool {
    s.chars()
        .enumerate()
        .all(|(n, ch)| c.get(i + n) == Some(&ch))
}

fn clen(s: &str) -> usize {
    s.chars().count()
}

fn skip_spaces(c: &[char], mut i: usize) -> usize {
    while i < c.len() && c[i].is_whitespace() {
        i += 1;
    }
    i
}

fn find_from(c: &[char], from: usize, to: usize, s: &str) -> Option<usize> {
    (from..to.min(c.len())).find(|&i| at(c, i, s))
}

fn contains(c: &[char], s: &str) -> bool {
    find_from(c, 0, c.len(), s).is_some()
}

fn slice(c: &[char], a: usize, b: usize) -> String {
    let b = b.min(c.len());
    let a = a.min(b);
    c[a..b].iter().collect()
}

fn is_digit_at(c: &[char], i: usize) -> bool {
    c.get(i).is_some_and(|d| d.is_ascii_digit())
}

/// 괄호 「(…)」「[…]」를 건너뛴다(120글자 안에서 닫힐 때만).
fn skip_bracket(c: &[char], i: usize) -> usize {
    let open = match c.get(i) {
        Some('(') => '(',
        Some('[') => '[',
        _ => return i,
    };
    let close = if open == '(' { ')' } else { ']' };
    let mut depth = 0usize;
    let end = (i + 120).min(c.len());
    for (k, ch) in c.iter().enumerate().take(end).skip(i) {
        if *ch == open {
            depth += 1;
        } else if *ch == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return k + 1;
            }
        }
    }
    i
}

// ---------------------------------------------------------------- 숫자

/// 십진수 값 = int / 10^scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Dec {
    int: u128,
    scale: u32,
}

impl Dec {
    fn shift(self, k: u32) -> Option<Dec> {
        Some(Dec {
            int: self.int.checked_mul(10u128.checked_pow(k)?)?,
            scale: self.scale,
        })
    }

    fn add(self, o: Dec) -> Option<Dec> {
        let s = self.scale.max(o.scale);
        let a = self.int.checked_mul(10u128.checked_pow(s - self.scale)?)?;
        let b = o.int.checked_mul(10u128.checked_pow(s - o.scale)?)?;
        Some(Dec {
            int: a.checked_add(b)?,
            scale: s,
        })
    }

    fn den(self) -> Option<u128> {
        10u128.checked_pow(self.scale)
    }
}

/// 아라비아 숫자 하나(「10,000」「2.3」).
fn parse_digits(c: &[char], i: usize) -> Option<(Dec, usize)> {
    let mut j = i;
    let mut int: u128 = 0;
    let mut scale = 0u32;
    let mut any = false;
    let mut frac = false;
    while j < c.len() {
        let ch = c[j];
        if ch.is_ascii_digit() {
            int = int
                .checked_mul(10)?
                .checked_add(u128::from(ch as u32 - '0' as u32))?;
            if frac {
                scale += 1;
            }
            any = true;
            j += 1;
        } else if ch == ','
            && any
            && !frac
            && (1..=3).all(|k| is_digit_at(c, j + k))
            && !is_digit_at(c, j + 4)
        {
            j += 1;
        } else if ch == '.' && any && !frac && is_digit_at(c, j + 1) {
            frac = true;
            j += 1;
        } else {
            break;
        }
    }
    if any {
        Some((Dec { int, scale }, j))
    } else {
        None
    }
}

/// 한글 자리 낱말까지 읽은 금액(「3천만」「1억5천만」「1천」).
fn parse_amount(c: &[char], i: usize) -> Option<(Dec, usize)> {
    let mut total = Dec { int: 0, scale: 0 };
    let mut j = i;
    loop {
        let (mut cur, next) = parse_digits(c, j)?;
        j = next;
        let small = match c.get(j) {
            Some('십') => Some(1),
            Some('백') => Some(2),
            Some('천') => Some(3),
            _ => None,
        };
        if let Some(k) = small {
            cur = cur.shift(k)?;
            j += 1;
        }
        let big = match c.get(j) {
            Some('만') => Some(4),
            Some('억') => Some(8),
            _ => None,
        };
        match big {
            Some(k) => {
                cur = cur.shift(k)?;
                j += 1;
                total = total.add(cur)?;
                if is_digit_at(c, j) {
                    continue;
                }
                return Some((total, j));
            }
            None => {
                total = total.add(cur)?;
                return Some((total, j));
            }
        }
    }
}

/// 「2028년 12월 31일」「7월 16일」 같은 날짜면 그 끝.
fn date_end(c: &[char], i: usize) -> Option<usize> {
    let (_, j) = parse_digits(c, i)?;
    match c.get(j) {
        Some('년') => {
            let k = skip_spaces(c, j + 1);
            let (_, m) = parse_digits(c, k)?;
            if c.get(m) != Some(&'월') {
                return None;
            }
            let d0 = skip_spaces(c, m + 1);
            match parse_digits(c, d0) {
                Some((_, d)) if c.get(d) == Some(&'일') => Some(d + 1),
                _ => Some(m + 1),
            }
        }
        Some('월') => {
            let k = skip_spaces(c, j + 1);
            let (_, d) = parse_digits(c, k)?;
            if c.get(d) == Some(&'일') {
                Some(d + 1)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// 조문을 가리키는 번호인가(「제3호」「제8조의2」「별표 4」).
fn is_reference(c: &[char], i: usize) -> bool {
    let mut k = i;
    if k > 0 && c[k - 1] == ' ' {
        k -= 1;
    }
    if k > 0 && c[k - 1] == '제' {
        return true;
    }
    if i >= 2
        && c[i - 1] == '의'
        && (matches!(c[i - 2], '조' | '항' | '호' | '목') || c[i - 2].is_ascii_digit())
    {
        return true;
    }
    let before = slice(c, i.saturating_sub(3), i);
    let before = before.trim_end();
    before.ends_with("별표") || before.ends_with("별지")
}

/// 숫자 한 덩이와 그 단위.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Qty {
    num: u128,
    den: u128,
    unit: String,
    start: usize,
    end: usize,
}

impl Qty {
    fn frac(&self) -> String {
        format!("{}/{}", self.num, self.den)
    }
}

const UNITS: &[(&str, &str)] = &[
    ("제곱킬로미터", "제곱킬로미터"),
    ("제곱미터", "m2"),
    ("㎡", "m2"),
    ("m²", "m2"),
    ("m2", "m2"),
    ("킬로미터", "킬로미터"),
    ("센티미터", "센티미터"),
    ("밀리미터", "밀리미터"),
    ("미터", "m"),
    ("킬로그램", "킬로그램"),
    ("킬로와트", "킬로와트"),
    ("데시벨", "데시벨"),
    ("리터", "리터"),
    ("톤", "톤"),
    ("개월", "month"),
    ("시간", "hour"),
    ("세대", "count"),
    ("가구", "count"),
    ("년", "year"),
    ("일", "day"),
    ("월", "month"),
    ("원", "won"),
    ("회", "count"),
    ("명", "count"),
    ("개", "count"),
    ("대", "count"),
    ("건", "count"),
    ("층", "floor"),
    ("인", "count"),
    ("분", "분"),
    ("km", "km"),
    ("m", "m"),
];

fn parse_quantity(c: &[char], i: usize) -> Option<Qty> {
    let (a, j) = parse_amount(c, i)?;
    let k = skip_spaces(c, j);
    if at(c, k, "분의") {
        let m = skip_spaces(c, k + 2);
        let (b, e) = parse_amount(c, m)?;
        let num = b.int.checked_mul(a.den()?)?;
        let den = a.int.checked_mul(b.den()?)?;
        if den == 0 {
            return None;
        }
        return Some(Qty {
            num,
            den,
            unit: "ratio".to_string(),
            start: i,
            end: e,
        });
    }
    for (word, width, hundred) in [
        ("퍼센트", 3, true),
        ("%", 1, true),
        ("％", 1, true),
        ("배", 1, false),
    ] {
        if at(c, j, word) {
            let den = if hundred {
                a.den()?.checked_mul(100)?
            } else {
                a.den()?
            };
            return Some(Qty {
                num: a.int,
                den,
                unit: "ratio".to_string(),
                start: i,
                end: j + width,
            });
        }
    }
    for (word, unit) in UNITS {
        let n = clen(word);
        if at(c, j, word) {
            return Some(Qty {
                num: a.int,
                den: a.den()?,
                unit: (*unit).to_string(),
                start: i,
                end: j + n,
            });
        }
        if n >= 2 && k > j && at(c, k, word) {
            return Some(Qty {
                num: a.int,
                den: a.den()?,
                unit: (*unit).to_string(),
                start: i,
                end: k + n,
            });
        }
    }
    Some(Qty {
        num: a.int,
        den: a.den()?,
        unit: String::new(),
        start: i,
        end: j,
    })
}

/// 문구의 숫자 덩이를 모두 찾는다(조문 번호·날짜·목록 번호는 뺀다).
fn scan(c: &[char]) -> Vec<Qty> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let prev_numeric =
            i > 0 && (c[i - 1].is_ascii_digit() || c[i - 1] == '.' || c[i - 1] == ',');
        if !c[i].is_ascii_digit() || prev_numeric {
            i += 1;
            continue;
        }
        if let Some(e) = date_end(c, i) {
            i = e;
            continue;
        }
        let run_end = parse_digits(c, i).map_or(i + 1, |(_, e)| e);
        let list_marker = c.get(run_end) == Some(&')')
            || (c.get(run_end) == Some(&'.') && !is_digit_at(c, run_end + 1));
        if is_reference(c, i) || list_marker {
            i = run_end;
            continue;
        }
        match parse_quantity(c, i) {
            Some(q) => {
                i = q.end.max(i + 1);
                out.push(q);
            }
            None => i = run_end,
        }
    }
    out
}

// ---------------------------------------------------------------- 범위 낱말

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Word {
    Ge,
    Le,
    Lt,
    Gt,
    NotExceed,
    Scope,
    UpTo,
    Limit,
}

/// 숫자 덩이 바로 뒤(괄호는 건너뜀)의 범위 낱말과 그 끝.
fn range_word(c: &[char], from: usize) -> Option<(Word, usize)> {
    let k = skip_spaces(c, skip_bracket(c, skip_spaces(c, from)));
    let plain: [(&str, Word); 10] = [
        ("이상", Word::Ge),
        ("이하", Word::Le),
        ("이내", Word::Le),
        ("미만", Word::Lt),
        ("초과하지 아니하는", Word::NotExceed),
        ("초과하지 않는", Word::NotExceed),
        ("초과", Word::Gt),
        ("범위", Word::Scope),
        ("까지", Word::UpTo),
        ("한도", Word::Limit),
    ];
    for (w, kind) in plain {
        if at(c, k, w) {
            return Some((kind, k + clen(w)));
        }
    }
    for p in ["의", "을", "를"] {
        if !at(c, k, p) {
            continue;
        }
        let m = skip_spaces(c, k + 1);
        let after: [(&str, Word); 7] = [
            ("범위", Word::Scope),
            ("초과하지 아니하는", Word::NotExceed),
            ("초과하지 않는", Word::NotExceed),
            ("넘지 아니하는", Word::NotExceed),
            ("넘지 않는", Word::NotExceed),
            ("한도", Word::Limit),
            ("초과", Word::Gt),
        ];
        for (w, kind) in after {
            if at(c, m, w) {
                return Some((kind, m + clen(w)));
            }
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cont {
    /// 테두리다. 근거 글의 끝.
    Strong(usize),
    /// 테두리로 보되 사람이 볼 것(「60일 이내의 기간」).
    Weak(usize),
    /// 조건이다(「1천제곱미터 이상인 건축물」).
    Condition,
    /// 모르겠다.
    Unclear,
}

fn first_match(c: &[char], i: usize, words: &[&str]) -> Option<usize> {
    words.iter().find(|w| at(c, i, w)).map(|w| i + clen(w))
}

/// 범위 낱말 뒤가 「테두리」인지 「조건」인지.
fn continuation(c: &[char], word: Word, e: usize) -> Cont {
    match word {
        Word::Scope | Word::Limit => {
            match first_match(
                c,
                e,
                &[
                    "에서",
                    " 내에서",
                    "내에서",
                    " 안에서",
                    "안에서",
                    " 내",
                    "내",
                    "로",
                    "안",
                ],
            ) {
                Some(end) => Cont::Strong(end),
                None => Cont::Unclear,
            }
        }
        Word::NotExceed => {
            let k = skip_spaces(c, e);
            match first_match(
                c,
                k,
                &["범위에서", "범위 내", "범위 안", "범위", "금액", "한도"],
            ) {
                Some(end) => Cont::Strong(end),
                None => Cont::Unclear,
            }
        }
        Word::UpTo => {
            let k = skip_spaces(c, e);
            if k == e {
                return Cont::Condition;
            }
            let verbs = [
                "초과하여",
                "가산",
                "인상",
                "인하",
                "감면",
                "경감",
                "늘리",
                "높이",
                "낮추",
                "줄이",
                "가감",
                "감액",
                "증액",
                "상향",
                "하향",
                "완화",
                "강화",
            ];
            match first_match(c, k, &verbs) {
                Some(end) => Cont::Strong(end),
                None => Cont::Condition,
            }
        }
        Word::Gt => {
            if at(c, e, "하여") {
                Cont::Unclear
            } else {
                Cont::Condition
            }
        }
        Word::Ge | Word::Le | Word::Lt => {
            if first_match(c, e, &["로서", "로써", "으로서", "으로써"]).is_some() {
                return Cont::Condition;
            }
            let strong = [
                "의 범위에서",
                "의 범위 내에서",
                "의 범위 안에서",
                "의 범위",
                "의범위",
                " 범위에서",
                " 범위",
                "에서",
                "으로",
                "로",
                "의 금액",
                "의 한도",
            ];
            if let Some(end) = first_match(c, e, &strong) {
                return Cont::Strong(end);
            }
            let weak = [
                "의 기간",
                "의 비율",
                "의 세율",
                "의 가산금",
                "의 횟수",
                "의 거리",
                "의 높이",
                "의 면적",
                "의 금리",
                "의 이율",
            ];
            if let Some(end) = first_match(c, e, &weak) {
                return Cont::Weak(end);
            }
            let condition = [
                "인",
                "일",
                "지난",
                "된",
                "되",
                "경과",
                "이어야",
                "이 ",
                "이면",
                "에 해당",
                "에 이르",
            ];
            if first_match(c, e, &condition).is_some() {
                return Cont::Condition;
            }
            Cont::Unclear
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Hit {
    op: RangeOp,
    lo: String,
    hi: String,
    unit: String,
    start: usize,
    end: usize,
    weak: bool,
    upto: bool,
}

enum Eval {
    Hit(Hit, bool),
    Condition,
    Unclear,
}

fn between(q: &Qty, q2: &Qty, end: usize, weak: bool) -> Hit {
    let unit = if q.unit == q2.unit {
        q.unit.clone()
    } else {
        format!("{}|{}", q.unit, q2.unit)
    };
    Hit {
        op: RangeOp::Between,
        lo: q.frac(),
        hi: q2.frac(),
        unit,
        start: q.start,
        end,
        weak,
        upto: false,
    }
}

fn from_cont(cont: Cont, make: impl FnOnce(usize, bool) -> Hit, used_next: bool) -> Eval {
    match cont {
        Cont::Strong(end) => Eval::Hit(make(end, false), used_next),
        Cont::Weak(end) => Eval::Hit(make(end, true), used_next),
        Cont::Condition => Eval::Condition,
        Cont::Unclear => Eval::Unclear,
    }
}

fn evaluate(c: &[char], qs: &[Qty], idx: usize) -> Option<Eval> {
    let q = qs.get(idx)?;
    let next = qs.get(idx + 1);
    let k = skip_spaces(c, skip_bracket(c, skip_spaces(c, q.end)));
    if at(c, k, "부터") {
        let k2 = skip_spaces(c, k + 2);
        let q2 = next.filter(|q2| q2.start == k2)?;
        let k3 = skip_spaces(c, q2.end);
        if !at(c, k3, "까지") {
            return None;
        }
        return Some(from_cont(
            continuation(c, Word::Le, k3 + 2),
            |end, weak| between(q, q2, end, weak),
            true,
        ));
    }
    let (word, we) = range_word(c, q.end)?;
    if word == Word::Ge {
        let k2 = skip_spaces(c, we);
        if let Some(q2) = next.filter(|q2| q2.start == k2) {
            if let Some((w2, we2)) =
                range_word(c, q2.end).filter(|(w, _)| matches!(w, Word::Le | Word::Lt))
            {
                return Some(from_cont(
                    continuation(c, w2, we2),
                    |end, weak| between(q, q2, end, weak),
                    true,
                ));
            }
        }
    }
    let (op, lo, hi) = match word {
        Word::Ge => (RangeOp::Ge, q.frac(), String::new()),
        Word::Gt => (RangeOp::Gt, q.frac(), String::new()),
        Word::Lt => (RangeOp::Lt, String::new(), q.frac()),
        Word::Scope => (RangeOp::Scope, String::new(), q.frac()),
        Word::Le | Word::NotExceed | Word::UpTo | Word::Limit => {
            (RangeOp::Le, String::new(), q.frac())
        }
    };
    let unit = q.unit.clone();
    let start = q.start;
    let upto = word == Word::UpTo;
    Some(from_cont(
        continuation(c, word, we),
        move |end, weak| Hit {
            op,
            lo,
            hi,
            unit,
            start,
            end,
            weak,
            upto,
        },
        false,
    ))
}

/// 위치가 든 문장(「다.」로 끝남)의 범위.
fn sentence_bounds(c: &[char], pos: usize) -> (usize, usize) {
    let mut s = 0;
    for (k, w) in c.windows(2).enumerate() {
        if w[0] == '다' && w[1] == '.' {
            let dot = k + 1;
            if dot >= pos {
                return (s, dot + 1);
            }
            s = dot + 1;
        }
    }
    (s, c.len())
}

fn rule_word_at(c: &[char], i: usize) -> bool {
    at(c, i, "규칙")
        && !(i >= 2 && at(c, i - 2, "시행"))
        && ["으로", "로 ", "에서", "이 정", "에 따"]
            .iter()
            .any(|s| at(c, i + 2, s))
}

/// 문구가 「조례로」「규칙으로」 넘기는가.
pub fn local_kind(wording: &str) -> LocalKind {
    let c: Vec<char> = wording.chars().collect();
    local_kind_chars(&c, 0, c.len())
}

fn local_kind_chars(c: &[char], a: usize, b: usize) -> LocalKind {
    let b = b.min(c.len());
    let ord = find_from(c, a, b, "조례").is_some();
    let rule = (a..b).any(|i| rule_word_at(c, i));
    match (ord, rule) {
        (true, true) => LocalKind::Both,
        (true, false) => LocalKind::Ordinance,
        (false, true) => LocalKind::Rule,
        (false, false) => LocalKind::Unknown,
    }
}

/// 「대통령령으로 정하는 범위에서」처럼 범위를 하위 법령에 다시 넘겼는가.
fn range_in_lower_law(c: &[char]) -> bool {
    (0..c.len()).filter(|&i| at(c, i, "범위")).any(|i| {
        let w = slice(c, i.saturating_sub(16), i);
        [
            "령으로 정하는",
            "령이 정하는",
            "령에서 정하는",
            "규칙으로 정하는",
        ]
        .iter()
        .any(|p| w.contains(p))
    })
}

/// 「다음 각 호의 범위에서」처럼 숫자 테두리가 아래 호에 있는가.
fn bounds_in_items(c: &[char]) -> bool {
    (0..c.len()).filter(|&i| at(c, i, "범위")).any(|i| {
        let w = slice(c, i.saturating_sub(12), i);
        w.contains("각 호") || w.contains("각 목")
    })
}

const OTHER_STEMS: [&str; 10] = [
    "달리 정",
    "다르게 정",
    "따로 정",
    "완화",
    "강화",
    "가감",
    "가중",
    "경감",
    "감경",
    "감면",
];

/// 숫자 없이 상위 기준을 바꿀 수 있게 한 낱말(「달리 정할」「완화하여」 — 「가중될」은 아님).
fn other_keyword(c: &[char]) -> Option<&'static str> {
    for stem in OTHER_STEMS {
        let n = clen(stem);
        let hit = (0..c.len())
            .any(|i| at(c, i, stem) && matches!(c.get(i + n), Some('하' | '할' | '한')));
        if hit {
            return Some(stem);
        }
    }
    ["적용하지 아니", "적용하지 않", "적용을 배제"]
        .into_iter()
        .find(|s| contains(c, s))
}

/// 위임 문구 한 줄을 판정한다.
pub fn judge(wording: &str) -> Judgment {
    let c: Vec<char> = wording.chars().collect();
    let qs = scan(&c);
    let mut hits: Vec<Hit> = Vec::new();
    let mut unclear = 0usize;
    let mut outside = 0usize;
    let mut skip_next = false;
    for idx in 0..qs.len() {
        if skip_next {
            skip_next = false;
            continue;
        }
        match evaluate(&c, &qs, idx) {
            Some(Eval::Hit(h, used_next)) => {
                skip_next = used_next;
                let (a, b) = sentence_bounds(&c, h.start);
                if local_kind_chars(&c, a, b) == LocalKind::Unknown {
                    outside += 1;
                } else {
                    hits.push(h);
                }
            }
            Some(Eval::Unclear) => unclear += 1,
            Some(Eval::Condition) | None => {}
        }
    }
    let mut notes: Vec<String> = Vec::new();
    let mut range = None;
    let class = if let Some(first) = hits.first() {
        let mut h = first.clone();
        if matches!(h.op, RangeOp::Scope | RangeOp::Le) && !h.upto {
            let (_, b) = sentence_bounds(&c, h.start);
            let pm = ["가감", "더하거나 빼", "더하거나 뺀"]
                .iter()
                .any(|w| find_from(&c, h.end, b, w).is_some());
            if pm {
                h.op = RangeOp::Pm;
                let k = skip_spaces(&c, h.end);
                if at(&c, k, "가감") {
                    h.end = k + 2;
                }
            }
        }
        if hits.len() > 1 {
            notes.push(format!("review:multiple_bounds:{}", hits.len()));
        }
        if h.weak {
            notes.push("review:weak_bound".to_string());
        }
        if h.upto {
            notes.push("review:upto_bound".to_string());
        }
        range = Some(Range {
            op: h.op,
            lo: h.lo,
            hi: h.hi,
            unit: h.unit,
            text: slice(&c, h.start, h.end),
        });
        Class::NumericRange
    } else if bounds_in_items(&c) {
        notes.push("bounds_in_items".to_string());
        Class::NumericRange
    } else if range_in_lower_law(&c) {
        notes.push("range_in_lower_law".to_string());
        Class::Other
    } else if other_keyword(&c).is_some() {
        Class::Other
    } else {
        Class::Matter
    };
    if outside > 0 {
        notes.push("review:bound_outside_delegating_sentence".to_string());
    }
    if unclear > 0 {
        notes.push("review:range_word_unclear".to_string());
    }
    if wording.trim_end().ends_with('…') {
        notes.push("review:truncated".to_string());
    }
    Judgment {
        class,
        range,
        notes,
        local_kind: local_kind_chars(&c, 0, c.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(w: &str) -> Vec<String> {
        let c: Vec<char> = w.chars().collect();
        scan(&c)
            .iter()
            .map(|q| format!("{} {}", q.frac(), q.unit))
            .collect()
    }

    #[test]
    fn article_references_are_not_numbers() {
        assert!(q("제1항제3호에 따른 시설").is_empty());
        assert!(q("제8조의2제1항 각 호의 어느 하나").is_empty());
        assert!(q("같은 법 제51조제3항에 따른 지구단위계획구역").is_empty());
        assert!(q("별표 4에 따른 금액").is_empty());
    }

    #[test]
    fn amounts_and_fractions() {
        assert_eq!(q("1천분의 2"), vec!["2/1000 ratio"]);
        assert_eq!(q("100분의 150"), vec!["150/100 ratio"]);
        assert_eq!(q("10,000원"), vec!["10000/1 won"]);
        assert_eq!(q("3천만원"), vec!["30000000/1 won"]);
        assert_eq!(q("1억5천만원"), vec!["150000000/1 won"]);
        assert_eq!(q("5년 이내"), vec!["5/1 year"]);
        assert_eq!(q("1천분의 2.3"), vec!["23/10000 ratio"]);
        assert_eq!(q("0.5배"), vec!["5/10 ratio"]);
        assert_eq!(q("125퍼센트"), vec!["125/100 ratio"]);
        assert_eq!(q("2천 제곱미터"), vec!["2000/1 m2"]);
    }

    #[test]
    fn dates_are_skipped() {
        assert!(q("매년 7월 16일부터 7월 31일까지").is_empty());
        assert!(q("2028년 12월 31일까지 경감하며").is_empty());
    }

    #[test]
    fn synthetic_edge_cases() {
        let j = judge("1천분의 2를 초과하지 아니하는 범위에서 조례로 정한다.");
        assert_eq!(j.class, Class::NumericRange);
        let r = j
            .range
            .as_ref()
            .map(|r| (r.op, r.hi.as_str(), r.unit.as_str()));
        assert_eq!(r, Some((RangeOp::Le, "2/1000", "ratio")));
        let j = judge("과태료는 10,000원 이하의 범위에서 조례로 정한다.");
        assert_eq!(j.range.as_ref().map(|r| r.hi.as_str()), Some("10000/1"));
        let j = judge("유효기간은 5년 이내에서 조례로 정한다.");
        assert_eq!(
            j.range.as_ref().map(|r| (r.op, r.unit.as_str())),
            Some((RangeOp::Le, "year"))
        );
        let j = judge("10퍼센트 이상 30퍼센트 이하의 범위에서 조례로 정하는 비율");
        let r = j
            .range
            .as_ref()
            .map(|r| (r.op, r.lo.as_str(), r.hi.as_str()));
        assert_eq!(r, Some((RangeOp::Between, "10/100", "30/100")));
        let j = judge("제1항제3호에 따른 사항은 조례로 정한다.");
        assert_eq!(j.class, Class::Matter);
        assert!(j.range.is_none());
        let j = judge("① 시설의 기준은 해당 지방자치단체의 규칙으로 정한다.");
        assert_eq!(j.local_kind, LocalKind::Rule);
        let j = judge("교통 혼잡이 가중될 우려가 있는 지역은 조례로 정한다.");
        assert_eq!(j.class, Class::Matter);
    }
}
