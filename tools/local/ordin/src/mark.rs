//! 원본: kr-law-atlas/tools/lawgen/src/parse.rs (circled·korean_no·number·designation·article_stem·deleted·deletion_range를 베낌).
//! 더한 것: 자치법규 삭제 꼴(「삭제〈2026. 8. 14〉」「<삭제, 2020.9.10.>」)을 보는 `deleted_ordin`, 목 번호 → 글자 `korean_letter`.
use crate::html::Line;
use crate::{Result, digits};

const INITIALS: [char; 14] = [
    '가', '나', '다', '라', '마', '바', '사', '아', '자', '차', '카', '타', '파', '하',
];

fn circled(c: char) -> Option<u32> {
    let n = c as u32;
    match n {
        0x2460..=0x2473 => Some(n - 0x2460 + 1),
        0x3251..=0x325f => Some(n - 0x3251 + 21),
        0x32b1..=0x32bf => Some(n - 0x32b1 + 36),
        _ => None,
    }
}

/// 목 번호: 가..하, 거..허, 고..호, 구..후, 그..흐, 기..히 다음은 두 글자.
pub fn korean_no(s: &str) -> Option<usize> {
    let vowels = ['ㅏ', 'ㅓ', 'ㅗ', 'ㅜ', 'ㅡ', 'ㅣ'];
    let mut value = 0usize;
    for c in s.chars() {
        let n = (c as u32).checked_sub(0xac00)?;
        if n >= 11172 || n % 28 != 0 {
            return None;
        }
        let initial = n / 588;
        let vowel = n % 588 / 28;
        let idx = INITIALS
            .iter()
            .position(|v| (*v as u32).checked_sub(0xac00).map(|x| x / 588) == Some(initial))?;
        let v = char::from_u32(0x314f + vowel)?;
        let group = vowels.iter().position(|x| *x == v)?;
        value = value.checked_mul(84)?.checked_add(group * 14 + idx + 1)?;
    }
    (value != 0).then_some(value)
}

/// 목 번호(1..14) → 가..하.
pub fn korean_letter(n: usize) -> Option<char> {
    n.checked_sub(1).and_then(|i| INITIALS.get(i).copied())
}

/// 「12」「12의3」 → "12"·"12_3".
pub fn number(s: &str) -> Option<String> {
    let (n, branch) = s.split_once('의').map_or((s, None), |(n, b)| (n, Some(b)));
    if !digits(n) || branch.is_some_and(|b| !digits(b)) {
        return None;
    }
    let n = n.parse::<u64>().ok()?;
    if n == 0 {
        return None;
    }
    if let Some(b) = branch {
        let b = b.parse::<u64>().ok()?;
        (b != 0).then(|| format!("{n}_{b}"))
    } else {
        Some(n.to_string())
    }
}

/// 줄 앞 번호: (깊이, 번호, 표시). 깊이 1 = 항(①), 2 = 호(1.), 3 = 목(가.), 4 = 1), 5 = 가).
pub fn designation(text: &str) -> Option<(usize, String, String)> {
    let text = text.trim_start();
    let first = text.chars().next()?;
    if let Some(n) = circled(first) {
        return Some((1, n.to_string(), first.to_string()));
    }
    let end = text.find(['.', ')'])?;
    let part = &text[..end];
    let delimiter = text.as_bytes()[end] as char;
    let (depth, n) = if let Some(n) = number(part) {
        (if delimiter == '.' { 2 } else { 4 }, n)
    } else {
        (
            if delimiter == '.' { 3 } else { 5 },
            korean_no(part)?.to_string(),
        )
    };
    Some((depth, n, text[..end + 1].to_owned()))
}

/// 조 머리: (조 번호 줄기 "12_3", 표시 "제12조의3", 제목, 머리 글 "제12조의3(제목)").
pub fn article_stem(line: &Line) -> Result<(String, String, String, String)> {
    let lead = line
        .label
        .strip_prefix('제')
        .or_else(|| line.text.strip_prefix('제'))
        .ok_or("missing article heading")?;
    let (num, rest) = lead.split_once('조').ok_or("missing article number")?;
    let mut article = number(num).ok_or("invalid article number")?;
    let mut label = format!("제{num}조");
    if let Some(r) = rest.strip_prefix('의') {
        let end = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
        let b = &r[..end];
        article = number(&format!("{num}의{b}")).ok_or("invalid branch number")?;
        label.push_str(&format!("의{b}"));
    }
    let label_text = if line.label.is_empty() {
        &line.text
    } else {
        &line.label
    };
    let tail = label_text
        .strip_prefix(&label)
        .ok_or("heading mismatch")?
        .trim_start();
    let mut title = String::new();
    let mut head_len = label.len();
    if tail.starts_with('(') {
        let mut depth = 0i32;
        for (i, c) in tail.char_indices() {
            if c == '(' {
                depth += 1;
            }
            if c == ')' {
                depth -= 1;
                if depth == 0 {
                    title = tail[1..i].to_owned();
                    head_len = label_text.len() - tail.len() + i + 1;
                    break;
                }
            }
        }
    }
    Ok((article, label, title, label_text[..head_len].to_owned()))
}

/// 중앙 법령 삭제 표시(lawgen 그대로).
pub fn deleted(text: &str) -> bool {
    let text = text.trim_start();
    text.strip_prefix("삭제").is_some_and(|tail| {
        tail.is_empty()
            || tail.starts_with(char::is_whitespace)
            || tail.starts_with(['<', '[', '('])
    })
}

/// 자치법규 삭제 표시: 「삭제 <…>」「삭제〈…〉」「<삭제, …>」「〈삭제 …〉」.
pub fn deleted_ordin(text: &str) -> bool {
    let t = text.trim_start();
    if let Some(tail) = t.strip_prefix("삭제") {
        return tail.is_empty()
            || tail.starts_with(char::is_whitespace)
            || tail.starts_with(['<', '[', '(', '〈', '〔', ',']);
    }
    t.strip_prefix(['<', '〈'])
        .is_some_and(|r| r.trim_start().starts_with("삭제"))
}

pub fn deletion_range(stem: &str, suffix: &str) -> Option<(u32, u32)> {
    let start = stem.parse::<u32>().ok()?;
    let tail = suffix.trim_start();
    let tail = tail
        .strip_prefix("내지")
        .or_else(|| tail.strip_prefix("부터"))?
        .trim_start();
    let tail = tail.strip_prefix('제')?;
    let (end, body) = tail.split_once('조')?;
    let end = end.parse::<u32>().ok()?;
    let body = body.trim_start();
    let body = body.strip_prefix("까지").unwrap_or(body).trim_start();
    (end >= start && end - start <= 100_000 && deleted(body)).then_some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinance_deleted_forms() {
        assert!(deleted_ordin("삭제〈2026. 8. 14〉"));
        assert!(deleted_ordin("<삭제, 2020.9.10.>"));
        assert!(deleted_ordin("삭제 <2020.1.1.>"));
        assert!(deleted_ordin("〈삭제 2019. 1. 1.〉"));
        assert!(!deleted_ordin("삭제하는 경우에는"));
        assert!(
            !deleted(" 삭제〈2026. 8. 14〉"),
            "중앙 판정은 lawgen 그대로다"
        );
    }

    #[test]
    fn designations_and_letters() {
        assert_eq!(designation("① 글").map(|d| d.0), Some(1));
        assert_eq!(
            designation("3의2. 글").map(|d| (d.0, d.1)),
            Some((2, "3_2".into()))
        );
        assert_eq!(
            designation("자.삭제 <2026.2.27.>").map(|d| (d.0, d.1)),
            Some((3, "9".into()))
        );
        assert_eq!(designation("다만, 그렇다."), None);
        assert_eq!(korean_letter(1), Some('가'));
        assert_eq!(korean_letter(14), Some('하'));
        assert_eq!(korean_letter(0), None);
        assert_eq!(number("8의2").as_deref(), Some("8_2"));
        assert_eq!(number("0"), None);
    }
}
