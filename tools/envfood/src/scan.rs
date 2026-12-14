use std::collections::BTreeMap;

use crate::html::{norm, ArtNo, ItemNo};
use crate::id::MOK_CHARS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Jo,
    Hang,
    Ho,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frag {
    pub first: Unit,
    pub art: Option<ArtNo>,
    pub para: Option<u32>,
    pub item: Option<ItemNo>,
    pub subitem: Option<char>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ctx {
    SelfDoc,
    Abbrev(String),
    Quoted(Option<String>),
    OtherLaw,
    GateunSkip,
    Unresolved,
    Buchik,
    InQuote,
    OldLaw,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefLoc {
    pub ctx: Ctx,
    pub art: ArtNo,
    pub para: Option<u32>,
    pub item: Option<ItemNo>,
    pub subitem: Option<char>,
    pub intermediate: bool,
    pub col: usize,
}

pub struct LineCtx<'a> {
    pub defs: &'a BTreeMap<String, Option<String>>,
    pub titles: &'a BTreeMap<String, String>,
    pub family_act: Option<&'a str>,
}

pub fn is_hangul(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c)
}

pub fn starts_with(c: &[char], s: &str) -> bool {
    for (i, ch) in s.chars().enumerate() {
        if c.get(i) != Some(&ch) {
            return false;
        }
    }
    true
}

pub fn ends_with(c: &[char], s: &str) -> bool {
    let p: Vec<char> = s.chars().collect();
    c.len() >= p.len() && c[c.len() - p.len()..] == p[..]
}

fn num(c: &[char], i: usize) -> Option<(u32, usize)> {
    let mut j = i;
    let mut v: u32 = 0;
    while let Some(d) = c.get(j).and_then(|ch| ch.to_digit(10)) {
        v = v.checked_mul(10)?.checked_add(d)?;
        j += 1;
    }
    if j == i {
        None
    } else {
        Some((v, j))
    }
}

fn branch(c: &[char], j: usize) -> (u32, usize) {
    if c.get(j) == Some(&'의') {
        if let Some((m, k)) = num(c, j + 1) {
            return (m, k);
        }
    }
    (0, j)
}

fn unit(c: &[char], e: usize, u: char) -> Option<(u32, usize)> {
    if c.get(e) != Some(&'제') {
        return None;
    }
    let (n, j) = num(c, e + 1)?;
    if c.get(j) == Some(&u) {
        Some((n, j + 1))
    } else {
        None
    }
}

fn item_unit(c: &[char], e: usize) -> Option<(ItemNo, usize)> {
    let (n, j) = unit(c, e, '호')?;
    let (m, k) = branch(c, j);
    Some(((n, m), k))
}

fn subitem_unit(c: &[char], e: usize) -> Option<(char, usize)> {
    let &ch = c.get(e)?;
    if MOK_CHARS.contains(&ch) && c.get(e + 1) == Some(&'목') {
        Some((ch, e + 2))
    } else {
        None
    }
}

pub fn parse_frag(c: &[char], i: usize) -> Option<(Frag, usize)> {
    if c.get(i) != Some(&'제') {
        return None;
    }
    let (n, j) = num(c, i + 1)?;
    match *c.get(j)? {
        '조' => {
            let (m, mut e) = branch(c, j + 1);
            let mut f = Frag {
                first: Unit::Jo,
                art: Some((n, m)),
                para: None,
                item: None,
                subitem: None,
            };
            if let Some((p, e2)) = unit(c, e, '항') {
                f.para = Some(p);
                e = e2;
            }
            if let Some((it, e3)) = item_unit(c, e) {
                f.item = Some(it);
                e = e3;
                if let Some((mk, e4)) = subitem_unit(c, e) {
                    f.subitem = Some(mk);
                    e = e4;
                }
            }
            Some((f, e))
        }
        '항' => {
            let mut f = Frag {
                first: Unit::Hang,
                art: None,
                para: Some(n),
                item: None,
                subitem: None,
            };
            let mut e = j + 1;
            if let Some((it, e3)) = item_unit(c, e) {
                f.item = Some(it);
                e = e3;
                if let Some((mk, e4)) = subitem_unit(c, e) {
                    f.subitem = Some(mk);
                    e = e4;
                }
            }
            Some((f, e))
        }
        '호' => {
            let (m, mut e) = branch(c, j + 1);
            let mut subitem = None;
            if let Some((mk, e4)) = subitem_unit(c, e) {
                subitem = Some(mk);
                e = e4;
            }
            Some((
                Frag {
                    first: Unit::Ho,
                    art: None,
                    para: None,
                    item: Some((n, m)),
                    subitem,
                },
                e,
            ))
        }
        _ => None,
    }
}

struct Quote {
    open: usize,
    close: usize,
    name: String,
}

fn quotes(c: &[char]) -> Vec<Quote> {
    let mut stack = Vec::new();
    let mut out = Vec::new();
    for (i, &ch) in c.iter().enumerate() {
        if ch == '「' {
            stack.push(i);
        } else if ch == '」' {
            if let Some(o) = stack.pop() {
                out.push(Quote {
                    open: o,
                    close: i,
                    name: c[o + 1..i].iter().collect(),
                });
            }
        }
    }
    out
}

fn in_double_quotes(c: &[char], pos: usize) -> bool {
    let mut straight = false;
    let mut curly = 0u32;
    for &ch in c.iter().take(pos) {
        match ch {
            '"' => straight = !straight,
            '“' => curly += 1,
            '”' => curly = curly.saturating_sub(1),
            _ => {}
        }
    }
    straight || curly > 0
}

fn match_open(c: &[char], close: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut k = close + 1;
    while k > 0 {
        k -= 1;
        match c[k] {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
    }
    None
}

fn match_close(c: &[char], open: usize) -> usize {
    let mut depth = 0u32;
    for (k, &ch) in c.iter().enumerate().skip(open) {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return k;
                }
            }
            _ => {}
        }
    }
    c.len()
}

fn unclosed_open(gap: &[char]) -> Option<usize> {
    let mut stack: Vec<usize> = Vec::new();
    for (k, &ch) in gap.iter().enumerate() {
        match ch {
            '(' => stack.push(k),
            ')' => {
                stack.pop();
            }
            _ => {}
        }
    }
    stack.first().copied()
}

fn is_law_word(w: &str) -> bool {
    matches!(w, "법" | "법률" | "영" | "규칙" | "규정")
        || ["법", "법률", "령", "규칙", "규정", "조례"]
            .iter()
            .any(|s| w.ends_with(s))
}

fn old_law_head(c: &[char], i: usize, qs: &[Quote]) -> bool {
    let mut j = i;
    if j > 0 && c.get(j - 1) == Some(&' ') {
        j -= 1;
    }
    if j > 0 && c.get(j - 1) == Some(&')') {
        if let Some(o) = match_open(c, j - 1) {
            j = o;
        }
    }
    let head = if j > 0 && c.get(j - 1) == Some(&'」') {
        qs.iter().find(|q| q.close == j - 1).map_or(i, |q| q.open)
    } else {
        let mut k = j;
        while k > 0 && c.get(k - 1).is_some_and(|&ch| is_hangul(ch)) {
            k -= 1;
        }
        let w: String = c.get(k..j).map_or(String::new(), |s| s.iter().collect());
        if w.ends_with("개정법률") || w.ends_with("폐지법률") {
            return true;
        }
        if k < j && is_law_word(&w) {
            k
        } else {
            i
        }
    };
    let h = c.get(..head).unwrap_or(&[]);
    ends_with(h, "종전의 ") || ends_with(h, "종전의")
}

fn conj_before(c: &[char], i: usize) -> bool {
    let mut j = i;
    while j > 0 && c.get(j - 1) == Some(&' ') {
        j -= 1;
    }
    if j == 0 {
        return false;
    }
    if c.get(j - 1)
        .is_some_and(|ch| matches!(ch, ',' | 'ㆍ' | '·'))
    {
        return true;
    }
    let h = c.get(..j).unwrap_or(&[]);
    ["및", "또는"].iter().any(|w| {
        let n = w.chars().count();
        ends_with(h, w) && (j == n || c.get(j - n - 1).is_some_and(|ch| *ch == ' '))
    })
}

fn clause_end(gap: &[char]) -> bool {
    let mut depth = 0u32;
    let mut last = ' ';
    for &ch in gap {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '.' | ';' if depth == 0 && last == '다' => return true,
            _ => {}
        }
        if depth == 0 {
            last = ch;
        }
    }
    false
}

fn is_connector(gap: &[char]) -> bool {
    let mut s = String::new();
    let mut depth = 0u32;
    for &ch in gap {
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => s.push(ch),
            _ => {}
        }
    }
    let mut t = s.trim().to_string();
    for q in [
        "에 대한 부분",
        "에 관한 부분",
        "각 호 외의 부분",
        "각 목 외의 부분",
        "본문",
        "단서",
        "전단",
        "후단",
        "각 호",
        "각 목",
        "까지",
    ] {
        if let Some(r) = t.strip_prefix(q) {
            t = r.trim().to_string();
        }
    }
    let cs: Vec<char> = t.chars().collect();
    if cs.len() >= 2 && is_hangul(cs[0]) && cs[1] == '목' {
        let rest: String = cs[2..].iter().collect();
        t = rest
            .trim_start_matches(|c: char| c.is_ascii_digit() || c == ')')
            .trim()
            .to_string();
    }
    matches!(
        t.as_str(),
        "및" | "또는" | "," | "ㆍ" | "·" | "와" | "과" | "이나" | "나" | "중" | "부터"
    )
}

fn is_annex_or_table_ref(c: &[char], i: usize) -> bool {
    let mut j = i;
    while j > 0 && c[j - 1] == ' ' {
        j -= 1;
    }
    let prefix = &c[..j];
    ends_with(prefix, "별표")
        || ends_with(prefix, "같은 표")
        || ends_with(prefix, "별지")
        || ends_with(prefix, "서식")
        || (j >= 2
            && c[j - 1].is_ascii_digit()
            && prefix
                .iter()
                .rev()
                .take(12)
                .collect::<String>()
                .contains("표별"))
}

fn classify(
    c: &[char],
    i: usize,
    qs: &[Quote],
    last_abbrev: Option<&(usize, String)>,
    cx: &LineCtx,
) -> Ctx {
    if is_annex_or_table_ref(c, i) {
        return Ctx::OtherLaw;
    }
    let mut j = i;
    if j > 0 && c[j - 1] == ' ' {
        j -= 1;
    }
    let mut paren: Option<usize> = None;
    if j > 0 && c[j - 1] == ')' {
        if let Some(o) = match_open(c, j - 1) {
            paren = Some(o);
            j = o;
        }
    }
    if j > 0 && c[j - 1] == '」' {
        let resolved = qs
            .iter()
            .find(|q| q.close == j - 1)
            .and_then(|q| cx.titles.get(&norm(&q.name)).cloned());
        let is_def = paren.is_some_and(|o| starts_with(&c[o..], "(이하"));
        return match (is_def, resolved) {
            (true, Some(k)) => Ctx::Abbrev(k),
            (_, r) => Ctx::Quoted(r),
        };
    }
    let mut k = j;
    while k > 0 && is_hangul(c[k - 1]) {
        k -= 1;
    }
    if k == j {
        return Ctx::SelfDoc;
    }
    let w: String = c[k..j].iter().collect();
    if w == "부칙" {
        return Ctx::Buchik;
    }
    let before: Option<(String, usize)> = if k >= 2 && c[k - 1] == ' ' {
        let mut b = k - 1;
        while b > 0 && is_hangul(c[b - 1]) {
            b -= 1;
        }
        Some((c[b..k - 1].iter().collect(), b))
    } else {
        None
    };
    let standalone =
        |b: usize| b == 0 || matches!(c.get(b - 1), Some(' ' | '(' | '「' | '“' | '"'));
    let abbr_like = matches!(w.as_str(), "법" | "영" | "규칙" | "규정");
    match before.as_ref().map(|(s, b)| (s.as_str(), *b)) {
        Some(("이", b)) if abbr_like && standalone(b) => return Ctx::SelfDoc,
        Some(("같은", _)) => {
            if w != "법" {
                return Ctx::OtherLaw;
            }
            let q = qs
                .iter()
                .rfind(|q| q.close < i)
                .map(|q| (q.close, cx.titles.get(&norm(&q.name)).cloned()));
            let a = last_abbrev
                .filter(|(p, _)| *p < i)
                .map(|(p, key)| (*p, Some(key.clone())));
            let latest = match (q, a) {
                (Some(q), Some(a)) => Some(if a.0 > q.0 { a } else { q }),
                (q, a) => q.or(a),
            };
            return match (latest, cx.family_act) {
                (Some((_, Some(key))), Some(act)) if key == act => Ctx::Abbrev(key),
                _ => Ctx::GateunSkip,
            };
        }
        _ => {}
    }
    if let Some(t) = cx.defs.get(&w) {
        return match t {
            Some(key) => Ctx::Abbrev(key.clone()),
            None => Ctx::Unresolved,
        };
    }
    if abbr_like {
        return Ctx::Unresolved;
    }
    if ["법", "법률", "령", "규칙", "규정", "조례", "조약", "협정"]
        .iter()
        .any(|s| w.ends_with(s))
    {
        return Ctx::OtherLaw;
    }
    Ctx::SelfDoc
}

#[derive(Clone, Copy)]
struct Span {
    art: ArtNo,
    para: Option<u32>,
    item: Option<ItemNo>,
    subitem: Option<char>,
    inter: bool,
}

fn expand(start: Span, f2: Frag) -> Vec<Span> {
    let Span {
        art: a1,
        para: p1,
        item: i1,
        ..
    } = start;
    let mut v: Vec<Span> = vec![start];
    match f2.first {
        Unit::Jo => {
            let Some(a2) = f2.art else { return v };
            if a2 <= a1 || a2.0 - a1.0 > 300 {
                if a2 != a1 {
                    v.push(Span {
                        art: a2,
                        para: f2.para,
                        item: f2.item,
                        subitem: f2.subitem,
                        inter: false,
                    });
                }
                return v;
            }
            for n in (a1.0 + 1)..=a2.0 {
                if (n, 0) != a2 {
                    v.push(Span {
                        art: (n, 0),
                        para: None,
                        item: None,
                        subitem: None,
                        inter: true,
                    });
                }
            }
            v.push(Span {
                art: a2,
                para: f2.para,
                item: f2.item,
                subitem: f2.subitem,
                inter: false,
            });
        }
        Unit::Hang => {
            let Some(p2) = f2.para else { return v };
            if let Some(p1) = p1 {
                if p2 > p1 && p2 - p1 <= 100 {
                    for p in (p1 + 1)..p2 {
                        v.push(Span {
                            art: a1,
                            para: Some(p),
                            item: None,
                            subitem: None,
                            inter: true,
                        });
                    }
                }
            }
            v.push(Span {
                art: a1,
                para: Some(p2),
                item: f2.item,
                subitem: f2.subitem,
                inter: false,
            });
        }
        Unit::Ho => {
            let Some(i2) = f2.item else { return v };
            if let Some(i1) = i1 {
                if i2.0 > i1.0 && i2.0 - i1.0 <= 100 {
                    for n in (i1.0 + 1)..i2.0 {
                        v.push(Span {
                            art: a1,
                            para: p1,
                            item: Some((n, 0)),
                            subitem: None,
                            inter: true,
                        });
                    }
                }
            }
            v.push(Span {
                art: a1,
                para: p1,
                item: Some(i2),
                subitem: f2.subitem,
                inter: false,
            });
        }
    }
    v
}

#[derive(Clone)]
struct Prev {
    ctx: Ctx,
    art: ArtNo,
    para: Option<u32>,
    end: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LastLaw {
    Old,
    External,
    Own,
}

pub fn scan_line(line: &str, cx: &LineCtx) -> Vec<RefLoc> {
    let c: Vec<char> = line.chars().collect();
    let qs = quotes(&c);
    let mut out = Vec::new();
    let mut prev: Option<Prev> = None;
    let mut outer: Option<(Prev, usize)> = None;
    let mut last_law: Option<(usize, LastLaw)> = None;
    let mut last_abbrev: Option<(usize, String)> = None;
    let mut i = 0;

    while i < c.len() {
        let is_start = c[i] == '제' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit());
        if !is_start {
            i += 1;
            continue;
        }
        if i == 0 {
            if let Some((f, end0)) = parse_frag(&c, i) {
                if f.first == Unit::Jo
                    && (c.get(end0) == Some(&'(')
                        || starts_with(&c[end0..], " 삭제")
                        || starts_with(&c[end0..], "삭제")
                        || (end0 == c.len() && f.para.is_none() && f.item.is_none()))
                {
                    i = end0;
                    continue;
                }
            }
        }
        let Some((f, end0)) = parse_frag(&c, i) else {
            i += 1;
            continue;
        };
        if outer.as_ref().is_some_and(|(_, close)| i > *close) {
            if let Some((p, _)) = outer.take() {
                prev = Some(p);
            }
        }
        let mut paren_incl = false;
        if outer.is_none() {
            if let Some(p) = prev.as_ref().filter(|p| p.end <= i) {
                if let Some(o) = c.get(p.end..i).and_then(unclosed_open).map(|o| o + p.end) {
                    let close = match_close(&c, o);
                    let gap: String = c
                        .get(p.end..i)
                        .map_or(String::new(), |s| s.iter().collect());
                    let body: String = c
                        .get(o..close.min(c.len()))
                        .map_or(String::new(), |s| s.iter().collect());
                    paren_incl = gap.trim() == "("
                        && (body.contains("준용하는 경우를 포함")
                            || body.contains("준용되는 경우를 포함")
                            || matches!(p.ctx, Ctx::OtherLaw | Ctx::Quoted(None)));
                    outer = Some((p.clone(), close));
                }
            }
        }
        let in_paren = outer.is_some();
        let cont = prev
            .as_ref()
            .filter(|p| p.end <= i && is_connector(&c[p.end..i]));
        let same_jo = ends_with(&c[..i], "같은 조 ");
        let same_hang = ends_with(&c[..i], "같은 항 ");

        let base: Option<(Ctx, Span)> = if in_double_quotes(&c, i) {
            f.art.map(|a| {
                (
                    Ctx::InQuote,
                    Span {
                        art: a,
                        para: f.para,
                        item: f.item,
                        subitem: f.subitem,
                        inter: false,
                    },
                )
            })
        } else {
            match f.first {
                Unit::Jo => {
                    let ctx = match cont {
                        Some(p) => p.ctx.clone(),
                        None if paren_incl => prev.as_ref().map_or(Ctx::SelfDoc, |p| p.ctx.clone()),
                        None if old_law_head(&c, i, &qs) => Ctx::OldLaw,
                        None => {
                            let k = classify(&c, i, &qs, last_abbrev.as_ref(), cx);
                            let tied = |want: LastLaw| {
                                last_law.is_some_and(|(e, kind)| {
                                    kind == want
                                        && e <= i
                                        && !clause_end(c.get(e..i).unwrap_or(&[]))
                                })
                            };
                            let coord_before = conj_before(&c, i)
                                || ends_with(&c[..i], "하거나 ")
                                || ends_with(&c[..i], "하거나");
                            if k == Ctx::SelfDoc && !in_paren && coord_before {
                                if tied(LastLaw::Old) {
                                    Ctx::OldLaw
                                } else if tied(LastLaw::External) {
                                    Ctx::OtherLaw
                                } else if let Some((ae, akey)) = last_abbrev.as_ref() {
                                    let same_base_art = f.art.is_some_and(|a| {
                                        prev.as_ref().is_some_and(|p| p.art.0 == a.0)
                                    });
                                    if *ae <= i
                                        && i - *ae <= 40
                                        && same_base_art
                                        && !clause_end(c.get(*ae..i).unwrap_or(&[]))
                                        && prev
                                            .as_ref()
                                            .is_some_and(|p| p.ctx == Ctx::Abbrev(akey.clone()))
                                    {
                                        Ctx::Abbrev(akey.clone())
                                    } else {
                                        k
                                    }
                                } else {
                                    k
                                }
                            } else {
                                k
                            }
                        }
                    };
                    f.art.map(|a| {
                        (
                            ctx,
                            Span {
                                art: a,
                                para: f.para,
                                item: f.item,
                                subitem: f.subitem,
                                inter: false,
                            },
                        )
                    })
                }
                Unit::Hang => {
                    let parent = if same_jo { prev.as_ref() } else { cont };
                    parent.map(|p| {
                        (
                            p.ctx.clone(),
                            Span {
                                art: p.art,
                                para: f.para,
                                item: f.item,
                                subitem: f.subitem,
                                inter: false,
                            },
                        )
                    })
                }
                Unit::Ho => {
                    let parent = if same_hang || same_jo {
                        prev.as_ref()
                    } else {
                        cont
                    };
                    parent.map(|p| {
                        (
                            p.ctx.clone(),
                            Span {
                                art: p.art,
                                para: p.para,
                                item: f.item,
                                subitem: f.subitem,
                                inter: false,
                            },
                        )
                    })
                }
            }
        };

        let Some((ctx, start_span)) = base else {
            if f.first == Unit::Hang && !same_jo && cont.is_none() {
                prev = None;
            }
            i = end0;
            continue;
        };

        let mut end = end0;
        let spans = if starts_with(&c[end0..], "부터 ") || starts_with(&c[end0..], "부터") {
            let mut k = end0 + 2;
            while c.get(k) == Some(&' ') {
                k += 1;
            }
            if let Some((f2, e2)) = parse_frag(&c, k) {
                if starts_with(&c[e2..], "까지") {
                    end = e2 + 2;
                    expand(start_span, f2)
                } else {
                    vec![start_span]
                }
            } else {
                vec![start_span]
            }
        } else {
            vec![start_span]
        };

        if let Some(last) = spans.last() {
            prev = Some(Prev {
                ctx: ctx.clone(),
                art: last.art,
                para: last.para,
                end,
            });
            if !in_paren {
                match &ctx {
                    Ctx::OldLaw => last_law = Some((end, LastLaw::Old)),
                    Ctx::Quoted(_) | Ctx::OtherLaw | Ctx::GateunSkip => {
                        last_law = Some((end, LastLaw::External))
                    }
                    Ctx::SelfDoc => last_law = Some((end, LastLaw::Own)),
                    Ctx::Abbrev(k) => {
                        last_law = Some((end, LastLaw::Own));
                        last_abbrev = Some((end, k.clone()));
                    }
                    _ => {}
                }
            }
        }

        for sp in spans {
            out.push(RefLoc {
                ctx: ctx.clone(),
                art: sp.art,
                para: sp.para,
                item: sp.item,
                subitem: sp.subitem,
                intermediate: sp.inter,
                col: i,
            });
        }
        i = end;
    }
    out
}
