//! 맞대기용 정규화(순수 함수).
//!
//! HTML에서 읽은 조 글(주석 줄까지) ↔ 법제처 MCP `get_ordinance` JSON `조문[].내용`.
//! 허용 차이는 셋뿐이다: W(공백·줄바꿈), Q(곧은·굽은 따옴표), I(그림: MCP의 `<img …flSeq=N…>` ↔ HTML의 `[그림:N]`).
//! 중앙 법령 맞대기(시험)는 D(꺾쇠 `<…>` 안 개정 날짜 표기)도 쓴다 — lawgen compare-mcp의 분류와 같다.
use crate::Result;
use serde_json::Value;

/// MCP 응답(JSON-RPC 봉투 또는 `{"content":[{"text":…}]}`) → [(조 표시, 내용)].
pub fn mcp_articles(json_text: &str) -> Result<Vec<(String, String)>> {
    let v: Value = serde_json::from_str(json_text)?;
    let body = v.get("result").unwrap_or(&v);
    let text = body
        .get("content")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("text"))
        .and_then(Value::as_str)
        .ok_or("MCP JSON: content[0].text 없음")?;
    let inner: Value = serde_json::from_str(text)?;
    let arr = inner
        .get("조문")
        .and_then(Value::as_array)
        .ok_or("MCP JSON: 조문 없음")?;
    Ok(arr
        .iter()
        .map(|a| {
            (
                a["조"].as_str().unwrap_or("").to_owned(),
                a["내용"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect())
}

pub fn strip_ws(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

pub fn straight_quotes(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '“' | '”' | '„' | '″' => '"',
            '‘' | '’' | '‚' | '′' => '\'',
            c => c,
        })
        .collect()
}

/// `<img … flSeq=N …>` → `[그림:N]`.
pub fn img_tokens(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("<img") {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail.find('>').map_or(tail.len(), |e| e + 1);
        if let Some((_, after)) = tail[..end].split_once("flSeq=") {
            let id: String = after.chars().take_while(char::is_ascii_digit).collect();
            out.push_str("[그림:");
            out.push_str(&id);
            out.push(']');
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// `<…>` 덩어리를 지운다(개정 날짜 표기 차이 비교용).
pub fn drop_angle(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0usize;
    for c in s.chars() {
        match c {
            '<' => depth += 1,
            '>' if depth > 0 => depth -= 1,
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// HTML 조 글 ↔ MCP 내용: "exact", "W", "Q", "I", "other"(앞 단계 정규화를 모두 쓴 뒤의 첫 일치 단계).
pub fn classify(html: &str, mcp: &str) -> &'static str {
    if html == mcp {
        return "exact";
    }
    let (a, b) = (strip_ws(html), strip_ws(mcp));
    if a == b {
        return "W";
    }
    let (a, b) = (straight_quotes(&a), straight_quotes(&b));
    if a == b {
        return "Q";
    }
    let b = straight_quotes(&strip_ws(&img_tokens(mcp)));
    if a == b {
        return "I";
    }
    if drop_notes(&a) == drop_notes(&b) {
        return "N";
    }
    "other"
}

/// `[…]`·`〔…〕` 꺾쇠 주석을 지운다. 주석 줄은 조 블록 글·해시에 넣지 않으므로(ordin.rs), 맞대기에서 자리·마침표 차이를 N으로 허용한다.
pub fn drop_notes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0usize;
    for c in s.chars() {
        match c {
            '[' | '〔' => depth += 1,
            ']' | '〕' if depth > 0 => depth -= 1,
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes() {
        assert_eq!(classify("가 ①나", "가 ①나"), "exact");
        assert_eq!(classify("제2조(가) ① 나", "제2조(가)① 나"), "W");
        assert_eq!(classify("(이하 “법”)", "(이하 \"법\")"), "Q");
        assert_eq!(
            classify(
                "면적[그림:171586177]2. 다음",
                "면적<img src=\"/flDownload.do?flSeq=171586177&gubun=ELISIMG\" alt=\"x\">\n2. 다음"
            ),
            "I"
        );
        assert_eq!(classify("가", "나"), "other");
        assert_eq!(drop_angle("가 <개정 2020. 1. 1.> 나"), "가  나");
    }
}
