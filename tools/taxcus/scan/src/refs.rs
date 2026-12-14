//! 본문 한 줄에서 「제N조(의M)」(제N항)(제N호) 인용을 찾고, 앞말로 어느 법령을 가리키는지 정한다.
//! 앞말을 알아보지 못하면 같은 파일로 두지 않고 `Unresolved`로 센다.

use crate::doc::Num;
use crate::util::{is_word_start_before, Pat};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Level {
    Act,
    Decree,
    Rule,
}

impl Level {
    pub fn code(self) -> &'static str {
        match self {
            Level::Act => "act",
            Level::Decree => "decree",
            Level::Rule => "rule",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Same,
    Act,
    Decree,
    Named(String),
    Unresolved(&'static str),
}

#[derive(Clone, Debug)]
pub struct Cite {
    pub start: usize,
    pub end: usize,
    pub scope: Scope,
    pub art: Option<Num>,
    pub para: Option<u32>,
    pub item: Option<Num>,
    /// explicit · chained · same-law · same-jo · same-hang · bare · bare-hang · treaty · other
    pub anchor: &'static str,
    /// 「제A조부터 제B조까지」의 B에 A를 적는다.
    pub range_from: Option<Num>,
    /// 이 인용이 본문에서 `제N조` 또는 `같은 조`처럼 조를 직접 적었는지(bare-hang은 false).
    pub has_explicit_art: bool,
    /// 인용 바로 뒤가 `…에서`로 이어지는 정의·주어 절인지(`법 제109조제1항제1호에서 "…"이란`).
    pub is_subject_eseo: bool,
}

const INSTRUMENT_ENDINGS: [&str; 14] = [
    "법",
    "령",
    "규칙",
    "협정",
    "조약",
    "규정",
    "부칙",
    "협약",
    "고시",
    "훈령",
    "조례",
    "지침",
    "률",
    "의정서",
];

fn is_hangul(c: char) -> bool {
    ('가'..='힣').contains(&c)
}

/// 끝에 붙은 한글 덩어리.
fn last_token(b: &str) -> &str {
    let start = b
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_hangul(*c))
        .last()
        .map(|(i, _)| i)
        .unwrap_or(b.len());
    &b[start..]
}

/// 끝의 `( … )` 하나를 떼어 낸다(`「관세법」(이하 "법"이라 한다)`).
fn strip_trailing_paren(b: &str) -> &str {
    if !b.ends_with(')') {
        return b;
    }
    let mut depth = 0i32;
    for (i, c) in b.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    return &b[..i];
                }
            }
            _ => {}
        }
    }
    b
}

/// 끝의 `( … )` 안쪽 글자만 꺼낸다.
fn trailing_paren_inner(b: &str) -> Option<&str> {
    if !b.ends_with(')') {
        return None;
    }
    let mut depth = 0i32;
    for (i, c) in b.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&b[i + 1..b.len() - 1]);
                }
            }
            _ => {}
        }
    }
    None
}

/// `s` 안에서 가장 뒤의 「…」가 법령 이름처럼 끝나면 그 이름과 닫는 낫표의 바이트 자리.
/// 조 번호 없이 적힌 이름(「관세법」에 따라)도 잡는다.
fn last_named(s: &str) -> Option<(usize, String)> {
    let close = s.rfind('」')?;
    let open = s[..close].rfind('「')?;
    let name = s[open + '「'.len_utf8()..close].trim();
    if INSTRUMENT_ENDINGS.iter().any(|e| name.ends_with(e)) {
        Some((close, name.to_string()))
    } else {
        None
    }
}

/// `「X법 시행령」`/`「X법 시행규칙」`에서 상위 법률 이름 `X법`을 뽑는다.
fn derive_act_name(name: &str) -> String {
    for suf in [" 시행령", " 시행규칙", "시행령", "시행규칙"] {
        if let Some(base) = name.strip_suffix(suf) {
            let b = base.trim();
            if !b.is_empty() {
                return b.to_string();
            }
        }
    }
    name.to_string()
}

fn derive_decree_name(name: &str) -> String {
    if name.ends_with("시행령") || name.ends_with('령') {
        return name.to_string();
    }
    format!("{} 시행령", derive_act_name(name))
}

fn derive_rule_name(name: &str) -> String {
    if name.ends_with("시행규칙") || name.ends_with("규칙") {
        return name.to_string();
    }
    format!("{} 시행규칙", derive_act_name(name))
}

fn ends_with_word<'a>(b: &'a str, word: &str) -> Option<&'a str> {
    let head = b.strip_suffix(word)?;
    is_word_start_before(head).then_some(head)
}

fn resolve_same_statute(
    head: &str,
    prior: &[Cite],
    visible_idxs: &[usize],
    level: Level,
    allow_decree: bool,
    want_same_level: Option<Level>,
) -> Option<Scope> {
    let matches_cite = |c: &Cite| {
        (c.anchor == "explicit" || c.anchor == "same-law")
            && match &c.scope {
                Scope::Named(_) | Scope::Act => true,
                Scope::Decree => allow_decree,
                Scope::Same => want_same_level == Some(level),
                Scope::Unresolved("종전·개정전 법령 인용") => true,
                _ => false,
            }
    };
    // 1순위: 현재 열린 괄호 스코프에서 보이는 선행 인용(닫힌 괄호 안 외부법 유출 방지).
    let vis_hit = visible_idxs
        .iter()
        .rev()
        .map(|&idx| &prior[idx])
        .find(|c| matches_cite(c));
    // 2순위: 가시 스코프에 없을 때만 전체 선행 인용 및 `head`의 `「…」` 이름 사용.
    let named = last_named(head);
    if let Some(c) = vis_hit {
        // 조 번호 없이 `「…」`만 적힌 앞말이 같은 스코프 밖/뒤에 더 가까이 있으면 우선.
        if let Some((pos, name)) = named {
            if pos > c.start && !head[pos..].contains(')') {
                return Some(Scope::Named(name));
            }
        }
        return Some(c.scope.clone());
    }
    let any_hit = prior.iter().rev().find(|c| matches_cite(c));
    match (named, any_hit) {
        (Some((pos, name)), Some(c)) if pos > c.start => Some(Scope::Named(name)),
        (_, Some(c)) => Some(c.scope.clone()),
        (Some((_, name)), None) => Some(Scope::Named(name)),
        (None, None) => None,
    }
}

fn prefix_scope(
    p: &Pat,
    before: &str,
    level: Level,
    prior: &[Cite],
    visible_idxs: &[usize],
) -> (Scope, &'static str) {
    let b = strip_trailing_paren(before.trim_end()).trim_end();
    if p.annex_prefix.is_match(b) {
        return (Scope::Unresolved("협정·조약 조문"), "treaty");
    }
    if p.byeolpyo_prefix.is_match(b) {
        return (Scope::Unresolved("별표·관세율표 인용"), "other");
    }
    if let Some(stripped) = b.strip_suffix('」') {
        return match stripped.rfind('「') {
            Some(pos) => (
                Scope::Named(stripped[pos + '「'.len_utf8()..].trim().to_string()),
                "explicit",
            ),
            None => (Scope::Unresolved("낫표 짝 없음"), "explicit"),
        };
    }
    if let Some(head) = ends_with_word(b, "같은 법 시행령")
        .or_else(|| ends_with_word(b, "같은법 시행령"))
        .or_else(|| ends_with_word(b, "동법 시행령"))
    {
        return match resolve_same_statute(head, prior, visible_idxs, level, true, Some(Level::Act))
        {
            Some(Scope::Named(n)) => (Scope::Named(derive_decree_name(&n)), "same-law"),
            Some(Scope::Unresolved(r)) => (Scope::Unresolved(r), "same-law"),
            Some(Scope::Act) | Some(Scope::Decree) | Some(Scope::Same) => (
                if level == Level::Decree {
                    Scope::Same
                } else {
                    Scope::Decree
                },
                "same-law",
            ),
            _ => (Scope::Unresolved("같은 법 시행령 앞 인용 없음"), "same-law"),
        };
    }
    if let Some(head) = ends_with_word(b, "같은 법 시행규칙")
        .or_else(|| ends_with_word(b, "같은법 시행규칙"))
        .or_else(|| ends_with_word(b, "동법 시행규칙"))
    {
        return match resolve_same_statute(head, prior, visible_idxs, level, true, Some(Level::Act))
        {
            Some(Scope::Named(n)) => (Scope::Named(derive_rule_name(&n)), "same-law"),
            Some(Scope::Unresolved(r)) => (Scope::Unresolved(r), "same-law"),
            Some(Scope::Act) | Some(Scope::Decree) | Some(Scope::Same) if level == Level::Rule => {
                (Scope::Same, "same-law")
            }
            _ => (
                Scope::Unresolved("같은 법 시행규칙 앞 인용 없음"),
                "same-law",
            ),
        };
    }
    if let Some(head) = ends_with_word(b, "같은 법")
        .or_else(|| ends_with_word(b, "같은법"))
        .or_else(|| ends_with_word(b, "동법"))
    {
        // 「같은 법」은 시행령(`Scope::Decree`)을 건너뛰고 가장 가까운 법률을 가리킨다.
        // 직전 이름이 `「X법 시행령」`/`「X법 시행규칙」`이면 상위 법률 `X법`을 도출한다.
        return match resolve_same_statute(head, prior, visible_idxs, level, false, Some(Level::Act))
        {
            Some(Scope::Named(n)) => (Scope::Named(derive_act_name(&n)), "same-law"),
            Some(Scope::Unresolved(r)) => (Scope::Unresolved(r), "same-law"),
            Some(Scope::Act) | Some(Scope::Same) => (
                if level == Level::Act {
                    Scope::Same
                } else {
                    Scope::Act
                },
                "same-law",
            ),
            _ => (Scope::Unresolved("같은 법 앞 인용 없음"), "same-law"),
        };
    }
    if let Some(head) = ends_with_word(b, "같은 영").or_else(|| ends_with_word(b, "같은영")) {
        return match resolve_same_statute(
            head,
            prior,
            visible_idxs,
            level,
            true,
            Some(Level::Decree),
        ) {
            Some(Scope::Named(n)) => (Scope::Named(derive_decree_name(&n)), "same-law"),
            Some(Scope::Unresolved(r)) => (Scope::Unresolved(r), "same-law"),
            Some(Scope::Decree) | Some(Scope::Act) | Some(Scope::Same) => (
                match level {
                    Level::Decree => Scope::Same,
                    Level::Rule => Scope::Decree,
                    Level::Act => Scope::Unresolved("법률 안의 같은 영"),
                },
                "same-law",
            ),
            _ => (Scope::Unresolved("같은 영 앞 인용 없음"), "same-law"),
        };
    }
    if let Some(head) = ends_with_word(b, "같은 규칙").or_else(|| ends_with_word(b, "같은규칙"))
    {
        return match resolve_same_statute(head, prior, visible_idxs, level, true, Some(Level::Rule))
        {
            Some(Scope::Named(n)) => (Scope::Named(derive_rule_name(&n)), "same-law"),
            Some(Scope::Unresolved(r)) => (Scope::Unresolved(r), "same-law"),
            Some(Scope::Same) if level == Level::Rule => (Scope::Same, "same-law"),
            _ => (Scope::Unresolved("같은 규칙 앞 인용 없음"), "same-law"),
        };
    }
    if ends_with_word(b, "같은").is_some() {
        return (Scope::Unresolved("같은 뒤 법령 종류 누락"), "same-law");
    }
    if ends_with_word(b, "이 법").is_some() {
        let s = if level == Level::Act {
            Scope::Same
        } else {
            Scope::Act
        };
        return (s, "explicit");
    }
    if ends_with_word(b, "이 영").is_some() || ends_with_word(b, "이 규칙").is_some() {
        return (Scope::Same, "explicit");
    }
    let tok = last_token(b);
    let before_tok = b[..b.len() - tok.len()].trim_end();
    if tok == "법" {
        if ends_with_word(before_tok, "구").is_some()
            || ends_with_word(before_tok, "다른").is_some()
            || ends_with_word(before_tok, "해당").is_some()
        {
            return (Scope::Unresolved("다른 법령 이름"), "other");
        }
        let s = if level == Level::Act {
            Scope::Same
        } else {
            Scope::Act
        };
        return (s, "explicit");
    }
    if tok == "영" {
        if ends_with_word(before_tok, "구").is_some()
            || ends_with_word(before_tok, "다른").is_some()
            || ends_with_word(before_tok, "해당").is_some()
        {
            return (Scope::Unresolved("다른 법령 이름"), "other");
        }
        let s = match level {
            Level::Rule => Scope::Decree,
            Level::Decree => Scope::Same,
            Level::Act => Scope::Unresolved("법률 안의 영"),
        };
        return (s, "explicit");
    }
    if !tok.is_empty() && INSTRUMENT_ENDINGS.iter().any(|e| tok.ends_with(e)) {
        return (Scope::Unresolved("다른 법령 이름"), "other");
    }
    (Scope::Same, "bare")
}

/// 줄 안에서 ASCII `"`와 둥근 따옴표 `“`/`”`를 분리해 인용이 따옴표 안인지 본다.
/// 짝이 맞지 않는 오기 줄은 줄 전체를 오염시키지 않도록 무시한다.
fn is_in_quotes(text: &str, byte_pos: usize) -> bool {
    if text.matches('"').count().is_multiple_of(2)
        && !text[..byte_pos].matches('"').count().is_multiple_of(2)
    {
        return true;
    }
    if text.matches('“').count() == text.matches('”').count() {
        let mut depth = 0i32;
        for ch in text[..byte_pos].chars() {
            match ch {
                '“' => depth += 1,
                '”' => depth = (depth - 1).max(0),
                _ => {}
            }
        }
        if depth > 0 {
            return true;
        }
    }
    false
}

fn has_hist_phrase(s: &str) -> bool {
    [
        "개정되기 전",
        "폐지되기 전",
        "삭제되기 전",
        "개정 전의",
        "폐지 전의",
        "삭제 전의",
        "개정 전 ",
        "폐지 전 ",
        "삭제 전 ",
    ]
    .iter()
    .any(|kw| s.contains(kw))
}

fn has_hist_paren(inner: &str) -> bool {
    if has_hist_phrase(inner) {
        return true;
    }
    let has_statute_no = ["법률 제", "대통령령 제", "총리령 제", "부령 제"]
        .iter()
        .any(|k| inner.contains(k));
    has_statute_no
        && (inner.contains("개정된 것") || inner.contains("폐지된 것") || inner.contains("종전의"))
}

/// 인용 바로 앞 구절(문장·절 경계 안)이나 바로 뒤 괄호 안에 개정 전/폐지 전/종전의 한정이 있는지 본다.
fn is_historical_cite(text: &str, start: usize, end: usize) -> bool {
    let before = &text[..start];
    // 가장 가까운 앞 절 경계 뒤쪽만 본다(다른 절로 번지지 않게).
    let local_before = {
        let mut cut = 0usize;
        for sep in [
            ".",
            ";",
            ",",
            "및",
            "또는",
            "하고",
            "하며",
            "하여",
            "따른",
            "따라",
            "불구하고",
            "제외한다",
            "포함한다",
            "경우",
            "때는",
            "때에는",
        ] {
            if let Some(pos) = before.rfind(sep) {
                cut = cut.max(pos + sep.len());
            }
        }
        &before[cut..]
    };
    if local_before.chars().count() <= 120 {
        let trimmed = local_before.trim_end();
        if let Some(inner) = trailing_paren_inner(trimmed) {
            if has_hist_paren(inner) {
                return true;
            }
        }
        if has_hist_phrase(trimmed) {
            return true;
        }
        // `종전의`는 법령명·조문 인용을 직접 수식할 때만 인정(`종전의 세율을 적용받은 자는 제99조` 제외).
        let lb = strip_trailing_paren(trimmed).trim();
        for kw in ["종전의", "종전"] {
            if let Some(pos) = lb.rfind(kw) {
                let prev_ok = pos == 0 || !lb[..pos].chars().next_back().is_some_and(is_hangul);
                let after_kw = &lb[pos + kw.len()..];
                let next_ok = after_kw.is_empty()
                    || after_kw.starts_with(char::is_whitespace)
                    || after_kw.starts_with('「');
                if prev_ok && next_ok {
                    let r = after_kw.trim();
                    if r.is_empty()
                        || r == "법"
                        || r == "영"
                        || r == "규칙"
                        || r == "같은 법"
                        || r == "같은 영"
                        || r == "같은 규칙"
                        || (r.starts_with('「') && r.ends_with('」'))
                    {
                        return true;
                    }
                }
            }
        }
    }
    // 바로 뒤 30글자 안의 첫 번째 괄호 `(...)`에 `개정되기 전`/`폐지되기 전` 등이 있는 경우.
    let after = &text[end..];
    let head: String = after.chars().take(30).collect();
    for stop in ['.', ';', ','] {
        if let Some(p) = head.find(stop) {
            if head[..p].find('(').is_none() {
                return false;
            }
        }
    }
    if let Some(open_rel) = head.find('(') {
        let rest = &after[open_rel..];
        let mut depth = 0i32;
        for (i, ch) in rest.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        let inner = &rest[1..i];
                        return has_hist_paren(inner);
                    }
                }
                _ => {}
            }
        }
    }
    false
}

/// `「외부법」 제A조에 따라/따른 <구> 및 제B조에 따라/따른`처럼 동일 외부 법령을 병렬로 이어 받는 bare 조문을 잇는다.
fn parallel_ext_chain(
    text: &str,
    start: usize,
    end: usize,
    prior: &[Cite],
    visible_idxs: &[usize],
) -> Option<Scope> {
    let starts_with_tara = |s: &str| {
        [
            "에 따른",
            "에 따라",
            "의 규정에 따른",
            "의 규정에 따라",
            "의 규정에 의한",
        ]
        .iter()
        .any(|p| s.starts_with(p))
    };
    if !starts_with_tara(text[end..].trim_start()) {
        return None;
    }
    let pr = visible_idxs
        .iter()
        .rev()
        .map(|&idx| &prior[idx])
        .find(|c| c.end <= start)?;
    if !matches!(pr.scope, Scope::Named(_)) {
        return None;
    }
    let gap = &text[pr.end..start];
    if gap.chars().count() > 60 {
        return None;
    }
    if gap
        .chars()
        .any(|ch| matches!(ch, '.' | ';' | ':' | '「' | '」' | '(' | ')'))
    {
        return None;
    }
    if gap.contains("이 법")
        || gap.contains("이 영")
        || gap.contains("이 규칙")
        || gap.contains("거나")
        || gap.contains("하며")
        || gap.contains("하고")
    {
        return None;
    }
    let gt = gap.trim_start();
    if !starts_with_tara(gt) {
        return None;
    }
    let ge = gap.trim_end();
    if !ge.ends_with(" 및") {
        return None;
    }
    Some(pr.scope.clone())
}

/// `「외부법」 … 규정을 준용한다. 이 경우 제10조의2중 "…"은 "…"로 본다` 치환 절의 bare 조문을 가려낸다.
fn is_junyong_substitution(text: &str, start: usize, end: usize, prior: &[Cite]) -> bool {
    let before = &text[..start];
    let Some(jy) = before.rfind("준용한다.") else {
        return false;
    };
    if !before[jy..].contains("이 경우") {
        return false;
    }
    // 가장 가까운 `준용한다.` 문장의 시작부터 `jy` 사이에 외부 법령 인용이 있어야 한다.
    let sent_start = before[..jy].rfind('.').map(|pos| pos + 1).unwrap_or(0);
    let has_ext = prior.iter().any(|c| {
        c.start >= sent_start
            && c.end <= jy
            && matches!(c.scope, Scope::Named(_) | Scope::Unresolved(_))
    });
    if !has_ext {
        return false;
    }
    let after = text[end..].trim_start();
    after.starts_with("중") || after.starts_with("의 규정에 의하여 준용되는")
}

/// 인용 뒤가 짧은 수식어(`본문`, `단서`, `각 호 외의 부분` 등)를 거쳐 `에서`로 이어지는지 본다.
fn followed_by_eseo(after: &str) -> bool {
    let mut s = after.trim_start();
    for _ in 0..3 {
        let mut moved = false;
        for q in [
            "각 호 외의 부분",
            "각 목 외의 부분",
            "외의 부분",
            "본문",
            "단서",
            "전단",
            "후단",
            "각 호",
            "각 목",
        ] {
            if let Some(rest) = s.strip_prefix(q) {
                s = rest.trim_start();
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    s.starts_with("에서")
}

/// `text`는 꼬리표를 지운 본문 한 줄. `cur_art`는 그 줄이 든 조.
pub fn extract(p: &Pat, text: &str, level: Level, cur_art: Option<Num>) -> Vec<Cite> {
    let mut out: Vec<Cite> = Vec::new();
    // 괄호·대괄호 어휘 스코프 스택: 닫힌 괄호 안의 인용이 바깥이나 형제 괄호의 `같은 조/항`으로 새지 않게 한다.
    let mut scope_stack: Vec<Vec<usize>> = vec![Vec::new()];
    let mut scan_pos = 0usize;

    for c in p.cite.captures_iter(text) {
        let Some(m) = c.get(0) else {
            continue;
        };
        let head = c.get(1).map(|x| x.as_str()).unwrap_or("");
        let short_same = head.starts_with('동');
        // 「협동조합」「공동항만」처럼 앞 글자가 한글이면 「동조」「동항」이 아니다.
        if short_same && text[..m.start()].chars().next_back().is_some_and(is_hangul) {
            continue;
        }
        // `제1항목`처럼 일반 명사의 일부로 걸린 `제N항`은 인용이 아니다.
        if m.as_str().ends_with('항') && text[m.end()..].starts_with('목') {
            continue;
        }
        // scan_pos..m.start() 사이의 괄호 열림/닫힘을 스택에 반영한다.
        for ch in text[scan_pos..m.start()].chars() {
            match ch {
                '(' | '[' => scope_stack.push(Vec::new()),
                ')' | ']' if scope_stack.len() > 1 => {
                    scope_stack.pop();
                }
                _ => {}
            }
        }
        scan_pos = m.start();

        let num = |i: usize| c.get(i).and_then(|x| x.as_str().parse::<u32>().ok());
        let hang = num(5);
        let ho = num(6).map(|h| Num::new(h, num(7).unwrap_or(0)));
        let allow_eseo = text[m.end()..].trim_start().starts_with("까지");
        let is_subject = followed_by_eseo(&text[m.end()..]);

        let find_chain = |is_sub_article: bool| -> Option<Cite> {
            out.iter()
                .rev()
                .take(8)
                .find(|pr| {
                    if pr.end > m.start() {
                        return false;
                    }
                    let allow_open = is_sub_article
                        || matches!(pr.scope, Scope::Named(_) | Scope::Unresolved(_));
                    gap_is_chain(p, &text[pr.end..m.start()], allow_eseo, allow_open)
                })
                .cloned()
        };

        let mut cite = Cite {
            start: m.start(),
            end: m.end(),
            scope: Scope::Same,
            art: None,
            para: None,
            item: ho,
            anchor: "bare",
            range_from: None,
            has_explicit_art: false,
            is_subject_eseo: is_subject,
        };

        if head.contains('.') {
            // 조약·협정의 소수점 조문(예: 제2.11조제5항, 제4.3조제3항).
            cite.scope = Scope::Unresolved("협정·조약 조문");
            cite.anchor = "treaty";
            cite.para = hang;
        } else if head.starts_with("같은") || short_same {
            let is_jo = head.ends_with('조');
            cite.anchor = if is_jo { "same-jo" } else { "same-hang" };
            cite.has_explicit_art = is_jo;
            let visible = || {
                scope_stack
                    .iter()
                    .rev()
                    .flat_map(|frame| frame.iter().rev())
                    .map(|&idx| &out[idx])
            };
            let picked = if is_jo {
                // `같은 조`는 bare-hang(`제2항`)이 아닌 실제 조가 명시된 앞 인용만 가리킨다.
                visible().find(|pr| pr.art.is_some() && pr.has_explicit_art)
            } else {
                // `법 제109조제1항제1호에서 "..."이란 「조특령」 제21조제2항을 말하고, 같은 항 제2호에서` 꼴 처리.
                let latest = visible().find(|pr| pr.art.is_some());
                let def_parallel = is_subject
                    && latest.is_some_and(|pr| {
                        let between = &text[pr.end..m.start()];
                        between.contains("말하고") || between.contains("말하며")
                    });
                if def_parallel {
                    visible()
                        .find(|pr| pr.art.is_some() && pr.para.is_some() && pr.is_subject_eseo)
                        .or(latest)
                } else {
                    latest
                }
            };
            match picked {
                Some(pr) => {
                    cite.scope = pr.scope.clone();
                    cite.art = pr.art;
                    if is_jo {
                        cite.para = hang;
                    } else if pr.para.is_some() {
                        cite.para = pr.para;
                    } else {
                        cite.scope = Scope::Unresolved("같은 항 앞 인용에 항 없음");
                    }
                }
                None => {
                    cite.scope = Scope::Unresolved(if is_jo {
                        "같은 조 앞 인용 없음"
                    } else {
                        "같은 항 앞 인용 없음"
                    });
                }
            }
        } else if let Some(jo) = num(2) {
            cite.art = Some(Num::new(jo, num(3).unwrap_or(0)));
            cite.para = hang;
            cite.has_explicit_art = true;
            match find_chain(false) {
                Some(pr) => {
                    cite.scope = pr.scope.clone();
                    cite.anchor = "chained";
                    let g = text[pr.end..m.start()].trim();
                    if g == "부터" || (g == "에서" && allow_eseo) || g == "내지" {
                        cite.range_from = pr.art;
                    }
                }
                None => {
                    let visible_idxs: Vec<usize> = scope_stack
                        .iter()
                        .flat_map(|frame| frame.iter().copied())
                        .collect();
                    let (scope, anchor) =
                        prefix_scope(p, &text[..m.start()], level, &out, &visible_idxs);
                    // `「외부법」 … 규정을 준용한다. 이 경우 제10조의2중 "…"은 "…"로 본다` 치환 절 처리.
                    let junyong_ext =
                        anchor == "bare" && is_junyong_substitution(text, m.start(), m.end(), &out);
                    if junyong_ext {
                        cite.scope = Scope::Unresolved("준용 법령 치환 절");
                        cite.anchor = "other";
                    } else if anchor == "bare" {
                        if let Some(ext_scope) =
                            parallel_ext_chain(text, m.start(), m.end(), &out, &visible_idxs)
                        {
                            cite.scope = ext_scope;
                            cite.anchor = "chained";
                        } else {
                            cite.scope = scope;
                            cite.anchor = anchor;
                        }
                    } else {
                        cite.scope = scope;
                        cite.anchor = anchor;
                    }
                }
            }
        } else if let Some(bh) = num(4) {
            cite.para = Some(bh);
            if let Some(pr) = find_chain(true) {
                cite.scope = pr.scope.clone();
                cite.art = pr.art;
                cite.anchor = "chained";
            } else if let Some(bc) = p.bare_law_art_prefix.captures(&text[..m.start()]) {
                // `법 68조제6항`, `영 114조의2제4항`처럼 `제`가 빠진 상위법 인용.
                let kind = bc.get(1).map(|x| x.as_str()).unwrap_or("");
                let jo = bc
                    .get(2)
                    .and_then(|x| x.as_str().parse::<u32>().ok())
                    .unwrap_or(0);
                let sub = bc
                    .get(3)
                    .and_then(|x| x.as_str().parse::<u32>().ok())
                    .unwrap_or(0);
                cite.art = Some(Num::new(jo, sub));
                cite.has_explicit_art = true;
                cite.anchor = "explicit";
                cite.scope = match (kind, level) {
                    ("법", Level::Act) => Scope::Same,
                    ("법", _) => Scope::Act,
                    ("영", Level::Rule) => Scope::Decree,
                    ("영", Level::Decree) => Scope::Same,
                    _ => Scope::Unresolved("법률 안의 영"),
                };
            } else if p.typo_art_prefix.is_match(&text[..m.start()]) {
                // `영 제21조2제1항`, `영 제99의11제4항` 같은 조 번호 오기 뒤 항은 현재 조로 귀속하지 않는다.
                cite.scope = Scope::Unresolved("조 번호 오기");
                cite.anchor = "other";
            } else {
                cite.art = cur_art;
                cite.anchor = "bare-hang";
            }
        }

        if is_in_quotes(text, m.start()) {
            cite.scope = Scope::Unresolved("따옴표 안 인용");
            cite.anchor = "quoted";
        } else if !matches!(cite.scope, Scope::Unresolved(_))
            && is_historical_cite(text, m.start(), m.end())
        {
            cite.scope = Scope::Unresolved("종전·개정전 법령 인용");
        }
        if cite.art.is_none() && !matches!(cite.scope, Scope::Unresolved(_)) {
            cite.scope = Scope::Unresolved("조 없음");
        }
        let idx = out.len();
        // 따옴표로 제외한 인용(`"제2조"`)은 후속 `같은 조/항`·`같은 법`의 선행 대상으로 삼지 않는다.
        if cite.anchor != "quoted" {
            if let Some(top) = scope_stack.last_mut() {
                top.push(idx);
            }
        }
        out.push(cite);
    }
    out
}

/// 두 인용 사이 글에서 괄호(`(...)`/`[...]`) 덩어리를 떼고 잇는 말(및·또는·부터 …)만 남는지 본다.
fn gap_is_chain(p: &Pat, gap: &str, allow_eseo: bool, allow_open_paren: bool) -> bool {
    let mut kept = String::new();
    let mut tail = String::new();
    let mut stack: Vec<u8> = Vec::new();
    for ch in gap.chars() {
        match ch {
            '(' => {
                stack.push(b'(');
                if stack.len() == 1 {
                    tail.clear();
                }
            }
            '[' => {
                stack.push(b'[');
                if stack.len() == 1 {
                    tail.clear();
                }
            }
            ')' => {
                // `가목2), 제5조`처럼 한국 법령 세목 번호 `2)`의 닫는 괄호는 괄호 짝 오류로 끊지 않는다.
                if stack.is_empty() && kept.chars().next_back().is_some_and(|c| c.is_ascii_digit())
                {
                    kept.push(')');
                } else if stack.pop() != Some(b'(') {
                    return false;
                }
            }
            ']' => {
                if stack.pop() != Some(b'[') {
                    return false;
                }
            }
            _ if stack.is_empty() => kept.push(ch),
            _ if stack.len() == 1 => tail.push(ch),
            _ => {}
        }
    }
    if stack.len() > 1 {
        return false;
    }
    if stack.len() == 1 && (!allow_open_paren || !tail.trim().is_empty()) {
        return false;
    }
    if p.chain_gap.is_match(&kept) {
        return true;
    }
    allow_eseo && kept.trim() == "에서"
}
