//! 자치법규 글에서 인용을 찾는다(순수 함수).
//!
//! - 「법령 이름」 [(이하 "X"라 한다)] 제N조…: 중앙 법령 인용. 이름에 「조례」가 있거나 「○○시 … 규칙」 꼴이면 다른 자치법규 인용.
//! - 같은 법·같은 법 시행령·같은 법 시행규칙·같은 영·같은 규칙·동법: 앞서 나온 「」 이름으로 푼다.
//! - 줄임말(「(이하 "X"라 한다)」로 정의한 X, 그리고 정의 없이 쓰인 법·영·시행령·시행규칙·규칙) + 제N조: 줄임말 인용. 풀기는 `resolve`.
//! - 이 조례·이 규칙 제N조, 앞에 법령 표시가 없는 제N조·제N항·제N호: 같은 자치법규 안 인용.
//! - 「및」「,」「와·과」「부터」「또는」만 사이에 둔 다음 번호는 앞 인용의 법령·조를 이어받는다(「법 제9조제2항 및 제3항」).
use crate::mark::korean_no;
use crate::ordin::Frag;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LawRef {
    Internal,
    Named(String),
    Alias(String),
    Unknown(String),
    Ordinance(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Path {
    pub article: Option<String>,
    pub para: Option<String>,
    pub item: Option<String>,
    pub sub: Option<String>,
    pub sub_label: Option<String>,
    pub qualifier: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    pub frag: usize,
    pub start: usize,
    pub end: usize,
    pub law: LawRef,
    pub path: Path,
    pub evidence: String,
    pub evidence_context: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasDef {
    pub alias: String,
    pub law: String,
    pub frag: usize,
    pub offset: usize,
}

const BUILTIN: [&str; 5] = ["시행규칙", "시행령", "규칙", "법", "영"];
const QUALIFIERS: [&str; 6] = [
    "각 호 외의 부분",
    "각 호의 부분",
    "본문",
    "단서",
    "전단",
    "후단",
];
const NUMBER_WORDS: [&str; 10] = [
    "조례", "법률", "규칙", "령", "고시", "훈령", "예규", "공고", "별지", "별표",
];
const SAME: [(&str, u8); 8] = [
    ("같은 법 시행령", 1),
    ("같은 법 시행규칙", 2),
    ("동법 시행령", 1),
    ("동법 시행규칙", 2),
    ("같은 법", 0),
    ("동법", 0),
    ("같은 영", 3),
    ("같은 규칙", 4),
];

fn is_hangul(c: char) -> bool {
    ('\u{ac00}'..='\u{d7a3}').contains(&c)
}

fn boundary_before(t: &str, i: usize) -> bool {
    t[..i].chars().next_back().is_none_or(|c| !is_hangul(c))
}

fn boundary_after(s: &str) -> bool {
    s.chars().next().is_none_or(|c| !is_hangul(c))
}

fn ws_len(s: &str) -> usize {
    s.len() - s.trim_start().len()
}

/// 법령 이름 → act·decree·rule(이름 끝 글자로만 가른다).
pub fn law_kind(name: &str) -> &'static str {
    if name.ends_with('령') || name.ends_with("규정") {
        "decree"
    } else if name.ends_with("규칙") {
        "rule"
    } else {
        "act"
    }
}

/// 다른 자치법규 이름인가: 「조례」가 들어 있거나, 첫 낱말이 ○○시·군·구·도이고 규칙·규정·훈령으로 끝난다.
pub fn is_ordinance_name(name: &str) -> bool {
    if name.contains("조례") {
        return true;
    }
    let first = name.split_whitespace().next().unwrap_or("");
    (name.ends_with("규칙") || name.ends_with("규정") || name.ends_with("훈령"))
        && first.chars().count() >= 2
        && first.ends_with(['시', '군', '구', '도'])
}

/// 「(이하 "X"이라 한다)」·「(이하 “X”라 한다)」 → (X, 쓴 바이트 수). 곧은·굽은 따옴표 모두.
pub fn alias_def(s: &str) -> Option<(String, usize)> {
    let r = s
        .trim_start()
        .strip_prefix('(')?
        .strip_prefix("이하")?
        .trim_start();
    let open = r.chars().next()?;
    if !matches!(open, '"' | '“' | '”' | '\'' | '‘' | '’') {
        return None;
    }
    let body = &r[open.len_utf8()..];
    let end = body.find(['"', '“', '”', '\'', '‘', '’'])?;
    let alias = body[..end].trim();
    if alias.is_empty() || alias.chars().count() > 20 {
        return None;
    }
    let q = body[end..].chars().next()?;
    let tail = body[end + q.len_utf8()..].trim_start();
    let tail = tail
        .strip_prefix("이라")
        .or_else(|| tail.strip_prefix("라"))?
        .trim_start();
    let tail = tail.strip_prefix("한다")?.trim_start();
    let tail = tail.strip_prefix(')')?;
    Some((alias.to_owned(), s.len() - tail.len()))
}

#[derive(Default)]
struct Ctx {
    act: Option<String>,
    decree: Option<String>,
    rule: Option<String>,
}

impl Ctx {
    fn see(&mut self, name: &str) {
        let slot = match law_kind(name) {
            "decree" => &mut self.decree,
            "rule" => &mut self.rule,
            _ => &mut self.act,
        };
        *slot = Some(name.to_owned());
    }
}

fn same_law(s: &str, ctx: &Ctx) -> Option<(LawRef, usize)> {
    let (form, k) = SAME
        .iter()
        .find(|(f, _)| s.starts_with(f) && boundary_after(&s[f.len()..]))?;
    let name = match *k {
        0 => ctx.act.clone(),
        1 => ctx.act.as_ref().map(|a| format!("{a} 시행령")),
        2 => ctx.act.as_ref().map(|a| format!("{a} 시행규칙")),
        3 => ctx.decree.clone(),
        _ => ctx.rule.clone(),
    };
    Some((
        name.map_or_else(|| LawRef::Unknown((*form).to_owned()), LawRef::Named),
        form.len(),
    ))
}

/// 「제N조」「제N조의M」「제N항」「제N호」「제N호의M」 한 칸 → (번호, 단위, 쓴 바이트).
fn unit(s: &str) -> Option<(String, char, usize)> {
    let r = s.strip_prefix('제')?;
    let d = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
    if d == 0 {
        return None;
    }
    let n: u64 = r[..d].parse().ok()?;
    if n == 0 {
        return None;
    }
    let after = &r[d..];
    let u = after.chars().next()?;
    if !matches!(u, '조' | '항' | '호') {
        return None;
    }
    let mut used = '제'.len_utf8() + d + u.len_utf8();
    let mut num = n.to_string();
    if u != '항'
        && let Some(b) = after[u.len_utf8()..].strip_prefix('의')
    {
        let bd = b.find(|c: char| !c.is_ascii_digit()).unwrap_or(b.len());
        if let Ok(bn) = b[..bd].parse::<u64>()
            && bn > 0
        {
            num = format!("{num}_{bn}");
            used += '의'.len_utf8() + bd;
        }
    }
    Some((num, u, used))
}

/// 「가목」 → (번호, 표시, 쓴 바이트).
fn mok(s: &str) -> Option<(String, String, usize)> {
    let c = s.chars().next()?;
    if !s[c.len_utf8()..].starts_with('목') {
        return None;
    }
    let n = korean_no(&c.to_string())?;
    Some((
        n.to_string(),
        format!("{c}목"),
        c.len_utf8() + '목'.len_utf8(),
    ))
}

/// `s`는 「제」로 시작한다. `base`는 상대 인용(제1항·제2호)의 기준 조·항.
pub fn parse_path(s: &str, base: &Path) -> Option<(Path, usize)> {
    let (n, u, mut used) = unit(s)?;
    let mut path = Path::default();
    let mut level = match u {
        '조' => {
            path.article = Some(n);
            1
        }
        '항' => {
            path.article = Some(base.article.clone()?);
            path.para = Some(n);
            2
        }
        _ => {
            path.article = Some(base.article.clone()?);
            path.para = Some(base.para.clone().unwrap_or_else(|| "0".to_owned()));
            path.item = Some(n);
            3
        }
    };
    loop {
        let rest = &s[used..];
        let gap = usize::from(rest.starts_with(' ') && rest[1..].starts_with('제'));
        let r = &rest[gap..];
        if let Some((n, u, k)) = unit(r) {
            let lv = match u {
                '조' => 1,
                '항' => 2,
                _ => 3,
            };
            if lv <= level {
                break;
            }
            if lv == 2 {
                path.para = Some(n);
            } else {
                path.para.get_or_insert_with(|| "0".to_owned());
                path.item = Some(n);
            }
            level = lv;
            used += gap + k;
            continue;
        }
        if level == 3
            && gap == 0
            && let Some((n, label, k)) = mok(r)
        {
            path.sub = Some(n);
            path.sub_label = Some(label);
            used += k;
        }
        break;
    }
    let rest = &s[used..];
    let w = ws_len(rest);
    if let Some(q) = QUALIFIERS.iter().find(|q| rest[w..].starts_with(**q)) {
        path.qualifier = Some((*q).to_owned());
        used += w + q.len();
    }
    Some((path, used))
}

fn connector_gap(g: &str) -> bool {
    let g = g.trim();
    let g = g.strip_prefix("까지").map_or(g, str::trim);
    matches!(
        g,
        "" | "및" | "또는" | "," | "ㆍ" | "·" | "와" | "과" | "부터" | "내지" | "이나" | "나"
    )
}

fn floor_char(t: &str, mut idx: usize) -> usize {
    idx = idx.min(t.len());
    while idx > 0 && !t.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn ceil_char(t: &str, mut idx: usize) -> usize {
    idx = idx.min(t.len());
    while idx < t.len() && !t.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

fn step_back_chars(t: &str, from: usize, n: usize) -> usize {
    let mut cur = floor_char(t, from);
    let mut taken = 0;
    for (idx, _) in t[..cur].char_indices().rev() {
        cur = idx;
        taken += 1;
        if taken >= n {
            break;
        }
    }
    cur
}

fn step_fwd_chars(t: &str, from: usize, n: usize) -> usize {
    let cur = ceil_char(t, from);
    let mut taken = 0;
    for (off, ch) in t[cur..].char_indices() {
        taken += 1;
        if taken >= n {
            return cur + off + ch.len_utf8();
        }
    }
    t.len()
}

fn sentence_bounds(t: &str, s: usize, e: usize) -> (usize, usize) {
    let mut sent_start = 0;
    if let Some(nl) = t[..s].rfind('\n') {
        sent_start = nl + 1;
    }
    let mut search = sent_start;
    while let Some(pos) = t[search..s].find("다.") {
        let after = search + pos + "다.".len();
        let tail = &t[after..s];
        if tail.is_empty() || tail.starts_with(char::is_whitespace) {
            sent_start = after;
        }
        search = after;
    }
    let mut sent_end = t.len();
    if let Some(nl) = t[e..].find('\n') {
        sent_end = e + nl;
    }
    let mut fsearch = e;
    while fsearch < sent_end {
        let Some(pos) = t[fsearch..sent_end].find("다.") else {
            break;
        };
        let after = fsearch + pos + "다.".len();
        let rest = &t[after..sent_end];
        if rest.is_empty() || rest.starts_with(char::is_whitespace) || rest.starts_with('<') {
            sent_end = after;
            break;
        }
        fsearch = after;
    }
    (sent_start, sent_end)
}

/// 인용 조각 `t[start..end]` 앞뒤로 문장·조항 원문 문맥을 붙인다(순수 함수, UTF-8 경계 안전).
/// - 결과는 항상 `t`의 원문 부분문자열이며, 유효한 비공백 `t[start..end]`를 반드시 포함한다.
/// - 전체 조각이 240자 이하면 앞뒤 공백만 정리한 원문 전체를 돌려준다.
/// - 240자를 넘으면 `start..end`가 속한 문장(`다.`·줄바꿈 경계)을 먼저 취하고,
///   그 문장도 240자를 넘으면 앞뒤 60자 바깥 공백/구두점 경계로 확장한다.
pub fn evidence_context(t: &str, start: usize, end: usize) -> String {
    const MAX_CTX_CHARS: usize = 240;
    const HALF_WIN_CHARS: usize = 60;
    const SNAP_EXTRA_CHARS: usize = 20;

    let trimmed = t.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let s = floor_char(t, start);
    let e = ceil_char(t, end).max(s);
    if trimmed.chars().count() <= MAX_CTX_CHARS {
        return trimmed.to_owned();
    }

    let (mut lo, mut hi) = sentence_bounds(t, s, e);
    let sent = t[lo..hi].trim();
    let span_trim = t[s..e].trim();
    if sent.chars().count() <= MAX_CTX_CHARS && (span_trim.is_empty() || sent.contains(span_trim)) {
        return sent.to_owned();
    }

    let target_lo = step_back_chars(t, s, HALF_WIN_CHARS).max(lo);
    let snap_lo_limit = step_back_chars(t, target_lo, SNAP_EXTRA_CHARS).max(lo);
    let mut win_lo = target_lo;
    if target_lo > lo {
        for (idx, ch) in t[snap_lo_limit..target_lo].char_indices().rev() {
            if ch.is_whitespace() || matches!(ch, '(' | '「' | '[' | ',' | '·') {
                win_lo = snap_lo_limit + idx + ch.len_utf8();
                break;
            }
        }
    }
    lo = win_lo.min(s);

    let target_hi = step_fwd_chars(t, e, HALF_WIN_CHARS).min(hi);
    let snap_hi_limit = step_fwd_chars(t, target_hi, SNAP_EXTRA_CHARS).min(hi);
    let mut win_hi = target_hi;
    if target_hi < hi {
        for (off, ch) in t[target_hi..snap_hi_limit].char_indices() {
            if ch.is_whitespace() {
                win_hi = target_hi + off;
                break;
            }
            if matches!(ch, '.' | ',' | ')' | ']' | '」') {
                win_hi = target_hi + off + ch.len_utf8();
                break;
            }
        }
    }
    hi = win_hi.max(e);
    t[lo..hi].trim().to_owned()
}

fn with_path(
    t: &str,
    start: usize,
    at: usize,
    law: LawRef,
    base: &Path,
    frag: usize,
) -> Option<Mention> {
    let w = ws_len(&t[at..]);
    let s = &t[at + w..];
    let (_, u, _) = unit(s)?;
    if u != '조' {
        return None;
    }
    let (path, used) = parse_path(s, base)?;
    let end = at + w + used;
    Some(Mention {
        frag,
        start,
        end,
        law,
        path,
        evidence: t[start..end].to_owned(),
        evidence_context: evidence_context(t, start, end),
    })
}

/// 「법령 이름」 바로 뒤의 「(이하 "X"라 한다)」를 문서 순서대로 모은다.
pub fn find_alias_defs(frags: &[Frag]) -> Vec<AliasDef> {
    let mut defs = Vec::new();
    for (fi, f) in frags.iter().enumerate() {
        let t = f.text.as_str();
        let mut from = 0;
        while let Some(k) = t[from..].find('」') {
            let at = from + k + '」'.len_utf8();
            if let Some((alias, _)) = alias_def(&t[at..])
                && let Some(open) = t[..at].rfind('「')
            {
                let name = t[open + '「'.len_utf8()..at - '」'.len_utf8()].trim();
                defs.push(AliasDef {
                    alias,
                    law: name.to_owned(),
                    frag: fi,
                    offset: open,
                });
            }
            from = at;
        }
    }
    defs
}

/// 글 조각(문서 순서)에서 인용을 찾는다. `defs`는 `find_alias_defs`의 결과(줄임말 낱말 목록으로 쓴다).
pub fn extract(frags: &[Frag], defs: &[AliasDef]) -> Vec<Mention> {
    let mut tokens: Vec<String> = BUILTIN.iter().map(|s| (*s).to_owned()).collect();
    for d in defs {
        if !tokens.contains(&d.alias) {
            tokens.push(d.alias.clone());
        }
    }
    tokens.sort_by(|a, b| {
        b.chars()
            .count()
            .cmp(&a.chars().count())
            .then_with(|| a.cmp(b))
    });
    let mut ctx = Ctx::default();
    let mut out = Vec::new();
    for (fi, f) in frags.iter().enumerate() {
        let t = f.text.as_str();
        let base = Path {
            article: Some(f.article.clone()),
            para: f.para.clone(),
            ..Path::default()
        };
        let mut carry: Option<(LawRef, Path, usize)> = None;
        let mut i = 0;
        while let Some(c) = t[i..].chars().next() {
            let s = &t[i..];
            // 1. 「이름」 [(이하 "X"라 한다)] [제N조…]
            if s.starts_with('「')
                && let Some(close) = s.find('」')
            {
                let name = s['「'.len_utf8()..close].trim().to_owned();
                let mut j = i + close + '」'.len_utf8();
                if let Some((_, used)) = alias_def(&t[j..]) {
                    j += used;
                }
                let law = if is_ordinance_name(&name) {
                    LawRef::Ordinance(name)
                } else {
                    ctx.see(&name);
                    LawRef::Named(name)
                };
                match with_path(t, i, j, law, &base, fi) {
                    Some(m) => {
                        i = m.end;
                        carry = Some((m.law.clone(), m.path.clone(), m.end));
                        out.push(m);
                    }
                    None => {
                        carry = None;
                        i = j;
                    }
                }
                continue;
            }
            // 2. 같은 법·같은 법 시행령·같은 영 …
            if boundary_before(t, i)
                && let Some((law, len)) = same_law(s, &ctx)
            {
                if let LawRef::Named(n) = &law {
                    ctx.see(n);
                }
                match with_path(t, i, i + len, law, &base, fi) {
                    Some(m) => {
                        i = m.end;
                        carry = Some((m.law.clone(), m.path.clone(), m.end));
                        out.push(m);
                    }
                    None => {
                        carry = None;
                        i += len;
                    }
                }
                continue;
            }
            // 3. 이 조례·이 규칙 제N조
            if boundary_before(t, i)
                && (s.starts_with("이 조례") || s.starts_with("이 규칙"))
                && let Some(m) = with_path(t, i, i + "이 조례".len(), LawRef::Internal, &base, fi)
            {
                i = m.end;
                carry = Some((m.law.clone(), m.path.clone(), m.end));
                out.push(m);
                continue;
            }
            // 4. 줄임말 + 제N조
            if boundary_before(t, i)
                && let Some(tok) = tokens
                    .iter()
                    .find(|k| s.starts_with(k.as_str()) && boundary_after(&s[k.len()..]))
                && let Some(m) =
                    with_path(t, i, i + tok.len(), LawRef::Alias(tok.clone()), &base, fi)
            {
                i = m.end;
                carry = Some((m.law.clone(), m.path.clone(), m.end));
                out.push(m);
                continue;
            }
            // 5. 법령 표시 없는 제N조·제N항·제N호
            if s.starts_with('제')
                && let Some((_, u, _)) = unit(s)
            {
                let carried = carry
                    .as_ref()
                    .filter(|(_, _, end)| connector_gap(&t[*end..i]));
                let (law, from) = match carried {
                    Some((l, p, _)) => (l.clone(), p.clone()),
                    None => (LawRef::Internal, base.clone()),
                };
                let before = t[..i].trim_end();
                let numbered = u == '호' && NUMBER_WORDS.iter().any(|w| before.ends_with(w));
                if let Some((path, used)) = parse_path(s, &from) {
                    let end = i + used;
                    let form = t[end..].trim_start().starts_with("서식");
                    if !numbered && !form {
                        let m = Mention {
                            frag: fi,
                            start: i,
                            end,
                            law,
                            path,
                            evidence: t[i..end].to_owned(),
                            evidence_context: evidence_context(t, i, end),
                        };
                        carry = Some((m.law.clone(), m.path.clone(), end));
                        out.push(m);
                    }
                    i = end;
                    continue;
                }
            }
            i += c.len_utf8();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolve::resolve_alias;

    fn frag(text: &str, art: &str, para: Option<&str>) -> Frag {
        Frag {
            node: format!("D#{art}"),
            article: art.into(),
            para: para.map(Into::into),
            text: text.into(),
        }
    }

    #[test]
    fn alias_def_quote_forms() {
        assert_eq!(
            alias_def("(이하 \"법\"이라 한다) 제3조").map(|x| x.0),
            Some("법".into())
        );
        assert_eq!(
            alias_def("(이하 “시행규칙”이라 한다)").map(|x| x.0),
            Some("시행규칙".into())
        );
        assert_eq!(
            alias_def("(이하“수급실태조사”라 한다)").map(|x| x.0),
            Some("수급실태조사".into())
        );
        assert_eq!(alias_def("(이하 같다)"), None);
        assert_eq!(alias_def("(이하 \"법\"이라 한다"), None);
    }

    #[test]
    fn named_alias_carry_and_qualifier() {
        let f = vec![frag(
            "「주차장법」(이하 \"법\"이라 한다) 제9조제2항 및 제3항에 따라 법 제14조제2항에 따른 것과 제1항 각 호 외의 부분",
            "2",
            Some("1"),
        )];
        let defs = find_alias_defs(&f);
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].law, "주차장법");
        let m = extract(&f, &defs);
        let got: Vec<(&str, &LawRef)> = m.iter().map(|m| (m.evidence.as_str(), &m.law)).collect();
        assert_eq!(
            got,
            vec![
                (
                    "「주차장법」(이하 \"법\"이라 한다) 제9조제2항",
                    &LawRef::Named("주차장법".into())
                ),
                ("제3항", &LawRef::Named("주차장법".into())),
                ("법 제14조제2항", &LawRef::Alias("법".into())),
                ("제1항 각 호 외의 부분", &LawRef::Internal),
            ]
        );
        assert_eq!(m[1].path.article.as_deref(), Some("9"));
        assert_eq!(m[1].path.para.as_deref(), Some("3"));
        assert_eq!(m[3].path.article.as_deref(), Some("2"));
        assert_eq!(m[3].path.qualifier.as_deref(), Some("각 호 외의 부분"));
    }

    #[test]
    fn alias_before_definition_and_double_definition() {
        let f = vec![
            frag("시행규칙 제4조에 따른다", "1", Some("0")),
            frag(
                "「주차장법 시행규칙」(이하 \"시행규칙\"이라 한다) 제1조의2",
                "2",
                Some("1"),
            ),
            frag("「주차장법」(이하 \"법\"이라 한다) 제3조", "3", Some("1")),
            frag(
                "「도로교통법」(이하 “법”이라 한다) 제2조제22호",
                "3",
                Some("2"),
            ),
            frag("법 제5조와 시행규칙 제6조", "4", Some("0")),
        ];
        let defs = find_alias_defs(&f);
        assert_eq!(defs.len(), 3);
        let m = extract(&f, &defs);
        assert_eq!(m.len(), 6);
        assert_eq!(m[0].law, LawRef::Alias("시행규칙".into()));
        assert_eq!(
            resolve_alias("시행규칙", (m[0].frag, m[0].start), &defs),
            Err(("unknown_law_name", Some("alias_defined_later")))
        );
        assert_eq!(m[1].path.article.as_deref(), Some("1_2"));
        assert_eq!(m[3].path.para.as_deref(), Some("0"));
        assert_eq!(m[3].path.item.as_deref(), Some("22"));
        assert_eq!(m[4].law, LawRef::Alias("법".into()));
        assert_eq!(
            resolve_alias("법", (m[4].frag, m[4].start), &defs),
            Err(("ambiguous_alias", None))
        );
        assert_eq!(
            m[5].law,
            LawRef::Alias("시행규칙".into()),
            "「와」 뒤라도 새 줄임말이면 그 줄임말이다"
        );
        assert_eq!(
            resolve_alias("시행규칙", (m[5].frag, m[5].start), &defs),
            Ok("주차장법 시행규칙".into())
        );
    }

    #[test]
    fn same_law_forms_and_skips() {
        let f = vec![frag(
            "「주차장법」, 같은 법 시행령 제6조 및 같은 영 제7조, 별지 제1호 서식, 조례 제1579호, 제1장, 제8조의2제1항제2호가목",
            "5",
            Some("1"),
        )];
        let m = extract(&f, &find_alias_defs(&f));
        let ev: Vec<&str> = m.iter().map(|m| m.evidence.as_str()).collect();
        assert_eq!(
            ev,
            vec![
                "같은 법 시행령 제6조",
                "같은 영 제7조",
                "제8조의2제1항제2호가목"
            ]
        );
        assert_eq!(m[0].law, LawRef::Named("주차장법 시행령".into()));
        assert_eq!(m[1].law, LawRef::Named("주차장법 시행령".into()));
        assert_eq!(m[2].law, LawRef::Internal);
        assert_eq!(m[2].path.sub.as_deref(), Some("1"));
        assert_eq!(m[2].path.sub_label.as_deref(), Some("가목"));
    }

    #[test]
    fn other_ordinance_and_unknown_same() {
        let f = vec![frag(
            "같은 법 제3조와 「서울특별시 광진구 주차장 설치 및 관리 조례」 제5조",
            "1",
            Some("0"),
        )];
        let m = extract(&f, &find_alias_defs(&f));
        assert_eq!(m[0].law, LawRef::Unknown("같은 법".into()));
        assert_eq!(
            m[1].law,
            LawRef::Ordinance("서울특별시 광진구 주차장 설치 및 관리 조례".into())
        );
        assert!(is_ordinance_name("광명시 공유재산 관리 규칙"));
        assert!(!is_ordinance_name("건축물의 설비기준 등에 관한 규칙"));
        assert_eq!(law_kind("주차장법 시행규칙"), "rule");
        assert_eq!(law_kind("주차장법 시행령"), "decree");
        assert_eq!(law_kind("국토의 계획 및 이용에 관한 법률"), "act");
    }

    #[test]
    fn n5_short_link_fragment_context_preserves_surrounding_clause() {
        let f1 = vec![frag(
            "법 제12조제1항 및 제6항에 따라 설치하는 노외주차장에 대해서는 다음 각 호의 사항을 검토하여야 한다.",
            "15",
            Some("3"),
        )];
        let m1 = extract(&f1, &find_alias_defs(&f1));
        assert_eq!(m1.len(), 2);
        assert_eq!(m1[1].evidence, "제6항");
        assert!(m1[1].evidence_context.contains("법 제12조제1항 및 제6항"));
        assert!(f1[0].text.contains(&m1[1].evidence_context));
        assert!(m1[1].evidence_context.chars().count() >= 20);

        let f2 = vec![frag(
            "영 제42조의3제2항제13호 및 제14호에 따른 기반시설이 취약한 지역은 다음 각 호의 지역을 말한다.",
            "10",
            Some("1"),
        )];
        let m2 = extract(&f2, &find_alias_defs(&f2));
        assert_eq!(m2.len(), 2);
        assert_eq!(m2[1].evidence, "제14호");
        assert!(
            m2[1]
                .evidence_context
                .contains("영 제42조의3제2항제13호 및 제14호")
        );
        assert!(f2[0].text.contains(&m2[1].evidence_context));
    }

    #[test]
    fn n5_malformed_gangnam_citation_reveals_full_typo() {
        let clause = "「지방세징수법」(이하 “법”이라 한다) 제7조제2조제3항에 따른 사업의 정지 또는 허가 등의 취소를 요구할 수 있는 체납액은 3회 이상 체납하고 100만원 이상인 경우로 한다.";
        let f = vec![frag(clause, "2", Some("0"))];
        let defs = find_alias_defs(&f);
        let m = extract(&f, &defs);
        let sliced = m
            .iter()
            .find(|x| x.evidence == "제2조제3항")
            .expect("carried 제2조제3항 mention");
        assert!(sliced.evidence_context.contains("제7조제2조제3항"));
        assert!(sliced.evidence_context.contains("지방세징수법"));
        assert!(clause.contains(&sliced.evidence_context));
    }

    #[test]
    fn prop_evidence_context_utf8_verbatim_and_min_context() {
        let mut state: u64 = 0x4E35_C0DE_2026;
        let mut next_u64 = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let prefixes = [
            "① 시장은 법 제12조제1항 및 ",
            "② 구청장은 영 제42조의3제2항제13호 및 ",
            "③ 「지방세징수법」(이하 “법”이라 한다) 제7조",
            "④ 군수는 시행규칙 제52조의3과 ",
        ];
        let targets = ["제6항", "제2호", "제14호", "제2조제3항"];
        let suffixes = [
            "에 따라 노외주차장을 설치하여야 한다.",
            "에 따른 수수료를 지급할 수 있다. 다만, 예외로 정한다.",
            "에 해당하는 경우 위원회의 심의를 거쳐야 한다. 이 경우 30일 이내에 통보한다.",
        ];
        let filler = "가나다라마바사 아자차카타파하 지방자치단체 조례 위임 범위 검토 조항 문맥 확인 문장이다. ";

        for _ in 0..500 {
            let p = prefixes[(next_u64() as usize) % prefixes.len()];
            let t = targets[(next_u64() as usize) % targets.len()];
            let s = suffixes[(next_u64() as usize) % suffixes.len()];
            let lead_rep = (next_u64() as usize) % 6;
            let tail_rep = (next_u64() as usize) % 6;
            let mut full = String::new();
            for _ in 0..lead_rep {
                full.push_str(filler);
            }
            let start = full.len() + p.len();
            full.push_str(p);
            full.push_str(t);
            let end = full.len();
            full.push_str(s);
            for _ in 0..tail_rep {
                full.push_str(filler);
            }

            let ctx = evidence_context(&full, start, end);
            assert!(
                full.contains(&ctx),
                "context must be verbatim substring of source"
            );
            assert!(
                ctx.contains(t),
                "context must contain matched target {t:?}: got {ctx:?}"
            );
            assert!(
                ctx.chars().count() >= 16,
                "short fragment must gain surrounding context: got {ctx:?}"
            );

            // Arbitrary mid-UTF-8 offsets must never panic.
            let mid_s = start.saturating_add(1).min(full.len());
            let mid_e = end.saturating_sub(1).max(mid_s).min(full.len());
            let _ = evidence_context(&full, mid_s, mid_e);
        }

        // Positive control: bare fragment with no surrounding text returns exact bare text.
        assert_eq!(evidence_context("제6항", 0, "제6항".len()), "제6항");
    }
}
