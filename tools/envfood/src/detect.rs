use std::collections::BTreeSet;

use crate::html::Doc;
use crate::scan::{ends_with, is_hangul, starts_with, RefLoc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Ok,
    Missing(&'static str),
    Deleted(&'static str),
}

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

const TAGS: [&str; 10] = [
    "본조신설",
    "본조이동",
    "시행일",
    "전문개정",
    "제목개정",
    "본조제목",
    "종전",
    "신설",
    "개정",
    "단서신설",
];

fn is_move_bracket_tag(inner: &[char]) -> bool {
    if inner.first() != Some(&'제') {
        return false;
    }
    let mut k = 1;
    while k < inner.len() && inner[k].is_ascii_digit() {
        k += 1;
    }
    if k == 1 || inner.get(k) != Some(&'조') {
        return false;
    }
    let s: String = inner.iter().collect();
    s.contains("이동")
}

pub fn strip_revision_tags(s: &str) -> String {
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
            if let Some(e) = (i + 1..c.len()).find(|&k| c[k] == ']') {
                let inner = &c[i + 1..e];
                if TAGS.iter().any(|t| starts_with(inner, t)) || is_move_bracket_tag(inner) {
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

fn digits_end(c: &[char], start: usize) -> Option<usize> {
    let mut j = start;
    while j < c.len() && c[j].is_ascii_digit() {
        j += 1;
    }
    if j == start {
        None
    } else {
        Some(j)
    }
}

fn jo_end(c: &[char], start: usize) -> Option<usize> {
    if c.get(start) != Some(&'제') {
        return None;
    }
    let d1 = digits_end(c, start + 1)?;
    if c.get(d1) != Some(&'조') {
        return None;
    }
    let mut e = d1 + 1;
    if c.get(e) == Some(&'의') {
        if let Some(d2) = digits_end(c, e + 1) {
            e = d2;
        }
    }
    Some(e)
}

pub fn malformed_refs(line: &str) -> Vec<(usize, String)> {
    let c: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut in_straight = false;
    let mut curly = 0u32;

    for i in 0..c.len() {
        match c[i] {
            '"' => in_straight = !in_straight,
            '“' => curly += 1,
            '”' => curly = curly.saturating_sub(1),
            _ => {}
        }
        if in_straight || curly > 0 {
            continue;
        }
        if c[i] == '제' {
            if let Some(d1) = digits_end(&c, i + 1) {
                if matches!(c.get(d1), Some('조' | '항')) && c.get(d1 + 1) == Some(&'에') {
                    if let Some(d2) = digits_end(&c, d1 + 2) {
                        if matches!(c.get(d2), Some('항' | '호')) {
                            let tok: String = c[i..=d2].iter().collect();
                            out.push((
                                i,
                                format!("malformed_ref:{tok} ('제' 오기 의심: '에' 뒤 항/호)"),
                            ));
                        }
                    }
                }
                if c.get(d1) == Some(&'조') {
                    let mut k = d1 + 1;
                    while c.get(k) == Some(&' ') {
                        k += 1;
                    }
                    if let Some(d2) = digits_end(&c, k) {
                        if c.get(d2) == Some(&'제') {
                            if let Some(d3) = digits_end(&c, d2 + 1) {
                                if matches!(c.get(d3), Some('항' | '호')) {
                                    let tok: String = c[i..=d3].iter().collect();
                                    out.push((
                                        i,
                                        format!(
                                            "malformed_ref:{tok} ('의' 누락 오기 의심: 가지조문 뒤 바로 항/호)"
                                        ),
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            if let Some(e1) = jo_end(&c, i) {
                let before = &c[..i];
                let after_buteo = ends_with(before, "부터 ") || ends_with(before, "부터");
                if !after_buteo && c.get(e1) == Some(&',') {
                    let mut j = e1 + 1;
                    while c.get(j) == Some(&' ') {
                        j += 1;
                    }
                    if let Some(e2) = jo_end(&c, j) {
                        if starts_with(&c[e2..], "까지") {
                            let tok: String = c[i..e2 + 2].iter().collect();
                            out.push((
                                i,
                                format!("malformed_ref:{tok} ('부터' 없는 단독 '까지' 범위 표기)"),
                            ));
                        }
                    }
                }
            }
        }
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
    if n == 0.0 || !n.is_finite() {
        return false;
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
                            let msg = if n == 0.0 || !n.is_finite() {
                                format!("{label}({pstr}퍼센트): 분모가 0")
                            } else {
                                format!("{label}({pstr}퍼센트): 계산값 {:.4}퍼센트", m / n * 100.0)
                            };
                            out.push((s0, msg));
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
                        let msg = if n == 0.0 || !n.is_finite() {
                            format!("{pstr}퍼센트({label}): 분모가 0")
                        } else {
                            format!("{pstr}퍼센트({label}): 계산값 {:.4}퍼센트", m / n * 100.0)
                        };
                        out.push((s0, msg));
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

fn valid_ymd(y: u32, m: u32, d: u32) -> Option<u32> {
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
    valid_ymd(y, m, d).map(|v| (v, k3 + 1))
}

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
        let is_range_period = {
            let lookback = &c[i.saturating_sub(25)..i];
            let has_buteo = lookback.windows(2).any(|w| w == ['부', '터']);
            has_buteo && (starts_with(tail, "까지의 기간") || starts_with(tail, "까지에 해당"))
        };
        let deadline = !is_range_period
            && (starts_with(tail, "까지")
                || starts_with(tail, "전까지")
                || starts_with(tail, "이전까지"));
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

fn numbered_after(c: &[char], p: usize) -> bool {
    let mut j = p;
    while c.get(j) == Some(&' ') {
        j += 1;
    }
    c.get(j) == Some(&'제') && c.get(j + 1).is_some_and(|d| d.is_ascii_digit())
}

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

pub fn gov_tokens(body: &str) -> BTreeSet<String> {
    gov_tokens_with_mode(body, true)
}

pub fn gov_old_tokens(buchik: &str) -> BTreeSet<String> {
    gov_tokens_with_mode(buchik, false)
}

fn gov_tokens_with_mode(body: &str, include_particles: bool) -> BTreeSet<String> {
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
                let rest = &c[idx + 1..j];
                let has_official_suf = ["장관", "차관", "장", "령"]
                    .iter()
                    .any(|p| starts_with(rest, p));
                let has_particle = include_particles
                    && (rest.is_empty()
                        || matches!(
                            rest.iter().collect::<String>().as_str(),
                            "을" | "를" | "은" | "는" | "이" | "가" | "의" | "에" | "와" | "과"
                        ));
                if has_official_suf || has_particle {
                    set.insert(c[k..=idx].iter().collect::<String>());
                }
            }
        }
        k = j;
    }
    set
}

pub fn agency_status(name: &str, now: &BTreeSet<String>, old: &BTreeSet<String>) -> &'static str {
    if now.contains(name) {
        return "current";
    }
    if name.starts_with("지방")
        || name.starts_with("유역")
        || name.ends_with("유역환경청")
        || name.ends_with("대기환경청")
        || name.ends_with("연구부")
        || name.ends_with("관리청")
        || name.ends_with("본부")
        || name.ends_with("지부")
        || name.ends_with("교육청")
        || name.ends_with("사무처")
        || name.ends_with("공동부")
        || name.ends_with("구청")
        || name.ends_with("해양경찰청")
        || name.ends_with("지방청")
        || name.ends_with("고용노동청")
        || (name.ends_with("경찰청") && name != "경찰청")
        || matches!(
            name,
            "주무부" | "관계부" | "소관부" | "중앙행정기관" | "노동청" | "고용부" | "국토부"
        )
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

pub fn bare_former_agencies(
    s: &str,
    now: &BTreeSet<String>,
    old: &BTreeSet<String>,
) -> Vec<(usize, String)> {
    let c: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut in_straight = false;
    let mut curly = 0u32;
    let mut k = 0;
    while k < c.len() {
        match c[k] {
            '"' => {
                in_straight = !in_straight;
                k += 1;
                continue;
            }
            '“' => {
                curly += 1;
                k += 1;
                continue;
            }
            '”' => {
                curly = curly.saturating_sub(1);
                k += 1;
                continue;
            }
            _ => {}
        }
        if !is_hangul(c[k]) {
            k += 1;
            continue;
        }
        let mut j = k;
        while j < c.len() && is_hangul(c[j]) {
            j += 1;
        }
        if !in_straight && curly == 0 {
            for idx in k..j {
                if !matches!(c[idx], '부' | '처' | '청') {
                    continue;
                }
                let rest = &c[idx + 1..j];
                let suf_handled = ["장관", "차관", "장", "령"]
                    .iter()
                    .any(|p| starts_with(rest, p));
                if suf_handled {
                    break;
                }
                let ok_boundary = rest.is_empty()
                    || matches!(
                        rest.iter().collect::<String>().as_str(),
                        "의" | "에"
                            | "와"
                            | "과"
                            | "는"
                            | "은"
                            | "가"
                            | "이"
                            | "를"
                            | "을"
                            | "도"
                            | "에서"
                            | "으로"
                            | "로"
                    );
                if !ok_boundary {
                    continue;
                }
                let start = compound_start(&c, k);
                let tok: String = c[start..=idx].iter().collect();
                if tok.chars().count() >= 3 && agency_status(&tok, now, old) == "former" {
                    out.push((start, tok));
                }
                break;
            }
        }
        k = j;
    }
    out
}
