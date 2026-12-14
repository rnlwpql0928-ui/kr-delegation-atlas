//! JSON-RPC 봉투를 벗겨 도구 결과(`result.content[0].text`를 다시 읽은 JSON)를 꺼낸다.

use crate::first_chars;
use serde_json::Value;

/// 원 응답 바이트 → 도구 결과 JSON. 깨졌거나 `isError`·`error`면 이유를 돌려준다.
/// 봉투 없이 `{"content":[…]}`만 있는 응답도 받는다.
pub fn tool_payload(bytes: &[u8]) -> Result<Value, String> {
    let bytes = bytes
        .strip_prefix(b"\xEF\xBB\xBF".as_slice())
        .unwrap_or(bytes);
    let outer: Value = serde_json::from_slice(bytes).map_err(|e| format!("broken_json: {e}"))?;
    if !outer.is_object() {
        return Err("not_json_object".to_string());
    }
    if let Some(err) = outer.get("error").filter(|e| !e.is_null()) {
        return Err(format!("rpc_error: {}", first_chars(&err.to_string(), 160)));
    }
    let result = outer.get("result").unwrap_or(&outer);
    let text = result
        .get("content")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("text"))
        .and_then(Value::as_str);
    if result.get("isError").and_then(Value::as_bool) == Some(true) {
        return Err(format!(
            "is_error: {}",
            first_chars(text.unwrap_or(""), 160)
        ));
    }
    let text = text.ok_or_else(|| "no_content_text".to_string())?;
    serde_json::from_str(text).map_err(|e| format!("broken_inner_json: {e}"))
}
