//! 한 줄에서 `제N조[의M][제K항[제J호]]` 인용을 찾아 어느 파일을 가리키는지 정한다.

use std::collections::BTreeMap;

use crate::doc::{norm, ArtNo, ItemNo, MOK_CHARS};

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

/// 인용이 가리키는 곳.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ctx {
    /// 같은 파일
    SelfDoc,
    /// 이 파일이 정의한 줄임말(`법`·`영` 등)이나 정의 문장 바로 뒤 → 그 파일 열쇠
    Abbrev(String),
    /// 「…」 바로 뒤(바깥 법령). 묶음 안 파일이면 그 열쇠(위임 확인에만 씀)
    Quoted(Option<String>),
    /// 따옴표 없는 다른 법령 이름 뒤
    OtherLaw,
    /// `같은 법`인데 앞 법령이 이 묶음 법률이 아님
    GateunSkip,
    /// 정의가 없는 `법`·`영`·`규칙`·`규정`
    Unresolved,
    /// `부칙 제N조`
    Buchik,
    /// 큰따옴표 안(다른 법령 문장을 옮겨 적거나 준용 때 바꿔 읽는 말). 검사에서 뺀다.
    InQuote,
    /// `종전의 「…」`·`종전의 제N조`처럼 옛 법령을 일부러 가리키는 구(그 구에 `및`·`또는`으로
    /// 나란히 이어진 맨 인용 포함). 검사에서 뺀다.
    OldLaw,
}

/// 바깥 법령 인용 뒤에 `같은 법` 없이 `및`·`또는` 등으로 이어진 맨 인용에 붙이는 말.
pub const NOTE_AFTER_EXTERNAL: &str = "바깥 법령 뒤 「같은 법」 없이 이어진 인용";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefLoc {
    pub ctx: Ctx,
    pub art: ArtNo,
    pub para: Option<u32>,
    pub item: Option<ItemNo>,
    pub subitem: Option<char>,
    /// `부터 … 까지` 사이에서 펼친 번호(끝점 아님)
    pub intermediate: bool,
    /// 줄 안 글자 위치
    pub col: usize,
    /// 같은 문장 앞에 바깥 법령 인용이 있고, 이 인용은 접속어 뒤 맨 `제N조`라 이 문서로 풀었음
    pub after_external: bool,
}

pub struct LineCtx<'a> {
    pub defs: &'a BTreeMap<String, Option<String>>,
    /// 띄어쓰기 뺀 제목 → 파일 열쇠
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

/// `c[i]`에서 시작하는 `제N조…`/`제K항…`/`제J호…` 조각과 끝 위치.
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

/// `gap` 안에서 닫히지 않은 가장 바깥 `(`의 위치.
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

/// `c[open]`이 `(`일 때 짝 `)`의 위치. 없으면 줄 끝.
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

fn is_law_word(w: &str) -> bool {
    matches!(w, "법" | "영" | "규칙" | "규정")
        || ["법", "령", "규칙", "규정", "조례"]
            .iter()
            .any(|s| w.ends_with(s))
}

/// 인용 머리(앞 법령 이름이 있으면 그 첫 글자, 없으면 `제N조`) 바로 앞이 `종전의`인가.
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
        if k < j && is_law_word(&w) {
            k
        } else {
            i
        }
    };
    let h = c.get(..head).unwrap_or(&[]);
    ends_with(h, "종전의 ") || ends_with(h, "종전의")
}

/// `제N조` 바로 앞(공백 뺌)이 나란히 잇는 말(`및`·`또는`·`,`·`ㆍ`)인가.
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

/// 문장이 끝났는가(`다.`·`다;`). 괄호 안은 보지 않는다.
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

/// `c[close]`가 `」`일 때 그 「…」 안 이름.
pub fn quote_name_ending(c: &[char], close: usize) -> Option<String> {
    quotes(c)
        .into_iter()
        .find(|q| q.close == close)
        .map(|q| q.name)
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

/// 앞 인용과 이어 주는 말인가. 괄호 안 글, `본문`·`단서` 같은 꾸밈말, `나목` 같은 목 표시는 걷어 내고 본다.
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
        "및" | "또는" | "," | "ㆍ" | "·" | "와" | "과" | "이나" | "나" | "중"
    )
}

fn classify(
    c: &[char],
    i: usize,
    qs: &[Quote],
    last_abbrev: Option<&(usize, String)>,
    cx: &LineCtx,
) -> Ctx {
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
    // `이 법`의 `이`는 따로 선 낱말일 때만(`…한다)이 법`의 `이`는 조사).
    let standalone = |b: usize| b == 0 || matches!(c.get(b - 1), Some(' ' | '(' | '「' | '“'));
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
    if ["법", "령", "규칙", "규정", "조례", "조약", "협정"]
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
    item: Option<ItemNo>,
    end: usize,
    after_external: bool,
}

/// 줄에서 괄호 밖 마지막 인용의 끝과 갈래.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LastLaw {
    Old,
    External,
    Own,
}

/// 한 줄의 인용을 모두 찾는다(범위는 펼친다). `제K항`·`제J호`로 시작하는 조각은
/// 앞 인용에 `및`·`,` 등으로 이어지거나 `같은 조`·`같은 항` 뒤일 때만 잡는다.
/// 앞 인용 뒤 괄호 안 인용은 괄호가 닫히면 앞 인용 목록을 끊지 않는다.
pub fn scan_line(line: &str, cx: &LineCtx) -> Vec<RefLoc> {
    let c: Vec<char> = line.chars().collect();
    let qs = quotes(&c);
    let mut out = Vec::new();
    let mut prev: Option<Prev> = None;
    // 앞 인용 뒤에 열린 괄호 안을 읽는 동안 괄호 밖 앞 인용과 그 괄호의 `)` 위치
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
                    paren_incl = gap.trim() == "(" && body.contains("준용하는 경우를 포함");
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
        let mut after_ext = false;
        let base: Option<(Ctx, Span)> = match f.first {
            Unit::Jo => {
                let ctx = match cont {
                    Some(p) => {
                        after_ext = p.after_external;
                        p.ctx.clone()
                    }
                    // `법 제N조(제M조에서 준용하는 경우를 포함한다)`: 괄호 안도 같은 법령
                    None if paren_incl => prev.as_ref().map_or(Ctx::SelfDoc, |p| p.ctx.clone()),
                    None if old_law_head(&c, i, &qs) => Ctx::OldLaw,
                    None => {
                        let k = classify(&c, i, &qs, last_abbrev.as_ref(), cx);
                        let tied = |want: LastLaw| {
                            last_law.is_some_and(|(e, kind)| {
                                kind == want && e <= i && !clause_end(c.get(e..i).unwrap_or(&[]))
                            })
                        };
                        if k == Ctx::SelfDoc && !in_paren && conj_before(&c, i) {
                            if tied(LastLaw::Old) {
                                Ctx::OldLaw
                            } else if tied(LastLaw::External) {
                                // `「협동조합 기본법」 제2조제1호에 따른 X 및 제2조제3호에 따른 Y`:
                                // 같은 문장 앞 바깥 법령에 `및`·`또는`으로 이어진 맨 `제N조`는 바깥 법령 이어받기로 뺀다.
                                Ctx::OtherLaw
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
            Unit::Hang => match (&prev, cont) {
                (_, Some(p)) if p.para.is_some() => {
                    after_ext = p.after_external;
                    Some((
                        p.ctx.clone(),
                        Span {
                            art: p.art,
                            para: f.para,
                            item: f.item,
                            subitem: f.subitem,
                            inter: false,
                        },
                    ))
                }
                (Some(p), _) if same_jo => Some((
                    p.ctx.clone(),
                    Span {
                        art: p.art,
                        para: f.para,
                        item: f.item,
                        subitem: f.subitem,
                        inter: false,
                    },
                )),
                _ => None,
            },
            Unit::Ho => match (&prev, cont) {
                (_, Some(p)) if p.item.is_some() => {
                    after_ext = p.after_external;
                    Some((
                        p.ctx.clone(),
                        Span {
                            art: p.art,
                            para: p.para,
                            item: f.item,
                            subitem: f.subitem,
                            inter: false,
                        },
                    ))
                }
                (Some(p), _) if same_hang => Some((
                    p.ctx.clone(),
                    Span {
                        art: p.art,
                        para: p.para,
                        item: f.item,
                        subitem: f.subitem,
                        inter: false,
                    },
                )),
                _ => None,
            },
        };
        let Some((ctx, start_span)) = base else {
            prev = None;
            i = end0;
            continue;
        };
        let in_quote = c[..i].iter().filter(|&&ch| ch == '"').count() % 2 == 1;
        let ctx = if in_quote { Ctx::InQuote } else { ctx };
        let mut locs: Vec<Span> = vec![start_span];
        let mut end = end0;
        if starts_with(&c[end..], "부터") {
            let mut j = end + 2;
            while c.get(j) == Some(&' ') {
                j += 1;
            }
            if let Some((f2, e2)) = parse_frag(&c, j) {
                if starts_with(&c[e2..], "까지") {
                    locs = expand(start_span, f2);
                    end = e2 + 2;
                }
            }
        }
        if let Ctx::Abbrev(k) = &ctx {
            last_abbrev = Some((i, k.clone()));
        }
        if !in_paren {
            let kind = match ctx {
                Ctx::OldLaw => LastLaw::Old,
                Ctx::Quoted(_) | Ctx::OtherLaw | Ctx::GateunSkip => LastLaw::External,
                _ => LastLaw::Own,
            };
            last_law = Some((end, kind));
        }
        let after_ext = after_ext && ctx == Ctx::SelfDoc;
        for s in &locs {
            out.push(RefLoc {
                ctx: ctx.clone(),
                art: s.art,
                para: s.para,
                item: s.item,
                subitem: s.subitem,
                intermediate: s.inter,
                col: i,
                after_external: after_ext,
            });
        }
        let last = locs.last().copied().unwrap_or(start_span);
        prev = Some(Prev {
            ctx,
            art: last.art,
            para: last.para,
            item: last.item,
            end,
            after_external: after_ext,
        });
        i = end;
    }
    out
}
