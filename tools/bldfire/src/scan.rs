//! Numbers, thresholds (`ths`) and in-annex references (`refs`).
//!
//! Both scanners run on the whitespace-stripped body of each item (marker
//! removed), so wrapped words such as `300제곱미` / `터 미만` still match.

use crate::items::{ancestor_at, children, join_path, label, Item, Ordinal, Section};
use crate::json::obj;
use crate::text::{at, Stripped};

// ---------------------------------------------------------------- numbers

fn digit(c: Option<&char>) -> Option<u128> {
    c.filter(|c| c.is_ascii_digit())
        .and_then(|c| c.to_digit(10))
        .map(u128::from)
}

/// Digits; comma groups only as `\d{1,3}(,\d{3})+`.
fn read_int(cs: &[char], i: usize) -> Option<(u128, usize)> {
    let mut j = i;
    let mut v: u128 = 0;
    while let Some(d) = digit(cs.get(j)) {
        v = v.checked_mul(10)?.checked_add(d)?;
        j += 1;
        if j - i > 20 {
            return None;
        }
    }
    if j == i {
        return None;
    }
    if j - i <= 3 {
        loop {
            let group = cs.get(j) == Some(&',')
                && (1..=3).all(|k| digit(cs.get(j + k)).is_some())
                && digit(cs.get(j + 4)).is_none();
            if !group {
                break;
            }
            for k in 1..=3 {
                let d = digit(cs.get(j + k))?;
                v = v.checked_mul(10)?.checked_add(d)?;
            }
            j += 4;
        }
    }
    Some((v, j))
}

fn small_mult(c: char) -> Option<u128> {
    match c {
        '십' => Some(10),
        '백' => Some(100),
        '천' => Some(1000),
        _ => None,
    }
}

fn big_mult(c: char) -> Option<u128> {
    match c {
        '만' => Some(10_000),
        '억' => Some(100_000_000),
        _ => None,
    }
}

/// A parsed number: end offset and normalized value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumTok {
    pub end: usize,
    pub value: String,
}

/// Number starting at `start` (ASCII, comma groups, decimals, Korean composites
/// such as `1천5백`). The char before must not be a digit, `.` or `,`.
pub fn parse_number(cs: &[char], start: usize) -> Option<NumTok> {
    digit(cs.get(start))?;
    if start > 0 {
        let p = *cs.get(start - 1)?;
        if p.is_ascii_digit() || p == '.' || p == ',' {
            return None;
        }
    }
    let (first, mut j) = read_int(cs, start)?;
    if cs.get(j) == Some(&'.') && digit(cs.get(j + 1)).is_some() {
        let mut k = j + 1;
        while digit(cs.get(k)).is_some() {
            k += 1;
        }
        let frac: String = cs.get(j + 1..k)?.iter().collect();
        return Some(NumTok {
            end: k,
            value: format!("{first}.{frac}"),
        });
    }
    let mut total: u128 = 0;
    let mut small: u128 = 0;
    let mut cur: Option<u128> = Some(first);
    while let Some(&c) = cs.get(j) {
        if c.is_ascii_digit() && cur.is_none() {
            let (v, k) = read_int(cs, j)?;
            cur = Some(v);
            j = k;
        } else if let Some(m) = small_mult(c) {
            small = small.checked_add(cur.unwrap_or(1).checked_mul(m)?)?;
            cur = None;
            j += 1;
        } else if let Some(m) = big_mult(c) {
            let part = small.checked_add(cur.unwrap_or(0))?;
            let part = if part == 0 { 1 } else { part };
            total = total.checked_add(part.checked_mul(m)?)?;
            small = 0;
            cur = None;
            j += 1;
        } else {
            break;
        }
    }
    let v = total.checked_add(small)?.checked_add(cur.unwrap_or(0))?;
    Some(NumTok {
        end: j,
        value: v.to_string(),
    })
}

/// Whole-string numeral parse (for tests and callers): None unless fully consumed.
pub fn parse_numeral(s: &str) -> Option<String> {
    let cs: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    let tok = parse_number(&cs, 0)?;
    (tok.end == cs.len()).then_some(tok.value)
}

// ---------------------------------------------------------------- thresholds

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmp {
    Ge,
    Gt,
    Le,
    Lt,
}

impl Cmp {
    pub fn code(self) -> &'static str {
        match self {
            Cmp::Ge => "ge",
            Cmp::Gt => "gt",
            Cmp::Le => "le",
            Cmp::Lt => "lt",
        }
    }
}

/// Longest first. (pattern on stripped text, normalized unit)
const UNITS: [(&str, &str); 18] = [
    ("킬로와트시", "킬로와트시"),
    ("제곱미터", "㎡"),
    ("암페어", "암페어"),
    ("퍼센트", "퍼센트"),
    ("개층", "층"),
    ("세대", "세대"),
    ("미터", "m"),
    ("kWh", "kWh"),
    ("볼트", "볼트"),
    ("㎡", "㎡"),
    ("㎜", "㎜"),
    ("명", "명"),
    ("층", "층"),
    ("배", "배"),
    ("톤", "톤"),
    ("대", "대"),
    ("실", "실"),
    ("m", "m"),
];

const CMPS: [(&str, Cmp); 4] = [
    ("이상", Cmp::Ge),
    ("초과", Cmp::Gt),
    ("이하", Cmp::Le),
    ("미만", Cmp::Lt),
];

const PARTICLES: [char; 5] = ['을', '를', '이', '가', '의'];

fn match_unit(cs: &[char], j: usize) -> Option<(&'static str, usize)> {
    for (pat, norm) in UNITS {
        if at(cs, j, pat) {
            let n = pat.chars().count();
            if pat == "m" && cs.get(j + n).is_some_and(|c| c.is_ascii_alphabetic()) {
                continue;
            }
            return Some((norm, n));
        }
    }
    None
}

/// Comparator within 4 chars after the unit; only particles may sit between.
/// Comparators are tested before particles at each position (`이상` starts with `이`).
fn match_cmp(cs: &[char], j: usize) -> (Option<Cmp>, usize) {
    for k in 0..=4 {
        let p = j + k;
        for (pat, c) in CMPS {
            if at(cs, p, pat) {
                return (Some(c), p + 2);
            }
        }
        if !cs.get(p).is_some_and(|c| PARTICLES.contains(c)) {
            break;
        }
    }
    (None, j)
}

#[derive(Debug, Clone)]
pub struct Threshold {
    pub item: usize,
    pub line: usize,
    pub value: String,
    pub unit: &'static str,
    pub cmp: Option<Cmp>,
    pub raw: String,
}

/// Every number followed by a known unit, per item body.
pub fn scan_ths(lines: &[String], items: &[Item]) -> Vec<Threshold> {
    let mut out = Vec::new();
    for (idx, it) in items.iter().enumerate() {
        if it.is_empty() {
            continue;
        }
        let s = it.body(lines);
        let cs = &s.chars;
        let mut i = 0;
        while i < cs.len() {
            let Some(tok) = parse_number(cs, i) else {
                i += 1;
                continue;
            };
            let Some((unit, ulen)) = match_unit(cs, tok.end) else {
                i = tok.end.max(i + 1);
                continue;
            };
            let (cmp, end) = match_cmp(cs, tok.end + ulen);
            let lo = i.saturating_sub(8);
            out.push(Threshold {
                item: idx,
                line: s.line(i),
                value: tok.value,
                unit,
                cmp,
                raw: s.slice(lo, lo + 30),
            });
            i = end.max(i + 1);
        }
    }
    out
}

/// JSONL for `bfscan ths`.
pub fn render_ths(items: &[Item], ths: &[Threshold]) -> String {
    let mut out = String::new();
    for t in ths {
        let Some(it) = items.get(t.item) else {
            continue;
        };
        out.push_str(
            &obj()
                .s("path", &it.path)
                .os("cell", it.cell.as_deref())
                .n("line", t.line)
                .s("value", &t.value)
                .s("unit", t.unit)
                .os("cmp", t.cmp.map(Cmp::code))
                .s("raw", &t.raw)
                .end(),
        );
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------- references

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefKind {
    Internal,
    Range,
    External,
}

impl RefKind {
    pub fn code(self) -> &'static str {
        match self {
            RefKind::Internal => "internal",
            RefKind::Range => "range",
            RefKind::External => "external",
        }
    }
}

/// What a reference names, relative to the referencing item.
#[derive(Debug, Clone)]
enum Spec {
    External,
    /// Start at the self-or-ancestor at `anchor` level (0 = section root), then descend.
    Point {
        anchor: u8,
        notes: bool,
        segs: Vec<(u8, Ordinal)>,
    },
    /// Siblings at `level` under the anchor, `from` to `to`.
    Range {
        anchor: u8,
        notes: bool,
        level: u8,
        from: Ordinal,
        to: Ordinal,
    },
}

#[derive(Debug, Clone)]
struct Hit {
    start: usize,
    end: usize,
    kind: RefKind,
    spec: Spec,
}

#[derive(Debug, Clone)]
pub struct RefOut {
    pub item: usize,
    pub line: usize,
    pub raw: String,
    pub kind: RefKind,
    pub target: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub resolved: bool,
    pub members: Vec<String>,
    pub skipped: Vec<String>,
    pub flag: Option<&'static str>,
}

const NOT_SUFFIX: [&str; 2] = ["에해당하지않는", "에해당하지아니하는"];

fn is_syllable(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c)
}

/// 1 to 3 digits not followed by another digit.
fn num_at(cs: &[char], i: usize) -> Option<(u32, usize)> {
    let mut j = i;
    let mut v: u32 = 0;
    while let Some(d) = cs
        .get(j)
        .filter(|c| c.is_ascii_digit())
        .and_then(|c| c.to_digit(10))
    {
        v = v * 10 + d;
        j += 1;
        if j - i > 3 {
            return None;
        }
    }
    (j > i && v > 0).then_some((v, j))
}

/// `N` or `N의M` (used after 별표).
fn branch_num_at(cs: &[char], i: usize) -> Option<(Ordinal, usize)> {
    let (n, j) = num_at(cs, i)?;
    if cs.get(j) == Some(&'의') {
        if let Some((m, k)) = num_at(cs, j + 1) {
            return Some((Ordinal::Num { main: n, branch: m }, k));
        }
    }
    Some((Ordinal::num(n), j))
}

/// `N호` or `N호의M` (after 제).
fn ho_at(cs: &[char], i: usize) -> Option<(Ordinal, usize)> {
    let (n, j) = num_at(cs, i)?;
    if cs.get(j) != Some(&'호') {
        return None;
    }
    if cs.get(j + 1) == Some(&'의') {
        if let Some((m, k)) = num_at(cs, j + 2) {
            return Some((Ordinal::Num { main: n, branch: m }, k));
        }
    }
    Some((Ordinal::num(n), j + 1))
}

fn letter_at(cs: &[char], i: usize) -> Option<u8> {
    crate::items::letter_index(*cs.get(i)?)
}

/// `N)`
fn paren_num_at(cs: &[char], i: usize) -> Option<(Ordinal, usize)> {
    let (n, j) = num_at(cs, i)?;
    (cs.get(j) == Some(&')')).then_some((Ordinal::num(n), j + 1))
}

/// `X)`
fn paren_letter_at(cs: &[char], i: usize) -> Option<(Ordinal, usize)> {
    let k = letter_at(cs, i)?;
    (cs.get(i + 1) == Some(&')')).then_some((Ordinal::Letter(k), i + 2))
}

/// `X목`
fn mok_at(cs: &[char], i: usize) -> Option<(Ordinal, usize)> {
    let k = letter_at(cs, i)?;
    (cs.get(i + 1) == Some(&'목')).then_some((Ordinal::Letter(k), i + 2))
}

/// Optional `X목`, `N)`, `X)` after a 호 (used to skip external and article refs).
fn tail_end(cs: &[char], k: usize) -> usize {
    let mut end = k;
    if let Some((_, k2)) = mok_at(cs, end) {
        end = k2;
        if let Some((_, k3)) = paren_num_at(cs, end) {
            end = k3;
            if let Some((_, k4)) = paren_letter_at(cs, end) {
                end = k4;
            }
        }
    }
    end
}

/// After `별표N`: optional `제N호…` or `제N호부터 제M호까지`.
fn ext_chain(cs: &[char], j: usize) -> usize {
    if cs.get(j) != Some(&'제') {
        return j;
    }
    let Some((_, k)) = ho_at(cs, j + 1) else {
        return j;
    };
    if at(cs, k, "부터제") {
        if let Some((_, k2)) = ho_at(cs, k + 3) {
            if at(cs, k2, "까지") {
                return k2 + 2;
            }
        }
    }
    tail_end(cs, k)
}

type TokFn = fn(&[char], usize) -> Option<(Ordinal, usize)>;

/// `A)`, `A) 및 B)`, `A), B) 또는 C)` ending in 에 해당하지 않는 / 아니하는.
fn not_list(cs: &[char], i: usize, tok: TokFn) -> Option<(Vec<(usize, Ordinal)>, usize)> {
    let mut members = Vec::new();
    let mut k = i;
    loop {
        let (o, j) = tok(cs, k)?;
        members.push((k, o));
        k = j;
        let sep = if at(cs, k, "또는") {
            2
        } else if at(cs, k, "및") || at(cs, k, ",") {
            1
        } else {
            0
        };
        if sep == 0 || tok(cs, k + sep).is_none() {
            break;
        }
        k += sep;
    }
    let end = NOT_SUFFIX
        .iter()
        .find(|p| at(cs, k, p))
        .map(|p| k + p.chars().count())?;
    Some((members, end))
}

fn scan_body(s: &Stripped) -> Vec<Hit> {
    let cs = &s.chars;
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let prev = i.checked_sub(1).and_then(|p| cs.get(p).copied());

        // External annex: 별표N … (the title `[별표 N]` is not a reference).
        if at(cs, i, "별표") && prev != Some('[') {
            if let Some((_, j)) = branch_num_at(cs, i + 2) {
                let end = ext_chain(cs, j);
                out.push(Hit {
                    start: i,
                    end,
                    kind: RefKind::External,
                    spec: Spec::External,
                });
                i = end;
                continue;
            }
        }

        // 제N호 family, optionally prefixed by 비고.
        let (notes, k) = if at(cs, i, "비고제") {
            (true, i + 2)
        } else {
            (false, i)
        };
        if cs.get(k) == Some(&'제') {
            if let Some((o1, j)) = ho_at(cs, k + 1) {
                let pk = k.checked_sub(1).and_then(|p| cs.get(p).copied());
                let article = pk.is_some_and(|c| c == '조' || c == '항' || c.is_ascii_digit());
                if !notes && article {
                    // 제2조제12호 and the like: an article, not an item of this annex.
                    i = tail_end(cs, j);
                    continue;
                }
                if at(cs, j, "부터제") {
                    if let Some((o2, j2)) = ho_at(cs, j + 3) {
                        if at(cs, j2, "까지") {
                            out.push(Hit {
                                start: i,
                                end: j2 + 2,
                                kind: RefKind::Range,
                                spec: Spec::Range {
                                    anchor: 0,
                                    notes,
                                    level: 1,
                                    from: o1,
                                    to: o2,
                                },
                            });
                            i = j2 + 2;
                            continue;
                        }
                    }
                }
                let mut segs = vec![(1u8, o1)];
                let mut end = j;
                if let Some((x, j3)) = mok_at(cs, end) {
                    segs.push((2, x));
                    end = j3;
                    if let Some((n, j4)) = paren_num_at(cs, end) {
                        segs.push((3, n));
                        end = j4;
                        if let Some((y, j5)) = paren_letter_at(cs, end) {
                            segs.push((4, y));
                            end = j5;
                        }
                    }
                }
                out.push(Hit {
                    start: i,
                    end,
                    kind: RefKind::Internal,
                    spec: Spec::Point {
                        anchor: 0,
                        notes,
                        segs,
                    },
                });
                i = end;
                continue;
            }
        }

        // X목N) and X목부터 Y목까지 (anchor: same level-1 item).
        if let Some((x, j)) = mok_at(cs, i) {
            let tight = !s.ws_at(i + 1);
            let word_start = s.ws_at(i) || prev.is_some_and(|c| !is_syllable(c));
            if tight && word_start {
                if let Some((n, j2)) = paren_num_at(cs, j) {
                    let mut segs = vec![(2u8, x), (3, n)];
                    let mut end = j2;
                    if let Some((y, j3)) = paren_letter_at(cs, end) {
                        segs.push((4, y));
                        end = j3;
                    }
                    out.push(Hit {
                        start: i,
                        end,
                        kind: RefKind::Internal,
                        spec: Spec::Point {
                            anchor: 1,
                            notes: false,
                            segs,
                        },
                    });
                    i = end;
                    continue;
                }
                if at(cs, j, "부터") {
                    if let Some((y, j2)) = mok_at(cs, j + 2) {
                        if at(cs, j2, "까지") {
                            out.push(Hit {
                                start: i,
                                end: j2 + 2,
                                kind: RefKind::Range,
                                spec: Spec::Range {
                                    anchor: 1,
                                    notes: false,
                                    level: 2,
                                    from: x,
                                    to: y,
                                },
                            });
                            i = j2 + 2;
                            continue;
                        }
                    }
                }
            }
        }

        // N) family (anchor: same level-2 item).
        let digit_ok = digit_boundary(prev);
        if digit_ok {
            if let Some((n, j)) = paren_num_at(cs, i) {
                if at(cs, j, "부터") {
                    if let Some((m, j2)) = paren_num_at(cs, j + 2) {
                        if at(cs, j2, "까지") {
                            out.push(Hit {
                                start: i,
                                end: j2 + 2,
                                kind: RefKind::Range,
                                spec: Spec::Range {
                                    anchor: 2,
                                    notes: false,
                                    level: 3,
                                    from: n,
                                    to: m,
                                },
                            });
                            i = j2 + 2;
                            continue;
                        }
                    }
                }
                if let Some((y, j2)) = paren_letter_at(cs, j) {
                    out.push(Hit {
                        start: i,
                        end: j2,
                        kind: RefKind::Internal,
                        spec: Spec::Point {
                            anchor: 2,
                            notes: false,
                            segs: vec![(3, n), (4, y)],
                        },
                    });
                    i = j2;
                    continue;
                }
                if let Some((members, end)) = not_list(cs, i, paren_num_at) {
                    for (st, o) in members {
                        out.push(Hit {
                            start: st,
                            end,
                            kind: RefKind::Internal,
                            spec: Spec::Point {
                                anchor: 2,
                                notes: false,
                                segs: vec![(3, o)],
                            },
                        });
                    }
                    i = end;
                    continue;
                }
            }
        }

        // X) family (anchor: same level-3 item); the letter must start a word.
        let letter_ok = prev != Some('(') && (s.ws_at(i) || prev.is_some_and(|c| !is_syllable(c)));
        if letter_ok {
            if let Some((x, j)) = paren_letter_at(cs, i) {
                if at(cs, j, "부터") {
                    if let Some((y, j2)) = paren_letter_at(cs, j + 2) {
                        if at(cs, j2, "까지") {
                            out.push(Hit {
                                start: i,
                                end: j2 + 2,
                                kind: RefKind::Range,
                                spec: Spec::Range {
                                    anchor: 3,
                                    notes: false,
                                    level: 4,
                                    from: x,
                                    to: y,
                                },
                            });
                            i = j2 + 2;
                            continue;
                        }
                    }
                }
                if let Some((members, end)) = not_list(cs, i, paren_letter_at) {
                    for (st, o) in members {
                        out.push(Hit {
                            start: st,
                            end,
                            kind: RefKind::Internal,
                            spec: Spec::Point {
                                anchor: 3,
                                notes: false,
                                segs: vec![(4, o)],
                            },
                        });
                    }
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// A `N)` reference may not continue a number, `(N)` or a decimal.
fn digit_boundary(prev: Option<char>) -> bool {
    match prev {
        None => true,
        Some(c) => !c.is_ascii_digit() && c != '(' && c != '.',
    }
}

/// Where to start descending: (parent for child lookup, base path, base level).
fn anchor_of(
    items: &[Item],
    idx: usize,
    anchor: u8,
    section: Section,
) -> Option<(Option<usize>, String, u8)> {
    if anchor == 0 {
        let base = if section == Section::Notes {
            "비고"
        } else {
            ""
        };
        return Some((None, base.to_string(), 0));
    }
    let a = ancestor_at(items, idx, anchor)?;
    let it = items.get(a)?;
    Some((Some(a), it.path.clone(), it.level))
}

struct PointRes {
    path: String,
    found: bool,
}

fn descend(
    items: &[Item],
    idx: usize,
    anchor: u8,
    section: Section,
    segs: &[(u8, Ordinal)],
) -> PointRes {
    let (mut cur, mut path, mut lvl, mut found) = match anchor_of(items, idx, anchor, section) {
        Some((p, base, l)) => (p, base, l, true),
        None => (None, String::new(), 0, false),
    };
    for &(l, o) in segs {
        path = join_path(&path, lvl, &label(l, o));
        lvl = l;
        if found {
            let hit = children(items, cur, l, section)
                .into_iter()
                .find(|&c| items.get(c).is_some_and(|it| it.ord == Some(o)));
            match hit {
                Some(c) => cur = Some(c),
                None => found = false,
            }
        }
    }
    PointRes { path, found }
}

struct RangeRes {
    from: String,
    to: String,
    found: bool,
    members: Vec<String>,
    skipped: Vec<String>,
}

fn range_in(
    items: &[Item],
    idx: usize,
    anchor: u8,
    section: Section,
    level: u8,
    from: Ordinal,
    to: Ordinal,
) -> RangeRes {
    let (parent, base, base_level, anchored) = match anchor_of(items, idx, anchor, section) {
        Some((p, b, l)) => (p, b, l, true),
        None => (None, String::new(), 0, false),
    };
    let from_path = join_path(&base, base_level, &label(level, from));
    let to_path = join_path(&base, base_level, &label(level, to));
    let kids: Vec<(Ordinal, String)> = if anchored {
        children(items, parent, level, section)
            .into_iter()
            .filter_map(|c| items.get(c))
            .filter_map(|it| it.ord.map(|o| (o, it.path.clone())))
            .collect()
    } else {
        Vec::new()
    };
    let has = |o: Ordinal| kids.iter().any(|(k, _)| *k == o);
    let found = anchored && has(from) && has(to);
    let (lo, hi) = (from.key(), to.key());
    let members = kids
        .iter()
        .filter(|(o, _)| (lo..=hi).contains(&o.key()))
        .map(|(_, p)| p.clone())
        .collect();
    // Under Korean legislative drafting rules, `제1호부터 제30호까지` includes
    // interior branch items (`27의2` lies strictly between `1` and `30`). Only
    // trailing branch items directly following a non-branch upper bound `to`
    // (e.g. `27의2` after `제27호까지`) are ambiguous/skipped.
    let skipped = kids
        .iter()
        .filter(|(o, _)| !to.is_branch() && o.is_branch() && o.key().0 == to.key().0)
        .map(|(_, p)| p.clone())
        .collect();
    RangeRes {
        from: from_path,
        to: to_path,
        found,
        members,
        skipped,
    }
}

/// Section to search for an anchor-0 (제N호) reference. A bare 제N호 written in
/// 비고 is ambiguous when both the body and 비고 have that number.
enum Pick<T> {
    One(T),
    Ambiguous(T),
}

fn pick_section<T, F: Fn(Section) -> (T, bool)>(
    item_section: Section,
    notes: bool,
    f: F,
) -> Pick<T> {
    if notes {
        return Pick::One(f(Section::Notes).0);
    }
    if item_section != Section::Notes {
        return Pick::One(f(Section::Main).0);
    }
    let (m, mf) = f(Section::Main);
    let (n, nf) = f(Section::Notes);
    match (mf, nf) {
        (true, true) => Pick::Ambiguous(m),
        (false, true) => Pick::One(n),
        _ => Pick::One(m),
    }
}

/// Extract defined term from `"term"이란` / `“term”이란` / `"term"란` in a note body.
fn defined_term(cs: &[char]) -> Option<String> {
    let mut i = 0;
    while i < cs.len() {
        let close = match cs[i] {
            '"' => '"',
            '“' => '”',
            _ => {
                i += 1;
                continue;
            }
        };
        if let Some(rel) = cs[i + 1..].iter().position(|&c| c == close) {
            let end = i + 1 + rel;
            if at(cs, end + 1, "이란") || at(cs, end + 1, "란") {
                let term: String = cs[i + 1..end].iter().collect();
                if term.chars().count() >= 3 {
                    return Some(term);
                }
            }
            i = end + 1;
            continue;
        }
        i += 1;
    }
    None
}

/// True when `term` (whitespace-stripped) appears in item `target_path` or its descendants.
fn subtree_contains(lines: &[String], items: &[Item], target_path: &str, term: &str) -> bool {
    let prefix = format!("{target_path}.");
    items.iter().any(|it| {
        !it.is_empty()
            && (it.path == target_path || it.path.starts_with(&prefix))
            && it.own(lines).text().contains(term)
    })
}

/// Contextual disambiguation for a bare `제N호` reference written inside `비고`:
/// 1. Preceded by `위` (`위 제1호...`) -> `Section::Main`.
/// 2. Immediately followed by `에도불구하고` and referring to an earlier note (`N < current`) -> `Section::Notes`.
/// 3. Defining a quoted term `"X"이란` that occurs in Main target subtree and not Notes target subtree -> `Section::Main`.
fn disambiguate_note_section(
    lines: &[String],
    items: &[Item],
    idx: usize,
    hit: &Hit,
    s: &Stripped,
    main_path: &str,
    notes_path: &str,
) -> Option<Section> {
    let cs = &s.chars;
    if hit.start > 0 && cs.get(hit.start - 1) == Some(&'위') {
        return Some(Section::Main);
    }
    if at(cs, hit.end, "에도불구하고") {
        if let (Some(cur_ord), Spec::Point { segs, .. }) =
            (items.get(idx).and_then(|it| it.ord), &hit.spec)
        {
            if let Some(&(1, target_ord)) = segs.first() {
                if target_ord.key() < cur_ord.key() {
                    return Some(Section::Notes);
                }
            }
        }
    }
    if let Some(term) = defined_term(cs) {
        let in_main = subtree_contains(lines, items, main_path, &term);
        let in_notes = subtree_contains(lines, items, notes_path, &term);
        if in_main && !in_notes {
            return Some(Section::Main);
        }
        if in_notes && !in_main {
            return Some(Section::Notes);
        }
    }
    None
}

fn resolve(lines: &[String], items: &[Item], idx: usize, hit: &Hit, s: &Stripped) -> RefOut {
    let section = items.get(idx).map_or(Section::Main, |it| it.section);
    let base_section = if section == Section::Header {
        Section::Main
    } else {
        section
    };
    let raw = s.slice(hit.start, hit.end);
    let mut out = RefOut {
        item: idx,
        line: s.line(hit.start),
        raw: raw.clone(),
        kind: hit.kind,
        target: None,
        from: None,
        to: None,
        resolved: false,
        members: Vec::new(),
        skipped: Vec::new(),
        flag: None,
    };
    match &hit.spec {
        Spec::External => out.target = Some(raw),
        Spec::Point {
            anchor,
            notes,
            segs,
        } => {
            let pick = if *anchor == 0 {
                let raw_pick = pick_section(base_section, *notes, |sec| {
                    let r = descend(items, idx, 0, sec, segs);
                    let f = r.found;
                    (r, f)
                });
                match raw_pick {
                    Pick::Ambiguous(main_r) => {
                        let notes_r = descend(items, idx, 0, Section::Notes, segs);
                        match disambiguate_note_section(
                            lines,
                            items,
                            idx,
                            hit,
                            s,
                            &main_r.path,
                            &notes_r.path,
                        ) {
                            Some(Section::Main) => Pick::One(main_r),
                            Some(Section::Notes) => Pick::One(notes_r),
                            _ => Pick::Ambiguous(main_r),
                        }
                    }
                    other => other,
                }
            } else {
                Pick::One(descend(items, idx, *anchor, base_section, segs))
            };
            match pick {
                Pick::One(r) => {
                    out.resolved = r.found;
                    out.flag = (!r.found).then_some("dangling");
                    out.target = Some(r.path);
                }
                Pick::Ambiguous(r) => {
                    out.flag = Some("ambiguous_section");
                    out.target = Some(r.path);
                }
            }
        }
        Spec::Range {
            anchor,
            notes,
            level,
            from,
            to,
        } => {
            let run = |sec: Section| range_in(items, idx, *anchor, sec, *level, *from, *to);
            let pick = if *anchor == 0 {
                let raw_pick = pick_section(base_section, *notes, |sec| {
                    let r = run(sec);
                    let f = r.found;
                    (r, f)
                });
                match raw_pick {
                    Pick::Ambiguous(main_r) => {
                        let notes_r = run(Section::Notes);
                        match disambiguate_note_section(
                            lines,
                            items,
                            idx,
                            hit,
                            s,
                            &main_r.from,
                            &notes_r.from,
                        ) {
                            Some(Section::Main) => Pick::One(main_r),
                            Some(Section::Notes) => Pick::One(notes_r),
                            _ => Pick::Ambiguous(main_r),
                        }
                    }
                    other => other,
                }
            } else {
                Pick::One(run(base_section))
            };
            let (r, ambiguous) = match pick {
                Pick::One(r) => (r, false),
                Pick::Ambiguous(r) => (r, true),
            };
            out.resolved = r.found && !ambiguous;
            out.flag = if ambiguous {
                Some("ambiguous_section")
            } else if !r.found {
                Some("dangling")
            } else if !r.skipped.is_empty() {
                Some("range_skips_branch")
            } else {
                None
            };
            out.from = Some(r.from);
            out.to = Some(r.to);
            out.members = r.members;
            out.skipped = r.skipped;
        }
    }
    out
}

/// All references in all item bodies.
pub fn scan_refs(lines: &[String], items: &[Item]) -> Vec<RefOut> {
    let mut out = Vec::new();
    for (idx, it) in items.iter().enumerate() {
        if it.is_empty() {
            continue;
        }
        let s = it.body(lines);
        for hit in scan_body(&s) {
            out.push(resolve(lines, items, idx, &hit, &s));
        }
    }
    out
}

/// JSONL for `bfscan refs`.
pub fn render_refs(items: &[Item], refs: &[RefOut]) -> String {
    let mut out = String::new();
    for r in refs {
        let path = items.get(r.item).map_or("", |it| it.path.as_str());
        out.push_str(
            &obj()
                .s("path", path)
                .n("line", r.line)
                .s("raw", &r.raw)
                .s("kind", r.kind.code())
                .os("target", r.target.as_deref())
                .os("from", r.from.as_deref())
                .os("to", r.to.as_deref())
                .b("resolved", r.resolved)
                .arr("members", &r.members)
                .arr("skipped_branches", &r.skipped)
                .os("flag", r.flag)
                .end(),
        );
        out.push('\n');
    }
    out
}
