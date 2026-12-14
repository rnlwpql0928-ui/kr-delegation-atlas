//! lawpro-fetch 판단부. 다음 할 일·건너뛰기·응답 판정·멈춤 판정·상태 전이는 모두 여기 순수 함수다.
//! 네트워크·파일·시계는 `runner`의 trait로 받는다.
//! SHA-256 꼴·JSON-RPC 몸·ureq 설정은 형제 저장소 `kr-law-atlas/tools/lawfetch/src/lib.rs`를 본떴다.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};

pub mod runner;

pub const DEFAULT_ENDPOINT: &str = "https://www.law.go.kr/lawmcp";
pub const LSW_ORIGIN: &str = "https://www.law.go.kr";
pub const LOCK_FILE: &str = ".fetch.lock";
pub const STATE_FILE: &str = ".fetch_state.json";
pub const LEDGER_FILE: &str = "fetch_ledger.jsonl";
pub const STALE_LOCK_S: u64 = 600;
pub const PAUSE_S: u64 = 600;
pub const RETRY_WAIT: Duration = Duration::from_secs(10);
pub const MAX_FAIL_STREAK: u32 = 5;
pub const LAW_GO_KR_MIN_DELAY_MS: u64 = 2000;
pub const MAX_BODY_BYTES: u64 = 64 * 1024 * 1024;
pub const MCP_ACCEPT: &str = "application/json, text/event-stream";
const REASON_CHARS: usize = 200;
const KST_OFFSET_S: i64 = 9 * 3600;

pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn first_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// 종료 코드: 0 끝, 1 잇단 실패(그 밖 실행 오류 포함), 2 입력·잠금 오류, 4 멈춤.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Done,
    Failures,
    Input,
    Throttled,
}

impl Exit {
    pub fn code(self) -> u8 {
        match self {
            Exit::Done => 0,
            Exit::Failures => 1,
            Exit::Input => 2,
            Exit::Throttled => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    SkipHave,
    Missing,
    Fail,
    Retry,
    Rejected,
    Throttled,
    LockTakeover,
}

impl Outcome {
    pub const ALL: [Outcome; 8] = [
        Outcome::Ok,
        Outcome::SkipHave,
        Outcome::Missing,
        Outcome::Fail,
        Outcome::Retry,
        Outcome::Rejected,
        Outcome::Throttled,
        Outcome::LockTakeover,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Ok => "ok",
            Outcome::SkipHave => "skip_have",
            Outcome::Missing => "missing",
            Outcome::Fail => "fail",
            Outcome::Retry => "retry",
            Outcome::Rejected => "rejected",
            Outcome::Throttled => "throttled",
            Outcome::LockTakeover => "lock_takeover",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.as_str() == s)
    }
}

// ---------- 시각 (+09:00, 외부 크레이트 없이) ----------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    days_from_civil(ny, nm, 1) - days_from_civil(y, m, 1)
}

/// 유닉스 초 → `YYYY-MM-DDTHH:MM:SS+09:00`.
pub fn kst_timestamp(unix: u64) -> String {
    let local = i64::try_from(unix)
        .unwrap_or(i64::MAX / 4)
        .saturating_add(KST_OFFSET_S);
    let (y, m, d) = civil_from_days(local.div_euclid(86_400));
    let s = local.rem_euclid(86_400);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}+09:00",
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

/// `YYYY-MM-DDTHH:MM:SS+09:00` → 유닉스 초. 꼴이 다르면 None.
pub fn parse_kst(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if !s.is_ascii()
        || b.len() != 25
        || b.get(4) != Some(&b'-')
        || b.get(7) != Some(&b'-')
        || b.get(10) != Some(&b'T')
        || b.get(13) != Some(&b':')
        || b.get(16) != Some(&b':')
        || s.get(19..) != Some("+09:00")
    {
        return None;
    }
    let num = |from: usize, to: usize| -> Option<i64> {
        let t = s.get(from..to)?;
        if t.bytes().all(|c| c.is_ascii_digit()) {
            t.parse().ok()
        } else {
            None
        }
    };
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, mi, se) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&mo) || d < 1 || d > days_in_month(y, mo) || h > 23 || mi > 59 || se > 59
    {
        return None;
    }
    let local = days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + se;
    u64::try_from(local - KST_OFFSET_S).ok()
}

// ---------- 경로 ----------

const RESERVED_NAMES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

fn reserved_device(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or(segment)
        .trim_end()
        .to_ascii_uppercase();
    RESERVED_NAMES.contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem
                .as_bytes()
                .get(3)
                .is_some_and(|b| (b'1'..=b'9').contains(b)))
}

/// `--upstream` 아래 상대 경로인지 글자 규칙으로만 본다(OS의 `is_absolute`에 기대지 않음).
pub fn validate_rel_path(p: &str) -> Result<(), String> {
    if p.is_empty() {
        return Err("path is empty".into());
    }
    if p.starts_with('/') {
        return Err("path is absolute".into());
    }
    if p.contains('\\') {
        return Err("path has a backslash (use /)".into());
    }
    if p.contains(':') {
        return Err("path has a drive letter or colon".into());
    }
    if let Some(c) = p
        .chars()
        .find(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
    {
        return Err(format!("path has forbidden character {c:?}"));
    }
    for segment in p.split('/') {
        if segment.is_empty() {
            return Err("path has an empty segment".into());
        }
        if segment == "." || segment == ".." {
            return Err("path has a . or .. segment".into());
        }
        if segment.ends_with('.') || segment.ends_with(' ') {
            return Err("path segment ends with a dot or space".into());
        }
        if reserved_device(segment) {
            return Err(format!("path segment is a reserved device name: {segment}"));
        }
    }
    let lower = p.to_ascii_lowercase();
    if [LOCK_FILE, STATE_FILE, LEDGER_FILE]
        .iter()
        .any(|name| lower == *name)
    {
        return Err("path names a collector file".into());
    }
    Ok(())
}

/// 검사한 `/` 경로를 OS 경로로 바꿔 붙인다.
pub fn join_rel(root: &Path, p: &str) -> PathBuf {
    let mut out = root.to_path_buf();
    for segment in p.split('/') {
        out.push(segment);
    }
    out
}

// ---------- 일감 ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Lawmcp {
        tool: String,
        arguments: Value,
    },
    Lsw {
        method: Method,
        url: String,
        form: Option<String>,
        expect: Option<String>,
    },
    Copy {
        from: String,
        sha256: Option<String>,
    },
}

impl Source {
    pub fn name(&self) -> &'static str {
        match self {
            Source::Lawmcp { .. } => "lawmcp",
            Source::Lsw { .. } => "lsw",
            Source::Copy { .. } => "copy",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub key: String,
    pub job: String,
    pub path: String,
    pub source: Source,
}

fn text_field(v: &Value, name: &str) -> Result<String, String> {
    match v.get(name) {
        Some(Value::String(s)) if !s.is_empty() => Ok(s.clone()),
        Some(Value::String(_)) => Err(format!("{name} is empty")),
        None | Some(Value::Null) => Err(format!("{name} is missing")),
        Some(_) => Err(format!("{name} is not a string")),
    }
}

fn optional_text(v: &Value, name: &str) -> Result<Option<String>, String> {
    match v.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if !s.is_empty() => Ok(Some(s.clone())),
        Some(Value::String(_)) => Err(format!("{name} is empty")),
        Some(_) => Err(format!("{name} is not a string")),
    }
}

/// 입력 한 줄을 일감으로 읽는다. 틀리면 그 이유.
pub fn parse_job(line: &str) -> Result<Job, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| format!("not JSON: {e}"))?;
    if !v.is_object() {
        return Err("not a JSON object".into());
    }
    let key = text_field(&v, "key")?;
    let job = text_field(&v, "job")?;
    let path = text_field(&v, "path")?;
    validate_rel_path(&path)?;
    let source = match text_field(&v, "source")?.as_str() {
        "lawmcp" => {
            let tool = text_field(&v, "tool")?;
            let arguments = match v.get("arguments") {
                Some(a @ Value::Object(_)) => a.clone(),
                _ => return Err("arguments must be a JSON object".into()),
            };
            Source::Lawmcp { tool, arguments }
        }
        "lsw" => {
            let method = match text_field(&v, "method")?.to_ascii_uppercase().as_str() {
                "GET" => Method::Get,
                "POST" => Method::Post,
                other => return Err(format!("method must be GET or POST: {other}")),
            };
            let url = text_field(&v, "url")?;
            if !url.starts_with(&format!("{LSW_ORIGIN}/")) {
                return Err(format!("url must start with {LSW_ORIGIN}/"));
            }
            if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
                return Err("url has whitespace or control characters".into());
            }
            let form = optional_text(&v, "form")?;
            match (method, &form) {
                (Method::Post, None) => return Err("POST needs form".into()),
                (Method::Get, Some(_)) => return Err("GET must not carry form".into()),
                _ => {}
            }
            let expect = optional_text(&v, "expect")?;
            Source::Lsw {
                method,
                url,
                form,
                expect,
            }
        }
        "copy" => {
            let from = text_field(&v, "copy_from")?;
            let sha256 = optional_text(&v, "copy_sha256")?
                .map(|h| h.to_ascii_lowercase())
                .map(|h| {
                    if h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()) {
                        Ok(h)
                    } else {
                        Err("copy_sha256 must be 64 hex digits".to_string())
                    }
                })
                .transpose()?;
            Source::Copy { from, sha256 }
        }
        other => return Err(format!("unknown source: {other}")),
    };
    Ok(Job {
        key,
        job,
        path,
        source,
    })
}

/// 틀린 줄이라도 `key`를 읽을 수 있으면 장부에 남긴다.
pub fn key_hint(line: &str) -> Option<String> {
    serde_json::from_str::<Value>(line)
        .ok()?
        .get("key")?
        .as_str()
        .map(str::to_string)
}

/// `https://www.law.go.kr/…`의 앞부분을 `base`로 갈아 끼운다.
pub fn lsw_target(url: &str, base: &str) -> Result<String, String> {
    let rest = url
        .strip_prefix(LSW_ORIGIN)
        .filter(|r| r.starts_with('/'))
        .ok_or_else(|| format!("url must start with {LSW_ORIGIN}/"))?;
    Ok(format!("{}{rest}", base.trim_end_matches('/')))
}

pub fn rpc_body(id: u64, tool: &str, arguments: &Value) -> Vec<u8> {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call",
           "params":{"name":tool,"arguments":arguments}})
    .to_string()
    .into_bytes()
}

fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = authority.rsplit('@').next().unwrap_or(authority);
    host.split(':').next().unwrap_or(host).to_ascii_lowercase()
}

pub fn targets_law_go_kr(url: &str) -> bool {
    let host = host_of(url);
    host == "law.go.kr" || host.ends_with(".law.go.kr")
}

/// 법제처로 가는 설정이면 `spec/record.md`의 2초 하한을 지킨다.
pub fn min_delay_ms(endpoint: &str, lsw_base: &str) -> u64 {
    if targets_law_go_kr(endpoint) || targets_law_go_kr(lsw_base) {
        LAW_GO_KR_MIN_DELAY_MS
    } else {
        0
    }
}

// ---------- 응답 판정 ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportFailure {
    pub retryable: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// 받은 바이트를 `path`에 둔다.
    Ok,
    /// 파일은 두되(`rejected_file`이면 `<path>.rejected`) 다음 실행에서 다시 한다.
    Missing { reason: String, rejected_file: bool },
    /// 파일을 두지 않는다.
    Fail(String),
    /// 10초 쉬고 한 번만 다시.
    Retry(String),
    /// 상태 파일에 멈춤을 적고 종료 4.
    Throttle(String),
}

pub fn contains_bytes(hay: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle)
}

/// 차단 안내 화면은 짧다. 본문이 이보다 길면(법령·조례 본문 등) 두 낱말이 함께 있어도 멈춤으로 보지 않는다
/// (오케 판정 2026-12-11: 본문에 「트래픽」「초과」가 함께 나오는 정상 응답으로 잘못 멈추는 것을 막음).
pub const THROTTLE_BODY_MAX: usize = 8192;

pub fn is_throttle_body(body: &[u8]) -> bool {
    body.len() <= THROTTLE_BODY_MAX
        && contains_bytes(body, "트래픽".as_bytes())
        && contains_bytes(body, "초과".as_bytes())
}

pub fn judge(source: &Source, reply: Result<(u16, &[u8]), &TransportFailure>) -> Verdict {
    let (status, body) = match reply {
        Err(f) if f.retryable => return Verdict::Retry(f.reason.clone()),
        Err(f) => return Verdict::Fail(f.reason.clone()),
        Ok(r) => r,
    };
    if status == 429 || status == 403 {
        return Verdict::Throttle(format!("http_{status}"));
    }
    if is_throttle_body(body) {
        return Verdict::Throttle("traffic_exceeded_text".into());
    }
    if (500..=599).contains(&status) {
        return Verdict::Retry(format!("http_{status}"));
    }
    if status != 200 {
        return Verdict::Fail(format!("http_{status}"));
    }
    match source {
        Source::Lawmcp { .. } => judge_lawmcp(body),
        Source::Lsw { expect, .. } => judge_lsw(body, expect.as_deref()),
        Source::Copy { .. } => Verdict::Fail("copy has no network reply".into()),
    }
}

fn judge_lawmcp(body: &[u8]) -> Verdict {
    let Ok(v) = serde_json::from_slice::<Value>(body) else {
        return Verdict::Fail("invalid_json".into());
    };
    if let Some(e) = v.get("error").filter(|e| !e.is_null()) {
        return Verdict::Fail(format!(
            "rpc_error: {}",
            first_chars(&e.to_string(), REASON_CHARS)
        ));
    }
    let result = &v["result"];
    let text = result["content"][0]["text"].as_str();
    if result["isError"] == true {
        return Verdict::Missing {
            reason: first_chars(text.unwrap_or("isError"), REASON_CHARS),
            rejected_file: false,
        };
    }
    match text {
        Some(_) => Verdict::Ok,
        None => Verdict::Fail("no result.content[0].text".into()),
    }
}

fn judge_lsw(body: &[u8], expect: Option<&str>) -> Verdict {
    if body.is_empty() {
        return Verdict::Fail("empty_body".into());
    }
    match expect {
        Some(e) if !contains_bytes(body, e.as_bytes()) => Verdict::Missing {
            reason: "expect_absent".into(),
            rejected_file: true,
        },
        _ => Verdict::Ok,
    }
}

// ---------- 속도·잇단 실패 ----------

/// 앞 호출이 끝난 때부터 `delay`가 지나야 다음 호출을 시작한다(시작 사이 간격도 그 이상이 된다).
pub fn pace_wait(last_end: Option<Duration>, now: Duration, delay: Duration) -> Duration {
    last_end.map_or(Duration::ZERO, |end| {
        delay.saturating_sub(now.saturating_sub(end))
    })
}

pub fn next_streak(previous: u32, outcome: Outcome) -> u32 {
    match outcome {
        Outcome::Fail => previous.saturating_add(1),
        Outcome::Ok | Outcome::SkipHave | Outcome::Missing => 0,
        _ => previous,
    }
}

// ---------- 상태 파일 ----------

/// 앞 프로세스의 마지막 호출 시각(`last_call_unix`, 정수 초)을 바탕으로 재시작 직후 첫 호출 대기 시간을 셈한다.
/// 정수 초는 소수점 이하(예: `100.999s` → `101.000s` = `1ms`)를 버리므로 경과 초에서 1초를 보수적으로 빼서
/// 어떤 경우에도 `delay` 미만으로 짧게 쉬지 않도록 보장한다.
pub fn initial_pace_wait(last_call_unix: Option<u64>, now_unix: u64, delay: Duration) -> Duration {
    let Some(last) = last_call_unix else {
        return Duration::ZERO;
    };
    if last >= now_unix {
        return delay;
    }
    let conservative_elapsed_s = now_unix.saturating_sub(last).saturating_sub(1);
    delay.saturating_sub(Duration::from_secs(conservative_elapsed_s))
}

/// 밀리초 시각(`last_call_unix_ms`)이 있으면 정확한 경과 시간으로 첫 호출 대기 시간을 셈하고,
/// 정수 초(`last_call_unix`)만 있는 구버전 상태에서는 보수적 초 폴백(`initial_pace_wait`)을 쓴다.
pub fn initial_pace_wait_ms(
    last_call_unix_ms: Option<u64>,
    last_call_unix: Option<u64>,
    now_unix_ms: u64,
    delay: Duration,
) -> Duration {
    if let Some(last_ms) = last_call_unix_ms {
        if last_ms > now_unix_ms {
            return delay;
        }
        let elapsed = Duration::from_millis(now_unix_ms.saturating_sub(last_ms));
        return delay.saturating_sub(elapsed);
    }
    initial_pace_wait(last_call_unix, now_unix_ms / 1000, delay)
}

/// 장부(`fetch_ledger.jsonl`)에서 마지막 네트워크 호출(`http_status` 또는 `url`이 있는 줄)의 유닉스 초를 읽는다.
pub fn last_ledger_call_unix(text: &str) -> Option<u64> {
    let mut best: Option<u64> = None;
    for raw in text.lines() {
        let s = raw.trim();
        if s.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(s) else {
            continue;
        };
        let is_net = v.get("url").is_some_and(|x| !x.is_null())
            || v.get("http_status").is_some_and(|x| !x.is_null());
        if !is_net {
            continue;
        }
        if let Some(ts) = v.get("ts").and_then(Value::as_str).and_then(parse_kst) {
            best = Some(best.map_or(ts, |b| b.max(ts)));
        }
    }
    best
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub delay_ms: u64,
    pub paused_until: Option<String>,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub last_call_unix: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_call_unix_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PauseCheck {
    Clear,
    Paused { until: String, remaining_s: u64 },
}

pub fn pause_check(state: &State, now_unix: u64) -> Result<PauseCheck, String> {
    let Some(until) = &state.paused_until else {
        return Ok(PauseCheck::Clear);
    };
    let at = parse_kst(until).ok_or_else(|| format!("paused_until unreadable: {until}"))?;
    Ok(if at > now_unix {
        PauseCheck::Paused {
            until: until.clone(),
            remaining_s: at - now_unix,
        }
    } else {
        PauseCheck::Clear
    })
}

pub fn effective_delay_ms(cli_ms: u64, state: Option<&State>) -> u64 {
    state.map_or(cli_ms, |s| cli_ms.max(s.delay_ms))
}

pub fn throttled_state(now_unix: u64, current_delay_ms: u64) -> State {
    State {
        delay_ms: current_delay_ms.saturating_mul(2).max(1),
        paused_until: Some(kst_timestamp(now_unix.saturating_add(PAUSE_S))),
        updated_at: kst_timestamp(now_unix),
        last_call_unix: Some(now_unix),
        last_call_unix_ms: None,
    }
}

// ---------- 잠금 ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockInfo {
    pub pid: u32,
    pub token: String,
    pub started_at: String,
    pub started_unix: u64,
    pub heartbeat_at: String,
    pub heartbeat_unix: u64,
}

impl LockInfo {
    pub fn new(pid: u32, token: String, now_unix: u64) -> Self {
        Self {
            pid,
            token,
            started_at: kst_timestamp(now_unix),
            started_unix: now_unix,
            heartbeat_at: kst_timestamp(now_unix),
            heartbeat_unix: now_unix,
        }
    }

    pub fn beat(&self, now_unix: u64) -> Self {
        Self {
            heartbeat_at: kst_timestamp(now_unix),
            heartbeat_unix: now_unix,
            ..self.clone()
        }
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(self).map_err(|e| format!("lock encode: {e}"))
    }

    pub fn parse(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockAge {
    Live(u64),
    Stale(u64),
    /// 맥박도 수정 시각도 못 읽음 — 살아 있는 것으로 다룬다.
    Unknown,
}

/// 맥박(없으면 파일 수정 시각)이 600초보다 오래되면 낡은 잠금.
pub fn judge_lock(content: Option<&[u8]>, mtime_unix: Option<u64>, now_unix: u64) -> LockAge {
    let beat = content
        .and_then(LockInfo::parse)
        .map(|l| l.heartbeat_unix)
        .or(mtime_unix);
    match beat {
        None => LockAge::Unknown,
        Some(b) => {
            let age = now_unix.saturating_sub(b);
            if age > STALE_LOCK_S {
                LockAge::Stale(age)
            } else {
                LockAge::Live(age)
            }
        }
    }
}

// ---------- 장부 ----------

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LedgerLine {
    pub ts: String,
    pub key: Option<String>,
    pub job: Option<String>,
    pub source: Option<String>,
    pub tool: Option<String>,
    pub url: Option<String>,
    pub method: Option<String>,
    pub arguments: Value,
    pub http_status: Option<u16>,
    pub bytes: Option<u64>,
    pub sha256: Option<String>,
    pub elapsed_ms: u64,
    pub path: Option<String>,
    pub outcome: String,
    pub reason: Option<String>,
    pub attempt: u32,
}

impl LedgerLine {
    pub fn new(ts: String, outcome: Outcome) -> Self {
        Self {
            ts,
            key: None,
            job: None,
            source: None,
            tool: None,
            url: None,
            method: None,
            arguments: Value::Null,
            http_status: None,
            bytes: None,
            sha256: None,
            elapsed_ms: 0,
            path: None,
            outcome: outcome.as_str().into(),
            reason: None,
            attempt: 0,
        }
    }

    pub fn for_job(ts: String, outcome: Outcome, job: &Job) -> Self {
        let mut line = Self::new(ts, outcome);
        line.key = Some(job.key.clone());
        line.job = Some(job.job.clone());
        line.source = Some(job.source.name().into());
        line.path = Some(job.path.clone());
        match &job.source {
            Source::Lawmcp { tool, arguments } => {
                line.tool = Some(tool.clone());
                line.arguments = arguments.clone();
                line.method = Some(Method::Post.as_str().into());
            }
            Source::Lsw {
                method, url, form, ..
            } => {
                line.url = Some(url.clone());
                line.method = Some(method.as_str().into());
                line.arguments = form.clone().map_or(Value::Null, Value::String);
            }
            Source::Copy { from, .. } => line.url = Some(from.clone()),
        }
        line
    }

    pub fn with_body(mut self, body: &[u8]) -> Self {
        self.bytes = Some(body.len() as u64);
        self.sha256 = Some(sha256_hex(body));
        self
    }

    pub fn set(&mut self, outcome: Outcome, reason: Option<String>) {
        self.outcome = outcome.as_str().into();
        self.reason = reason;
    }

    pub fn to_json_line(&self) -> Result<String, String> {
        let mut s = serde_json::to_string(self).map_err(|e| format!("ledger encode: {e}"))?;
        s.push('\n');
        Ok(s)
    }
}

/// 장부에 남은 받은 사본 하나(같은 key의 마지막 `ok`·`skip_have`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Have {
    pub path: String,
    pub sha256: String,
    pub bytes: Option<u64>,
}

/// 장부 줄을 관대하게 읽는다: 빈 줄은 건너뛰고, 객체가 아닌 줄(끊긴 끝 줄 등)은 센다.
pub fn ledger_values(text: &str) -> (Vec<Value>, usize) {
    let mut values = Vec::new();
    let mut unparsed = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        match serde_json::from_str::<Value>(line) {
            Ok(v) if v.is_object() => values.push(v),
            _ => unparsed += 1,
        }
    }
    (values, unparsed)
}

fn have_parts(path: Option<&str>, sha256: Option<&str>, bytes: Option<u64>) -> Option<Have> {
    Some(Have {
        path: path?.to_string(),
        sha256: sha256?.to_string(),
        bytes,
    })
}

/// key마다 마지막 판정 줄(`ok`·`skip_have`·`missing`·`fail`). 이어받기에 쓴다.
#[derive(Debug, Default, Clone)]
pub struct LedgerIndex {
    last: BTreeMap<String, Option<Have>>,
}

impl LedgerIndex {
    pub fn from_text(text: &str) -> (Self, usize) {
        let (values, unparsed) = ledger_values(text);
        let mut index = Self::default();
        for v in &values {
            index.observe(v);
        }
        (index, unparsed)
    }

    fn observe_parts(&mut self, key: &str, outcome: Option<Outcome>, have: Option<Have>) {
        match outcome {
            Some(Outcome::Ok | Outcome::SkipHave) => {
                self.last.insert(key.to_string(), have);
            }
            Some(Outcome::Missing | Outcome::Fail) => {
                self.last.insert(key.to_string(), None);
            }
            _ => {}
        }
    }

    pub fn observe(&mut self, v: &Value) {
        let Some(key) = v.get("key").and_then(Value::as_str) else {
            return;
        };
        let outcome = v
            .get("outcome")
            .and_then(Value::as_str)
            .and_then(Outcome::parse);
        let have = have_parts(
            v.get("path").and_then(Value::as_str),
            v.get("sha256").and_then(Value::as_str),
            v.get("bytes").and_then(Value::as_u64),
        );
        self.observe_parts(key, outcome, have);
    }

    pub fn observe_line(&mut self, line: &LedgerLine) {
        let Some(key) = &line.key else {
            return;
        };
        let have = have_parts(line.path.as_deref(), line.sha256.as_deref(), line.bytes);
        self.observe_parts(key, Outcome::parse(&line.outcome), have);
    }

    pub fn have(&self, key: &str) -> Option<&Have> {
        self.last.get(key).and_then(Option::as_ref)
    }
}

/// 장부의 사본과 지금 파일이 같아 부르지 않아도 되는가.
pub fn resume_matches(have: &Have, job_path: &str, file: &[u8]) -> bool {
    have.path == job_path
        && have.bytes.is_none_or(|b| b == file.len() as u64)
        && have.sha256 == sha256_hex(file)
}

/// `verify` 대상: key마다 마지막 `ok`·`skip_have` 줄. 칸이 빠진 줄은 문제로 돌려준다.
pub fn verify_targets(text: &str) -> (Vec<(String, Have)>, Vec<String>) {
    let (values, unparsed) = ledger_values(text);
    let mut last: BTreeMap<String, Option<Have>> = BTreeMap::new();
    for v in &values {
        let Some(key) = v.get("key").and_then(Value::as_str) else {
            continue;
        };
        let outcome = v
            .get("outcome")
            .and_then(Value::as_str)
            .and_then(Outcome::parse);
        if matches!(outcome, Some(Outcome::Ok | Outcome::SkipHave)) {
            let have = have_parts(
                v.get("path").and_then(Value::as_str),
                v.get("sha256").and_then(Value::as_str),
                v.get("bytes").and_then(Value::as_u64),
            );
            last.insert(key.to_string(), have);
        }
    }
    let mut targets = Vec::new();
    let mut problems = Vec::new();
    if unparsed > 0 {
        problems.push(format!("ledger: {unparsed} unparsed line(s)"));
    }
    for (key, have) in last {
        match have {
            Some(h) => targets.push((key, h)),
            None => problems.push(format!("{key}: ledger line lacks path or sha256")),
        }
    }
    (targets, problems)
}

/// 파일 하나를 장부와 맞춰 본다. 같으면 None.
pub fn check_file(have: &Have, file: Option<&[u8]>) -> Option<String> {
    let Some(bytes) = file else {
        return Some("file missing".into());
    };
    if let Some(expected) = have.bytes.filter(|b| *b != bytes.len() as u64) {
        return Some(format!("size {} != ledger {expected}", bytes.len()));
    }
    if sha256_hex(bytes) != have.sha256 {
        return Some("sha256 differs from ledger".into());
    }
    None
}

/// `status` 한 덩어리.
pub fn status_report(ledger: Option<&str>, state: Value, lock: Value) -> Value {
    let (values, unparsed) = ledger.map(ledger_values).unwrap_or_default();
    let mut outcomes: BTreeMap<String, u64> = BTreeMap::new();
    let mut jobs: BTreeMap<String, u64> = BTreeMap::new();
    for v in &values {
        let outcome = v.get("outcome").and_then(Value::as_str).unwrap_or("?");
        *outcomes.entry(outcome.to_string()).or_default() += 1;
        if let Some(job) = v.get("job").and_then(Value::as_str) {
            *jobs.entry(job.to_string()).or_default() += 1;
        }
    }
    let last_ts = values
        .last()
        .and_then(|v| v.get("ts"))
        .cloned()
        .unwrap_or(Value::Null);
    json!({
        "ledger_lines": values.len(),
        "unparsed_lines": unparsed,
        "outcomes": outcomes,
        "jobs": jobs,
        "last_ts": last_ts,
        "state": state,
        "lock": lock,
    })
}

// ---------- 끝 줄 ----------

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Stats {
    pub calls: u64,
    pub ok: u64,
    pub skip: u64,
    pub missing: u64,
    pub fail: u64,
    pub rejected: u64,
}

pub fn summary_line(s: &Stats, elapsed_s: u64, exit: Exit) -> String {
    format!(
        "calls={} ok={} skip={} missing={} fail={} rejected={} elapsed_s={elapsed_s} exit={}",
        s.calls,
        s.ok,
        s.skip,
        s.missing,
        s.fail,
        s.rejected,
        exit.code()
    )
}
