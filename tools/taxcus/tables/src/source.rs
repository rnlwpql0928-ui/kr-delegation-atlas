//! 법제처 MCP `get_article` 응답(JSON-RPC 봉투를 바이트 그대로 둔 파일)을 읽는다.
//! 조문 블록 글과 `block_sha256`은 law-atlas 자료 규격 v1 §2를 따른다.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

pub struct Article {
    pub body: Value,
    pub file_sha256: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// 응답 파일을 읽어 조문 객체를 돌려준다. 봉투가 오류이거나 꼴이 다르면 오류.
pub fn load(path: &Path) -> Result<Article, String> {
    let raw = std::fs::read(path).map_err(|e| format!("{}: 읽기 실패: {e}", path.display()))?;
    let env: Value =
        serde_json::from_slice(&raw).map_err(|e| format!("{}: JSON 아님: {e}", path.display()))?;
    if env.get("error").is_some() || env.pointer("/result/isError") == Some(&Value::Bool(true)) {
        return Err(format!("{}: 법제처 응답이 오류", path.display()));
    }
    let text = env
        .pointer("/result/content/0/text")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{}: result.content[0].text 없음", path.display()))?;
    let body: Value = serde_json::from_str(text)
        .map_err(|e| format!("{}: 조문 JSON 아님: {e}", path.display()))?;
    if body.get("조문번호").is_none() {
        return Err(format!("{}: 조문번호 칸 없음", path.display()));
    }
    Ok(Article {
        body,
        file_sha256: sha256_hex(&raw),
    })
}

fn trim_line_ends(s: &str) -> String {
    s.split('\n')
        .map(|l| l.trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// 자료 규격 §2의 조문 블록 글.
pub fn canonical_text(body: &Value) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(b) = body.get("본문").and_then(Value::as_str) {
        let t = trim_line_ends(b);
        if !t.is_empty() {
            lines.push(t);
        }
    }
    for hang in body
        .get("항")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(c) = hang.get("내용").and_then(Value::as_str) {
            let t = trim_line_ends(c);
            if !t.is_empty() {
                lines.push(t);
            }
        }
        for ho in hang
            .get("호")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            lines.push(trim_line_ends(
                ho.get("내용").and_then(Value::as_str).unwrap_or(""),
            ));
            for mok in ho.get("목").and_then(Value::as_array).into_iter().flatten() {
                lines.push(trim_line_ends(
                    mok.get("내용").and_then(Value::as_str).unwrap_or(""),
                ));
            }
        }
    }
    lines.join("\n")
}

pub fn block_sha256(body: &Value) -> String {
    sha256_hex(canonical_text(body).as_bytes())
}

/// 「①」→1, 「1.」→"1", 「1의2.」→"1_2", 「가.」→1 같은 번호 글을 노드 id 조각으로 바꾼다.
fn circled(s: &str) -> Option<String> {
    let t = s.trim();
    // 법제처 응답은 ⑳ 넘는 항을 「<17>」처럼 적기도 한다.
    if let Some(inner) = t
        .strip_prefix('<')
        .and_then(|r| r.split_once('>'))
        .map(|(n, _)| n)
    {
        if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
            return Some(inner.trim_start_matches('0').to_string());
        }
        return None;
    }
    let c = t.chars().next()?;
    let n = match c {
        '①'..='⑳' => c as u32 - '①' as u32 + 1,
        '㉑'..='㉟' => c as u32 - '㉑' as u32 + 21,
        '㊱'..='㊿' => c as u32 - '㊱' as u32 + 36,
        _ => return None,
    };
    Some(n.to_string())
}

fn ho_no(s: &str) -> Option<String> {
    let t = s.trim().trim_end_matches('.');
    if t.is_empty() {
        return None;
    }
    let parts: Vec<&str> = t.split('의').collect();
    if parts
        .iter()
        .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        Some(parts.join("_"))
    } else {
        None
    }
}

fn mok_no(s: &str) -> Option<String> {
    const GA: [char; 14] = [
        '가', '나', '다', '라', '마', '바', '사', '아', '자', '차', '카', '타', '파', '하',
    ];
    let c = s.trim().chars().next()?;
    GA.iter().position(|g| *g == c).map(|i| (i + 1).to_string())
}

/// 경로(「항/0/호/1/내용」)가 가리키는 글과 노드 id 꼬리(「-1-2」).
pub fn locate(body: &Value, path: &str) -> Result<(String, String), String> {
    let parts: Vec<&str> = path.split('/').collect();
    let mut cur = body;
    let mut suffix = String::new();
    let mut i = 0;
    while i < parts.len() {
        let key = parts[i];
        if key == "내용" || key == "본문" {
            let text = cur
                .get(key)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("경로 {path}: {key} 없음"))?;
            if key == "본문" && suffix.is_empty() {
                suffix.push_str("-0");
            }
            return Ok((text.to_string(), suffix));
        }
        let idx: usize = parts
            .get(i + 1)
            .ok_or_else(|| format!("경로 {path}: {key} 다음 번호 없음"))?
            .parse()
            .map_err(|_| format!("경로 {path}: 번호가 아님"))?;
        cur = cur
            .get(key)
            .and_then(Value::as_array)
            .and_then(|a| a.get(idx))
            .ok_or_else(|| format!("경로 {path}: {key}[{idx}] 없음"))?;
        let label = match key {
            "항" => cur.get("항번호").and_then(Value::as_str).and_then(circled),
            "호" => cur.get("호번호").and_then(Value::as_str).and_then(ho_no),
            "목" => cur.get("목번호").and_then(Value::as_str).and_then(mok_no),
            _ => None,
        }
        .ok_or_else(|| format!("경로 {path}: {key}[{idx}] 번호를 읽지 못함"))?;
        suffix.push('-');
        suffix.push_str(&label);
        i += 2;
    }
    Err(format!("경로 {path}: 끝이 내용·본문이 아님"))
}

/// 조문 안 글들을 블록 글 차례(본문, 항 내용, 호 내용, 목 내용)로 (경로, 글) 목록으로 낸다.
fn ordered_texts(body: &Value) -> Vec<(String, String)> {
    let mut v = Vec::new();
    let s = |x: Option<&Value>| x.and_then(Value::as_str).unwrap_or("").to_string();
    v.push(("본문".to_string(), s(body.get("본문"))));
    for (hi, hang) in body
        .get("항")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        v.push((format!("항/{hi}/내용"), s(hang.get("내용"))));
        for (oi, ho) in hang
            .get("호")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            v.push((format!("항/{hi}/호/{oi}/내용"), s(ho.get("내용"))));
            for (mi, mok) in ho
                .get("목")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                v.push((format!("항/{hi}/호/{oi}/목/{mi}/내용"), s(mok.get("내용"))));
            }
        }
    }
    v
}

/// 경로가 가리키는 글 앞에 이 조문 안에서 나온 상자 표 수(조문 전체에서 몇 번째 표인지 셀 때 쓴다).
pub fn table_offset(body: &Value, path: &str) -> Result<usize, String> {
    let mut n = 0;
    for (p, text) in ordered_texts(body) {
        if p == path {
            return Ok(n);
        }
        n += crate::boxtable::extract(&text).len();
    }
    Err(format!("경로 {path}: 조문 안에 없음"))
}

/// legalize-kr Markdown에서 조 하나의 글(제목 줄 다음부터 다음 `#####` 앞까지)을 꺼낸다. 조 이름은 「55」「103_20」 꼴.
pub fn md_article(md: &str, key: &str) -> Option<String> {
    let mut parts = key.split('_');
    let head = format!("제{}조", parts.next()?);
    let want = match parts.next() {
        Some(b) => format!("{head}의{b}"),
        None => head,
    };
    let mut out: Option<String> = None;
    for line in md.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("#####") {
            if out.is_some() {
                break;
            }
            let r = rest.trim();
            if let Some(after) = r.strip_prefix(&want) {
                if after.is_empty() || after.starts_with(' ') || after.starts_with('(') {
                    out = Some(String::new());
                }
            }
            continue;
        }
        if let Some(o) = out.as_mut() {
            o.push_str(line);
            o.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn md_article_finds_exact_key() {
        let md = "##### 제55조 (세율)\n가\n##### 제55조의2 (특례)\n나\n##### 제56조\n다\n";
        assert_eq!(md_article(md, "55").as_deref(), Some("가\n"));
        assert_eq!(md_article(md, "55_2").as_deref(), Some("나\n"));
        assert_eq!(md_article(md, "57"), None);
    }

    #[test]
    fn offsets_count_tables_before() {
        let a = json!({"조문번호":"1","본문":"","항":[{"항번호":"①","내용":"┌\n│a │b │\n└"},{"항번호":"②","내용":"x"}]});
        assert_eq!(table_offset(&a, "항/0/내용").unwrap(), 0);
        assert_eq!(table_offset(&a, "항/1/내용").unwrap(), 1);
        assert!(table_offset(&a, "항/9/내용").is_err());
    }

    fn art() -> Value {
        json!({"조문번호":"55","본문":"제55조(세율)","항":[
            {"항번호":"①","내용":"①가  \n표 "},
            {"항번호":"②","내용":"②나","호":[{"호번호":"1.","내용":"1. 다"},{"호번호":"3의2.","내용":"3의2. 라","목":[{"목번호":"나.","내용":"나. 마"}]}]}
        ]})
    }

    #[test]
    fn canonical_and_hash() {
        let a = art();
        assert_eq!(
            canonical_text(&a),
            "제55조(세율)\n①가\n표\n②나\n1. 다\n3의2. 라\n나. 마"
        );
        assert_eq!(block_sha256(&a).len(), 64);
    }

    #[test]
    fn locate_paths() {
        let a = art();
        assert_eq!(locate(&a, "항/0/내용").unwrap().1, "-1");
        assert_eq!(locate(&a, "항/1/호/1/목/0/내용").unwrap().1, "-2-3_2-2");
        assert!(locate(&a, "항/5/내용").is_err());
        assert!(locate(&a, "항/x/내용").is_err());
        assert!(locate(&a, "항/0").is_err());
        assert_eq!(circled("<17>"), Some("17".to_string()));
        assert_eq!(circled("<x>"), None);
        assert_eq!(circled("⑳"), Some("20".to_string()));
    }

    #[test]
    fn load_failures() {
        let dir = std::env::temp_dir().join("taxcus_tables_test_load");
        std::fs::create_dir_all(&dir).unwrap();
        let missing = dir.join("none.json");
        assert!(load(&missing).is_err());
        let bad = dir.join("bad.json");
        std::fs::write(&bad, b"not json").unwrap();
        assert!(load(&bad).is_err());
        let err = dir.join("err.json");
        std::fs::write(&err, br#"{"jsonrpc":"2.0","id":1,"result":{"isError":true,"content":[{"type":"text","text":"x"}]}}"#).unwrap();
        assert!(load(&err).is_err());
        let ok = dir.join("ok.json");
        let inner = serde_json::to_string(&art()).unwrap();
        let env =
            json!({"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":inner}]}});
        std::fs::write(&ok, serde_json::to_vec(&env).unwrap()).unwrap();
        assert!(load(&ok).is_ok());
    }
}
