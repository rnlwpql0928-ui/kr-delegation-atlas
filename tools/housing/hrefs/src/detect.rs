//! 검사기: 인용 대상 확인(D1·D2), 괄호 숫자 말바꿈(D4), 부처 이름(D5), 지난 날짜(D6).

use std::collections::BTreeSet;

use crate::doc::Doc;
use crate::scan::{ends_with, is_hangul, starts_with, RefLoc};

pub enum Check {
    Ok,
    Missing(&'static str),
    Deleted(&'static str),
}

/// 인용이 가리키는 조(항·호)가 대상 파일 본칙에 있는지, 삭제됐는지 본다.
/// 범위 중간 번호(`intermediate`)는 없음만 보고 삭제는 보지 않는다.
pub fn check_target(d: &Doc, r: &RefLoc) -> Check {
    let Some(a) = d.articles.get(&r.art) else {
        return Check::Missing("조");
    };
    if a.deleted {
        return if r.intermediate {
            Check::Ok
        } else {
            Check::Deleted("조")
        };
    }
    if let Some(p) = r.para {
        let Some(pp) = a.paras.get(&p) else {
            return Check::Missing("항");
        };
        if pp.deleted && !r.intermediate {
            return Check::Deleted("항");
        }
    }
    let Some(it) = r.item else {
        return Check::Ok;
    };
    let matched_para = match r.para {
        Some(p) => a.paras.get(&p).filter(|pp| pp.items.contains_key(&it)),
        None => a
            .paras
            .get(&0)
            .filter(|pp| pp.items.contains_key(&it))
            .or_else(|| a.paras.values().find(|pp| pp.items.contains_key(&it))),
    };
    let Some(pp) = matched_para else {
        return Check::Missing("호");
    };
    if pp.items.get(&it).copied().unwrap_or(false) && !r.intermediate {
        return Check::Deleted("호");
    }
    let Some(mk) = r.subitem else {
        return Check::Ok;
    };
    match pp.subitems.get(&(it, mk)).copied() {
        None => Check::Missing("목"),
        Some(true) if !r.intermediate => Check::Deleted("목"),
        Some(_) => Check::Ok,
    }
}

const TAGS: [&str; 9] = [
    "본조신설",
    "시행일",
    "전문개정",
    "제목개정",
    "본조제목",
    "종전",
    "신설",
    "개정",
    "단서신설",
];

/// `<개정 …>` 같은 꺾쇠 꼬리표 전부와 `[본조신설 …]`·`[시행일 …]` 같은 대괄호 꼬리표를 뺀다.
pub fn strip_tags(s: &str) -> String {
    let s = s.replace("&lt;", "<").replace("&gt;", ">");
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '<' {
            if let Some(e) = (i + 1..c.len()).find(|&k| c[k] == '>') {
                i = e + 1;
                continue;
            }
        }
        if c[i] == '[' {
            let rest = &c[i + 1..];
            if TAGS.iter().any(|t| starts_with(rest, t)) {
                if let Some(e) = (i + 1..c.len()).find(|&k| c[k] == ']') {
                    i = e + 1;
                    continue;
                }
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

fn tail_num(c: &[char], end: usize) -> Option<(String, usize)> {
    let mut k = end;
    while k > 0 && (c[k - 1].is_ascii_digit() || c[k - 1] == '.') {
        k -= 1;
    }
    while k < end && c[k] == '.' {
        k += 1;
    }
    if k == end {
        return None;
    }
    Some((c[k..end].iter().collect(), k))
}

fn head_num(c: &[char], start: usize) -> Option<(String, usize)> {
    let mut k = start;
    while k < c.len() && (c[k].is_ascii_digit() || c[k] == '.') {
        k += 1;
    }
    if k == start || !c[start].is_ascii_digit() {
        return None;
    }
    let s: String = c[start..k].iter().collect();
    let t = s.trim_end_matches('.').to_string();
    let back = s.len() - t.len();
    Some((t, k - back))
}

fn fnum(s: &str) -> Option<f64> {
    s.trim_end_matches('.').parse().ok()
}

fn decimals(s: &str) -> i32 {
    s.split_once('.').map_or(0, |(_, f)| f.len() as i32)
}

fn pct_ok(n: f64, m: f64, p: f64, pstr: &str) -> bool {
    if n == 0.0 {
        return true;
    }
    let tol = 0.5 * 10f64.powi(-decimals(pstr)) + 1e-9;
    (m / n * 100.0 - p).abs() <= tol
}

fn frac_before(c: &[char], end: usize) -> Option<(f64, f64, String, usize)> {
    let (m, s1) = tail_num(c, end)?;
    let mut k = s1;
    if k > 0 && c[k - 1] == ' ' {
        k -= 1;
    }
    if !ends_with(&c[..k], "분의") {
        return None;
    }
    let (n, s0) = tail_num(c, k - 2)?;
    Some((fnum(&n)?, fnum(&m)?, format!("{n}분의 {m}"), s0))
}

fn frac_after(c: &[char], start: usize) -> Option<(f64, f64, String)> {
    let (n, k) = head_num(c, start)?;
    if !starts_with(&c[k..], "분의") {
        return None;
    }
    let mut j = k + 2;
    if c.get(j) == Some(&' ') {
        j += 1;
    }
    let (m, e) = head_num(c, j)?;
    if c.get(e) != Some(&')') {
        return None;
    }
    Some((fnum(&n)?, fnum(&m)?, format!("{n}분의 {m}")))
}

/// 괄호로 다시 적은 수가 앞 수와 다른 곳: `N분의 M(P퍼센트)`, `P퍼센트(N분의 M)`,
/// `N년(M개월)`, `N개월(M일)`(한 달 28~31일 밖이면). (글자 위치, 설명)
pub fn number_words(line: &str) -> Vec<(usize, String)> {
    let c: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    for p in 0..c.len() {
        if c[p] != '(' {
            continue;
        }
        if let Some((n, m, label, s0)) = frac_before(&c, p) {
            if let Some((pstr, e)) = head_num(&c, p + 1) {
                if starts_with(&c[e..], "퍼센트)") {
                    if let Some(pv) = fnum(&pstr) {
                        if !pct_ok(n, m, pv, &pstr) {
                            out.push((
                                s0,
                                format!("{label}({pstr}퍼센트): 계산값 {:.4}퍼센트", m / n * 100.0),
                            ));
                        }
                    }
                }
            }
            continue;
        }
        if ends_with(&c[..p], "퍼센트") {
            if let Some((pstr, s0)) = tail_num(&c, p - 3) {
                if let (Some(pv), Some((n, m, label))) = (fnum(&pstr), frac_after(&c, p + 1)) {
                    if !pct_ok(n, m, pv, &pstr) {
                        out.push((
                            s0,
                            format!("{pstr}퍼센트({label}): 계산값 {:.4}퍼센트", m / n * 100.0),
                        ));
                    }
                }
            }
            continue;
        }
        if ends_with(&c[..p], "개월") {
            if let (Some((mo, s0)), Some((d, e))) = (tail_num(&c, p - 2), head_num(&c, p + 1)) {
                if starts_with(&c[e..], "일)") {
                    if let (Some(mv), Some(dv)) = (fnum(&mo), fnum(&d)) {
                        if dv < mv * 28.0 || dv > mv * 31.0 {
                            out.push((
                                s0,
                                format!(
                                    "{mo}개월({d}일): 한 달 28~31일로 보면 {}~{}일",
                                    mv * 28.0,
                                    mv * 31.0
                                ),
                            ));
                        }
                    }
                }
            }
            continue;
        }
        if ends_with(&c[..p], "년") {
            if let (Some((y, s0)), Some((mo, e))) = (tail_num(&c, p - 1), head_num(&c, p + 1)) {
                if starts_with(&c[e..], "개월)") {
                    if let (Some(yv), Some(mv)) = (fnum(&y), fnum(&mo)) {
                        if (yv * 12.0 - mv).abs() > 1e-9 {
                            out.push((s0, format!("{y}년({mo}개월): 계산값 {}개월", yv * 12.0)));
                        }
                    }
                }
            }
        }
    }
    out
}

fn small(c: &[char], k: usize) -> Option<(u32, usize)> {
    let mut j = k;
    while c.get(j) == Some(&' ') {
        j += 1;
    }
    let s = j;
    let mut v = 0u32;
    while let Some(d) = c.get(j).and_then(|x| x.to_digit(10)) {
        v = v * 10 + d;
        j += 1;
        if j - s > 4 {
            return None;
        }
    }
    if j == s {
        None
    } else {
        Some((v, j))
    }
}

fn valid(y: u32, m: u32, d: u32) -> Option<u32> {
    if (1900..=2200).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
        Some(y * 10_000 + m * 100 + d)
    } else {
        None
    }
}

fn date_at(c: &[char], i: usize) -> Option<(u32, usize)> {
    let (y, k) = small(c, i)?;
    let (sep_m, sep_d) = match c.get(k) {
        Some('년') => ('월', '일'),
        Some('.') => ('.', '.'),
        _ => return None,
    };
    let (m, k2) = small(c, k + 1)?;
    if c.get(k2) != Some(&sep_m) {
        return None;
    }
    let (d, k3) = small(c, k2 + 1)?;
    if c.get(k3) != Some(&sep_d) {
        return None;
    }
    valid(y, m, d).map(|v| (v, k3 + 1))
}

/// 기한·기간 끝으로 쓴 날짜(`… 까지`, `… 전까지`)가 `today`(YYYYMMDD)보다 앞인 곳.
pub fn stale_dates(s: &str, today: u32) -> Vec<(usize, String)> {
    let c: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 4 <= c.len() {
        let year_start = c[i..i + 4].iter().all(|x| x.is_ascii_digit())
            && (i == 0 || !c[i - 1].is_ascii_digit())
            && c.get(i + 4).is_none_or(|x| !x.is_ascii_digit());
        if !year_start {
            i += 1;
            continue;
        }
        let Some((ymd, e)) = date_at(&c, i) else {
            i += 1;
            continue;
        };
        let mut j = e;
        while c.get(j) == Some(&' ') {
            j += 1;
        }
        if c.get(j) == Some(&'(') {
            if let Some(k) = (j..c.len()).find(|&k| c[k] == ')') {
                j = k + 1;
                while c.get(j) == Some(&' ') {
                    j += 1;
                }
            }
        }
        let tail = &c[j.min(c.len())..];
        let deadline = starts_with(tail, "까지")
            || starts_with(tail, "전까지")
            || starts_with(tail, "이전까지");
        if deadline && ymd < today {
            out.push((
                i,
                format!("{}-{:02}-{:02}", ymd / 10_000, ymd / 100 % 100, ymd % 100),
            ));
        }
        i = e;
    }
    out
}

/// 본칙에서 `…부/처/청` 바로 뒤에 `장관`·`차관`·`장`·`령`이 붙은 이름(3글자 이상).
pub fn agency_tokens(s: &str) -> Vec<(usize, String)> {
    let c: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut k = 0;
    while k < c.len() {
        if !is_hangul(c[k]) {
            k += 1;
            continue;
        }
        let mut j = k;
        while j < c.len() && is_hangul(c[j]) {
            j += 1;
        }
        for idx in k..j {
            if !matches!(c[idx], '부' | '처' | '청') {
                continue;
            }
            let rest = &c[idx + 1..j];
            let Some(suf) = ["장관", "차관", "장", "령"]
                .iter()
                .find(|p| starts_with(rest, p))
            else {
                continue;
            };
            // `건설교통부령 제344호`: 옛 부령을 번호로 가리킨 것이지 지금 쓰는 부처 이름이 아니다.
            if *suf == "령" && numbered_after(&c, idx + 2) {
                break;
            }
            let start = compound_start(&c, k);
            let tok: String = c[start..=idx].iter().collect();
            if tok.chars().count() >= 3 {
                out.push((start, tok));
            }
            break;
        }
        k = j;
    }
    out
}

/// `c[p]`부터 공백 뒤 `제<숫자>`가 오는가.
fn numbered_after(c: &[char], p: usize) -> bool {
    let mut j = p;
    while c.get(j) == Some(&' ') {
        j += 1;
    }
    c.get(j) == Some(&'제') && c.get(j + 1).is_some_and(|d| d.is_ascii_digit())
}

/// `시ㆍ도경찰청`처럼 `ㆍ`/`·`로 한 글자 낱말과 묶인 이름이면 그 첫 글자 위치.
fn compound_start(c: &[char], k: usize) -> usize {
    let mut s = k;
    while s >= 2
        && c.get(s - 1).is_some_and(|ch| matches!(ch, 'ㆍ' | '·'))
        && c.get(s - 2).is_some_and(|&ch| is_hangul(ch))
        && (s == 2 || !c.get(s - 3).is_some_and(|&ch| is_hangul(ch)))
    {
        s -= 2;
    }
    s
}

/// 글 안 한글 덩어리마다 첫 글자부터 `부/처/청`까지 끊은 모든 앞부분.
pub fn gov_tokens(body: &str) -> BTreeSet<String> {
    let c: Vec<char> = body.chars().collect();
    let mut set = BTreeSet::new();
    let mut k = 0;
    while k < c.len() {
        if !is_hangul(c[k]) {
            k += 1;
            continue;
        }
        let mut j = k;
        while j < c.len() && is_hangul(c[j]) {
            j += 1;
        }
        for idx in k..j {
            if matches!(c[idx], '부' | '처' | '청') {
                set.insert(c[k..=idx].iter().collect::<String>());
            }
        }
        k = j;
    }
    set
}

/// excluded(지방·소속 기관 꼴) / current(정부조직법 본칙) / former(부칙에만) / unknown(어디에도 없음)
pub fn agency_status(name: &str, now: &BTreeSet<String>, old: &BTreeSet<String>) -> &'static str {
    if now.contains(name) {
        return "current";
    }
    // 지방자치단체·지방 소속 기관의 직위·기관(`부구청장`·`자치구청장`·`시ㆍ도경찰청장`), 묶음 이름,
    // 일반 직책어(`주무부장관`·`관계부장관`·`소관부장관`), 현행 부처 약칭(`국토부령`)은 폐지 부처가 아니다.
    if name.starts_with("지방")
        || name.ends_with("본부")
        || name.ends_with("지부")
        || name.ends_with("교육청")
        || name.ends_with("사무처")
        || name.ends_with("공동부")
        || name.ends_with("구청")
        || (name.ends_with("경찰청") && name != "경찰청")
        || matches!(name, "주무부" | "관계부" | "소관부" | "국토부")
        || name.contains('ㆍ')
        || name.contains('·')
    {
        return "excluded";
    }
    if old.contains(name) {
        "former"
    } else {
        "unknown"
    }
}
