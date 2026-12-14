//! 실행부: 잠금·상태 파일·장부·호출 흐름. 판단은 crate 루트의 순수 함수에 맡긴다.
//! 원자적 쓰기와 ureq 설정은 형제 저장소 `kr-law-atlas/tools/lawfetch/src/runner.rs`를 본떴다.

use crate::{
    Exit, Job, LEDGER_FILE, LOCK_FILE, LedgerIndex, LedgerLine, LockAge, LockInfo, MAX_BODY_BYTES,
    MAX_FAIL_STREAK, MCP_ACCEPT, Method, Outcome, PauseCheck, RETRY_WAIT, STATE_FILE, Source,
    State, Stats, TransportFailure, Verdict, check_file, effective_delay_ms, first_chars,
    initial_pace_wait_ms, join_rel, judge, judge_lock, key_hint, kst_timestamp,
    last_ledger_call_unix, lsw_target, min_delay_ms, next_streak, pace_wait, parse_job,
    pause_check, resume_matches, rpc_body, sha256_hex, status_report, throttled_state,
    validate_rel_path, verify_targets,
};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use ureq::tls::{TlsConfig, TlsProvider};

/// 긴 대기는 이 길이로 끊어 맥박을 고치고 멈춤 파일을 본다.
const WAIT_SLICE: Duration = Duration::from_secs(60);

// ---------- 바꿔 끼우는 부분 ----------

pub trait Clock {
    fn monotonic(&self) -> Duration;
    fn now_unix(&self) -> u64;
    fn now_unix_ms(&self) -> u64 {
        self.now_unix().saturating_mul(1000)
    }
    fn sleep(&mut self, duration: Duration);
}

pub struct RealClock(Instant);

impl Default for RealClock {
    fn default() -> Self {
        Self(Instant::now())
    }
}

impl Clock for RealClock {
    fn monotonic(&self) -> Duration {
        self.0.elapsed()
    }
    fn now_unix(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
    fn now_unix_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
    }
    fn sleep(&mut self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: Method,
    pub url: String,
    pub content_type: Option<&'static str>,
    pub accept: Option<&'static str>,
    pub body: Option<Vec<u8>>,
}

pub trait Transport {
    /// HTTP 상태와 받은 바이트 그대로. 연결·제한시간 문제만 `Err`.
    fn send(&mut self, request: &HttpRequest) -> Result<(u16, Vec<u8>), TransportFailure>;
}

pub struct Http(ureq::Agent);

impl Http {
    pub fn new(timeout_s: u64) -> Result<Self, String> {
        if timeout_s == 0 {
            return Err("timeout-s must be positive".into());
        }
        let config = ureq::Agent::config_builder()
            .tls_config(
                TlsConfig::builder()
                    .provider(TlsProvider::NativeTls)
                    .build(),
            )
            .timeout_global(Some(Duration::from_secs(timeout_s)))
            .http_status_as_error(false)
            .max_redirects(0)
            .proxy(None)
            .build();
        Ok(Self(config.new_agent()))
    }
}

fn transport_failure(e: ureq::Error) -> TransportFailure {
    let retryable = !matches!(
        e,
        ureq::Error::BadUri(_) | ureq::Error::RequireHttpsOnly(_) | ureq::Error::InvalidProxyUrl
    );
    TransportFailure {
        retryable,
        reason: first_chars(&format!("transport: {e}"), 200),
    }
}

impl Transport for Http {
    fn send(&mut self, r: &HttpRequest) -> Result<(u16, Vec<u8>), TransportFailure> {
        let result = match r.method {
            Method::Get => {
                let mut b = self.0.get(r.url.as_str());
                if let Some(accept) = r.accept {
                    b = b.header("Accept", accept);
                }
                b.call()
            }
            Method::Post => {
                let mut b = self.0.post(r.url.as_str());
                if let Some(ct) = r.content_type {
                    b = b.header("Content-Type", ct);
                }
                if let Some(accept) = r.accept {
                    b = b.header("Accept", accept);
                }
                b.send(r.body.as_deref().unwrap_or(&[]))
            }
        };
        let mut response = result.map_err(transport_failure)?;
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(MAX_BODY_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| TransportFailure {
                retryable: true,
                reason: first_chars(&format!("body read: {e}"), 200),
            })?;
        if bytes.len() as u64 > MAX_BODY_BYTES {
            return Err(TransportFailure {
                retryable: false,
                reason: format!("body exceeds {MAX_BODY_BYTES} bytes"),
            });
        }
        Ok((status, bytes))
    }
}

pub trait Disk {
    /// 없으면 `Ok(None)`.
    fn read(&self, path: &Path) -> io::Result<Option<Vec<u8>>>;
    /// 임시 파일 → 이름 바꾸기. 부모 폴더는 만든다.
    fn write_atomic(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()>;
    /// 새로 만들기만. 이미 있으면 `Ok(false)`.
    fn create_new(&mut self, path: &Path, bytes: &[u8]) -> io::Result<bool>;
    /// 열어 덧붙이고 닫는다.
    fn append(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()>;
    /// 없으면 그냥 성공.
    fn remove(&mut self, path: &Path) -> io::Result<()>;
    fn exists(&self, path: &Path) -> bool;
    fn modified_unix(&self, path: &Path) -> Option<u64>;
    fn create_dir_all(&mut self, path: &Path) -> io::Result<()>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct RealDisk;

static TEMP_ID: AtomicU64 = AtomicU64::new(0);

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

impl Disk for RealDisk {
    fn read(&self, path: &Path) -> io::Result<Option<Vec<u8>>> {
        match fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn write_atomic(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "path has no parent"))?;
        fs::create_dir_all(parent)?;
        for _ in 0..100 {
            let serial = TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let temp = parent.join(format!(".lawpro-fetch-{}-{serial}.tmp", std::process::id()));
            let mut file = match OpenOptions::new().write(true).create_new(true).open(&temp) {
                Ok(f) => f,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            };
            let guard = Temp(temp);
            // Windows에서는 이름 바꾸기 전에 손잡이를 닫아야 한다(쓰기 실패여도).
            let written = file.write_all(bytes).and_then(|()| file.sync_all());
            drop(file);
            written?;
            fs::rename(&guard.0, path)?;
            return Ok(());
        }
        Err(io::Error::other("could not allocate a temporary file"))
    }

    fn create_new(&mut self, path: &Path, bytes: &[u8]) -> io::Result<bool> {
        let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(false),
            Err(e) => return Err(e),
        };
        let written = file.write_all(bytes).and_then(|()| file.sync_all());
        drop(file);
        if let Err(e) = written {
            let _ = fs::remove_file(path);
            return Err(e);
        }
        Ok(true)
    }

    fn append(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        file.write_all(bytes)?;
        file.flush()
    }

    fn remove(&mut self, path: &Path) -> io::Result<()> {
        match fs::remove_file(path) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn modified_unix(&self, path: &Path) -> Option<u64> {
        let modified = fs::metadata(path).ok()?.modified().ok()?;
        Some(modified.duration_since(UNIX_EPOCH).ok()?.as_secs())
    }

    fn create_dir_all(&mut self, path: &Path) -> io::Result<()> {
        fs::create_dir_all(path)
    }
}

// ---------- 설정과 결과 ----------

#[derive(Debug, Clone)]
pub struct Config {
    pub upstream: PathBuf,
    pub jobs: Vec<PathBuf>,
    pub delay_ms: u64,
    pub timeout_s: u64,
    pub max_calls: Option<u64>,
    pub stop_file: Option<PathBuf>,
    pub endpoint: String,
    pub lsw_base: String,
}

#[derive(Debug, Clone)]
pub struct RunReport {
    pub stats: Stats,
    pub exit: Exit,
    pub message: Option<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug)]
struct End {
    exit: Exit,
    note: Option<String>,
}

impl End {
    fn done() -> Self {
        Self {
            exit: Exit::Done,
            note: None,
        }
    }
    fn with(exit: Exit, note: impl Into<String>) -> Self {
        Self {
            exit,
            note: Some(note.into()),
        }
    }
}

type Flow<T> = Result<T, End>;

fn input_err(context: &str) -> impl Fn(io::Error) -> End + '_ {
    move |e| End::with(Exit::Input, format!("{context}: {e}"))
}

fn fatal(context: &str) -> impl Fn(io::Error) -> End + '_ {
    move |e| End::with(Exit::Failures, format!("{context}: {e}"))
}

enum Item {
    Job(Job),
    Rejected { key: Option<String>, reason: String },
}

fn load_items<D: Disk>(cfg: &Config, d: &D) -> Flow<Vec<Item>> {
    let mut items = Vec::new();
    for file in &cfg.jobs {
        let shown = file.display().to_string();
        let bytes = d
            .read(file)
            .map_err(input_err(&shown))?
            .ok_or_else(|| End::with(Exit::Input, format!("jobs file not found: {shown}")))?;
        let text = String::from_utf8(bytes)
            .map_err(|_| End::with(Exit::Input, format!("jobs file is not UTF-8: {shown}")))?;
        let body = text.strip_prefix('\u{feff}').unwrap_or(&text);
        for (i, line) in body.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            items.push(match parse_job(line) {
                Ok(job) => Item::Job(job),
                Err(reason) => Item::Rejected {
                    key: key_hint(line),
                    reason: format!("{shown}:{}: {reason}", i + 1),
                },
            });
        }
    }
    Ok(items)
}

// ---------- 잠금 ----------

fn acquire_lock<C: Clock, D: Disk>(
    root: &Path,
    c: &C,
    d: &mut D,
) -> Flow<(LockInfo, Option<String>)> {
    let path = root.join(LOCK_FILE);
    let now = c.now_unix();
    let pid = std::process::id();
    let me = LockInfo::new(
        pid,
        format!("{pid}-{now}-{}", c.monotonic().as_nanos()),
        now,
    );
    let bytes = me.to_bytes().map_err(|m| End::with(Exit::Failures, m))?;
    let shown = path.display().to_string();
    if d.create_new(&path, &bytes).map_err(input_err(&shown))? {
        return Ok((me, None));
    }
    let Some(existing) = d.read(&path).map_err(input_err(&shown))? else {
        // 읽기 전에 사라졌으면 한 번만 다시 잡아 본다.
        return if d.create_new(&path, &bytes).map_err(input_err(&shown))? {
            Ok((me, None))
        } else {
            Err(End::with(Exit::Input, format!("lock contended: {shown}")))
        };
    };
    match judge_lock(Some(&existing), d.modified_unix(&path), now) {
        LockAge::Live(age) => Err(End::with(
            Exit::Input,
            format!("another collector holds {shown} (heartbeat {age}s ago)"),
        )),
        LockAge::Unknown => Err(End::with(
            Exit::Input,
            format!("lock unreadable and age unknown: {shown}"),
        )),
        LockAge::Stale(age) => {
            // 낡다고 본 그 내용일 때만 지운다. 다른 수집기가 먼저 넘겨받았으면 물러선다.
            if d.read(&path).map_err(input_err(&shown))?.as_deref() != Some(existing.as_slice()) {
                return Err(End::with(
                    Exit::Input,
                    format!("lock changed during takeover: {shown}"),
                ));
            }
            d.remove(&path).map_err(input_err(&shown))?;
            if !d.create_new(&path, &bytes).map_err(input_err(&shown))? {
                return Err(End::with(
                    Exit::Input,
                    format!("lock taken by another collector during takeover: {shown}"),
                ));
            }
            let previous = first_chars(&String::from_utf8_lossy(&existing), 200);
            Ok((
                me,
                Some(format!("stale lock ({age}s since heartbeat): {previous}")),
            ))
        }
    }
}

/// 잠금이 아직 내 것일 때만 지운다.
fn release_lock<D: Disk>(d: &mut D, root: &Path, lock: &LockInfo) -> Option<String> {
    let path = root.join(LOCK_FILE);
    match d.read(&path) {
        Ok(Some(b)) if LockInfo::parse(&b).is_some_and(|l| l.token == lock.token) => d
            .remove(&path)
            .err()
            .map(|e| format!("lock remove failed: {e}")),
        Ok(_) => Some("lock is no longer ours; left in place".into()),
        Err(e) => Some(format!("lock read failed: {e}")),
    }
}

// ---------- 실행 ----------

pub fn run<T: Transport, C: Clock, D: Disk>(
    cfg: &Config,
    t: &mut T,
    c: &mut C,
    d: &mut D,
) -> RunReport {
    let started = c.monotonic();
    let mut stats = Stats::default();
    let end = match run_flow(cfg, t, c, d, &mut stats) {
        Ok(end) | Err(end) => end,
    };
    let elapsed = c.monotonic().saturating_sub(started);
    RunReport {
        stats,
        exit: end.exit,
        message: end.note,
        elapsed_ms: u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
    }
}

fn run_flow<T: Transport, C: Clock, D: Disk>(
    cfg: &Config,
    t: &mut T,
    c: &mut C,
    d: &mut D,
    stats: &mut Stats,
) -> Flow<End> {
    let floor = min_delay_ms(&cfg.endpoint, &cfg.lsw_base);
    if cfg.delay_ms < floor {
        return Err(End::with(
            Exit::Input,
            format!("delay-ms must be at least {floor} for law.go.kr"),
        ));
    }
    if cfg.timeout_s == 0 {
        return Err(End::with(Exit::Input, "timeout-s must be positive"));
    }
    if cfg.jobs.is_empty() {
        return Err(End::with(Exit::Input, "at least one --jobs is required"));
    }
    let items = load_items(cfg, d)?;
    let root = cfg.upstream.clone();
    d.create_dir_all(&root)
        .map_err(input_err(&root.display().to_string()))?;
    let (lock, takeover) = acquire_lock(&root, c, d)?;
    let token = lock.clone();
    let mut end = {
        let mut session = Session {
            cfg,
            t,
            c,
            d: &mut *d,
            root: root.clone(),
            lock,
            delay: Duration::ZERO,
            last_end: None,
            initial_wait: Duration::ZERO,
            state_delay_ms: None,
            stats,
            index: LedgerIndex::default(),
            ledger_newline: false,
            attempted: BTreeSet::new(),
            streak: 0,
            rpc_id: 0,
        };
        match session.process(items, takeover) {
            Ok(end) | Err(end) => end,
        }
    };
    if let Some(problem) = release_lock(d, &root, &token) {
        end.note = Some(match end.note {
            Some(n) => format!("{n}; {problem}"),
            None => problem,
        });
    }
    Ok(end)
}

enum Fetched {
    Stopped(End),
    Done(Outcome),
}

enum Called {
    Stopped(End),
    Reply(Result<(u16, Vec<u8>), TransportFailure>, u64),
}

struct Session<'a, T, C, D> {
    cfg: &'a Config,
    t: &'a mut T,
    c: &'a mut C,
    d: &'a mut D,
    root: PathBuf,
    lock: LockInfo,
    delay: Duration,
    last_end: Option<Duration>,
    initial_wait: Duration,
    state_delay_ms: Option<u64>,
    stats: &'a mut Stats,
    index: LedgerIndex,
    ledger_newline: bool,
    attempted: BTreeSet<String>,
    streak: u32,
    rpc_id: u64,
}

impl<T: Transport, C: Clock, D: Disk> Session<'_, T, C, D> {
    fn process(&mut self, items: Vec<Item>, takeover: Option<String>) -> Flow<End> {
        let ledger = self.root.join(LEDGER_FILE);
        let text = self
            .d
            .read(&ledger)
            .map_err(fatal("ledger read"))?
            .unwrap_or_default();
        // 끊긴 끝 줄에 이어 쓰지 않도록, 줄바꿈으로 안 끝났으면 다음 덧붙임 앞에 하나 넣는다.
        self.ledger_newline = !text.is_empty() && !text.ends_with(b"\n");
        self.index = LedgerIndex::from_text(&String::from_utf8_lossy(&text)).0;
        if let Some(reason) = takeover {
            let mut line = LedgerLine::new(self.ts(), Outcome::LockTakeover);
            line.path = Some(LOCK_FILE.into());
            line.reason = Some(reason);
            self.append(&line)?;
        }
        let state = self.read_state()?;
        if let Some(s) = &state {
            match pause_check(s, self.c.now_unix()).map_err(|m| End::with(Exit::Input, m))? {
                PauseCheck::Paused { until, remaining_s } => {
                    return Ok(End::with(
                        Exit::Throttled,
                        format!("paused until {until} ({remaining_s}s left); no calls made"),
                    ));
                }
                PauseCheck::Clear => {}
            }
        }
        self.delay = Duration::from_millis(effective_delay_ms(self.cfg.delay_ms, state.as_ref()));
        self.state_delay_ms = state.as_ref().map(|s| s.delay_ms);
        let last_unix_ms = state.as_ref().and_then(|s| s.last_call_unix_ms);
        let last_unix = state
            .as_ref()
            .and_then(|s| s.last_call_unix)
            .or_else(|| last_ledger_call_unix(&String::from_utf8_lossy(&text)));
        self.initial_wait =
            initial_pace_wait_ms(last_unix_ms, last_unix, self.c.now_unix_ms(), self.delay);
        for item in items {
            if self.stop_file_present() {
                return Ok(End::with(Exit::Done, "stop-file present"));
            }
            match item {
                Item::Rejected { key, reason } => self.reject(key, reason)?,
                Item::Job(job) => {
                    if let Some(end) = self.handle(&job)? {
                        return Ok(end);
                    }
                }
            }
        }
        Ok(End::done())
    }

    fn read_state(&self) -> Flow<Option<State>> {
        let path = self.root.join(STATE_FILE);
        let Some(bytes) = self.d.read(&path).map_err(input_err("state file"))? else {
            return Ok(None);
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| End::with(Exit::Input, format!("state file unreadable: {e}")))
    }

    fn ts(&self) -> String {
        kst_timestamp(self.c.now_unix())
    }

    fn stop_file_present(&self) -> bool {
        self.cfg
            .stop_file
            .as_deref()
            .is_some_and(|p| self.d.exists(p))
    }

    fn append(&mut self, line: &LedgerLine) -> Flow<()> {
        let mut text = line
            .to_json_line()
            .map_err(|m| End::with(Exit::Failures, m))?;
        if self.ledger_newline {
            text.insert(0, '\n');
        }
        self.d
            .append(&self.root.join(LEDGER_FILE), text.as_bytes())
            .map_err(fatal("ledger append"))?;
        self.ledger_newline = false;
        self.index.observe_line(line);
        Ok(())
    }

    fn reject(&mut self, key: Option<String>, reason: String) -> Flow<()> {
        self.stats.rejected += 1;
        let mut line = LedgerLine::new(self.ts(), Outcome::Rejected);
        line.key = key;
        line.reason = Some(reason);
        self.append(&line)
    }

    fn finish(
        &mut self,
        mut line: LedgerLine,
        outcome: Outcome,
        reason: Option<String>,
    ) -> Flow<Outcome> {
        line.set(outcome, reason);
        match outcome {
            Outcome::Ok => self.stats.ok += 1,
            Outcome::SkipHave => self.stats.skip += 1,
            Outcome::Missing => self.stats.missing += 1,
            Outcome::Fail => self.stats.fail += 1,
            _ => {}
        }
        self.append(&line)?;
        Ok(outcome)
    }

    fn handle(&mut self, job: &Job) -> Flow<Option<End>> {
        let target = join_rel(&self.root, &job.path);
        // 읽기 오류면 이어받지 않고 다시 받는다.
        let resumable = self.index.have(&job.key).cloned().and_then(|have| {
            let bytes = self.d.read(&target).ok().flatten()?;
            resume_matches(&have, &job.path, &bytes).then_some(bytes)
        });
        if let Some(bytes) = resumable {
            let line = LedgerLine::for_job(self.ts(), Outcome::SkipHave, job).with_body(&bytes);
            let outcome = self.finish(line, Outcome::SkipHave, None)?;
            self.streak = next_streak(self.streak, outcome);
            return Ok(None);
        }
        if !self.attempted.insert(job.key.clone()) {
            self.reject(
                Some(job.key.clone()),
                "duplicate key in this run; already attempted without ok".into(),
            )?;
            return Ok(None);
        }
        let outcome = match &job.source {
            Source::Copy { from, sha256 } => self.copy(job, from, sha256.as_deref())?,
            _ => match self.fetch(job)? {
                Fetched::Stopped(end) => return Ok(Some(end)),
                Fetched::Done(outcome) => outcome,
            },
        };
        self.streak = next_streak(self.streak, outcome);
        if self.streak >= MAX_FAIL_STREAK {
            return Ok(Some(End::with(
                Exit::Failures,
                format!("{} consecutive failures", self.streak),
            )));
        }
        Ok(None)
    }

    fn copy(&mut self, job: &Job, from: &str, expected: Option<&str>) -> Flow<Outcome> {
        let mut line = LedgerLine::for_job(self.ts(), Outcome::Ok, job);
        line.attempt = 1;
        let bytes = match self.d.read(Path::new(from)) {
            Ok(Some(b)) => b,
            Ok(None) => {
                return self.finish(line, Outcome::Fail, Some("copy_from not found".into()));
            }
            Err(e) => {
                return self.finish(line, Outcome::Fail, Some(format!("copy_from read: {e}")));
            }
        };
        let line = line.with_body(&bytes);
        if expected.is_some_and(|h| h != sha256_hex(&bytes)) {
            return self.finish(line, Outcome::Fail, Some("copy_sha256 mismatch".into()));
        }
        if let Err(e) = self
            .d
            .write_atomic(&join_rel(&self.root, &job.path), &bytes)
        {
            return self.finish(line, Outcome::Fail, Some(format!("write: {e}")));
        }
        self.finish(line, Outcome::Ok, None)
    }

    fn request(&mut self, job: &Job) -> Flow<HttpRequest> {
        match &job.source {
            Source::Lawmcp { tool, arguments } => {
                self.rpc_id += 1;
                Ok(HttpRequest {
                    method: Method::Post,
                    url: self.cfg.endpoint.clone(),
                    content_type: Some("application/json"),
                    accept: Some(MCP_ACCEPT),
                    body: Some(rpc_body(self.rpc_id, tool, arguments)),
                })
            }
            Source::Lsw {
                method, url, form, ..
            } => Ok(HttpRequest {
                method: *method,
                url: lsw_target(url, &self.cfg.lsw_base).map_err(|m| End::with(Exit::Input, m))?,
                content_type: form.as_ref().map(|_| "application/x-www-form-urlencoded"),
                accept: None,
                body: form.as_ref().map(|f| f.clone().into_bytes()),
            }),
            Source::Copy { .. } => Err(End::with(Exit::Failures, "copy job has no request")),
        }
    }

    /// 바깥 호출 앞 관문: max-calls·stop-file.
    fn gate(&self) -> Option<End> {
        if let Some(n) = self.cfg.max_calls.filter(|n| self.stats.calls >= *n) {
            return Some(End::with(Exit::Done, format!("max-calls {n} reached")));
        }
        if self.stop_file_present() {
            return Some(End::with(Exit::Done, "stop-file present"));
        }
        None
    }

    fn heartbeat(&mut self) -> Flow<()> {
        let path = self.root.join(LOCK_FILE);
        let current = self.d.read(&path).map_err(fatal("lock read"))?;
        let ours = current
            .as_deref()
            .and_then(LockInfo::parse)
            .is_some_and(|l| l.token == self.lock.token);
        if !ours {
            return Err(End::with(
                Exit::Input,
                "lock lost: .fetch.lock no longer holds this collector's token",
            ));
        }
        self.lock = self.lock.beat(self.c.now_unix());
        let bytes = self
            .lock
            .to_bytes()
            .map_err(|m| End::with(Exit::Failures, m))?;
        self.d
            .write_atomic(&path, &bytes)
            .map_err(fatal("lock heartbeat"))
    }

    /// 긴 대기는 잘라서 맥박을 고치고 멈춤 파일을 본다.
    fn wait(&mut self, total: Duration) -> Flow<Option<End>> {
        let mut left = total;
        while !left.is_zero() {
            let step = left.min(WAIT_SLICE);
            self.c.sleep(step);
            left = left.saturating_sub(step);
            if !left.is_zero() {
                self.heartbeat()?;
                if self.stop_file_present() {
                    return Ok(Some(End::with(Exit::Done, "stop-file present")));
                }
            }
        }
        Ok(None)
    }

    fn call(&mut self, request: &HttpRequest) -> Flow<Called> {
        let wait = if self.last_end.is_none() {
            let w = self.initial_wait;
            self.initial_wait = Duration::ZERO;
            w
        } else {
            pace_wait(self.last_end, self.c.monotonic(), self.delay)
        };
        if let Some(end) = self.wait(wait)? {
            return Ok(Called::Stopped(end));
        }
        self.stats.calls += 1;
        let start = self.c.monotonic();
        let reply = self.t.send(request);
        let end = self.c.monotonic();
        self.last_end = Some(end);
        self.persist_last_call();
        let elapsed = u64::try_from(end.saturating_sub(start).as_millis()).unwrap_or(u64::MAX);
        self.heartbeat()?;
        Ok(Called::Reply(reply, elapsed))
    }

    fn persist_last_call(&mut self) {
        if self.delay.is_zero() {
            return;
        }
        let now_ms = self.c.now_unix_ms();
        let now = now_ms / 1000;
        let delay_ms = self
            .state_delay_ms
            .unwrap_or_else(|| u64::try_from(self.delay.as_millis()).unwrap_or(u64::MAX));
        let st = State {
            delay_ms,
            paused_until: None,
            updated_at: kst_timestamp(now),
            last_call_unix: Some(now),
            last_call_unix_ms: Some(now_ms),
        };
        if let Ok(bytes) = serde_json::to_vec_pretty(&st) {
            let _ = self.d.write_atomic(&self.root.join(STATE_FILE), &bytes);
        }
    }

    fn fetch(&mut self, job: &Job) -> Flow<Fetched> {
        let mut attempt = 1;
        loop {
            if let Some(end) = self.gate() {
                return Ok(Fetched::Stopped(end));
            }
            let request = self.request(job)?;
            let (reply, elapsed_ms) = match self.call(&request)? {
                Called::Reply(reply, elapsed_ms) => (reply, elapsed_ms),
                Called::Stopped(end) => return Ok(Fetched::Stopped(end)),
            };
            let verdict = judge(&job.source, reply.as_ref().map(|(s, b)| (*s, b.as_slice())));
            let mut line = LedgerLine::for_job(self.ts(), Outcome::Ok, job);
            line.url = Some(request.url.clone());
            line.method = Some(request.method.as_str().into());
            line.elapsed_ms = elapsed_ms;
            line.attempt = attempt;
            let body = match reply {
                Ok((status, body)) => {
                    line.http_status = Some(status);
                    line = line.with_body(&body);
                    body
                }
                Err(_) => Vec::new(),
            };
            match verdict {
                Verdict::Retry(reason) if attempt == 1 => {
                    line.set(Outcome::Retry, Some(reason));
                    self.append(&line)?;
                    if let Some(end) = self.wait(RETRY_WAIT)? {
                        return Ok(Fetched::Stopped(end));
                    }
                    attempt = 2;
                }
                Verdict::Retry(reason) => {
                    let reason = format!("retry exhausted: {reason}");
                    return self
                        .finish(line, Outcome::Fail, Some(reason))
                        .map(Fetched::Done);
                }
                Verdict::Throttle(reason) => return self.throttle(line, reason),
                Verdict::Ok => {
                    if let Err(e) = self.d.write_atomic(&join_rel(&self.root, &job.path), &body) {
                        return self
                            .finish(line, Outcome::Fail, Some(format!("write: {e}")))
                            .map(Fetched::Done);
                    }
                    return self.finish(line, Outcome::Ok, None).map(Fetched::Done);
                }
                Verdict::Missing {
                    reason,
                    rejected_file,
                } => {
                    let path = if rejected_file {
                        format!("{}.rejected", job.path)
                    } else {
                        job.path.clone()
                    };
                    if let Err(e) = self.d.write_atomic(&join_rel(&self.root, &path), &body) {
                        return self
                            .finish(line, Outcome::Fail, Some(format!("write: {e}")))
                            .map(Fetched::Done);
                    }
                    line.path = Some(path);
                    return self
                        .finish(line, Outcome::Missing, Some(reason))
                        .map(Fetched::Done);
                }
                Verdict::Fail(reason) => {
                    return self
                        .finish(line, Outcome::Fail, Some(reason))
                        .map(Fetched::Done);
                }
            }
        }
    }

    /// 상태 파일을 먼저 쓰고 장부에 적은 뒤 종료 4.
    fn throttle(&mut self, mut line: LedgerLine, reason: String) -> Flow<Fetched> {
        let current = u64::try_from(self.delay.as_millis()).unwrap_or(u64::MAX);
        let now_ms = self.c.now_unix_ms();
        let mut state = throttled_state(now_ms / 1000, current);
        state.last_call_unix_ms = Some(now_ms);
        let written = serde_json::to_vec_pretty(&state)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                self.d
                    .write_atomic(&self.root.join(STATE_FILE), &bytes)
                    .map_err(|e| e.to_string())
            });
        line.set(Outcome::Throttled, Some(reason.clone()));
        self.append(&line)?;
        let mut note = format!(
            "throttled ({reason}); paused until {} with delay_ms {}",
            state.paused_until.as_deref().unwrap_or("?"),
            state.delay_ms
        );
        if let Err(e) = written {
            note.push_str(&format!("; state file write failed: {e}"));
        }
        Ok(Fetched::Stopped(End::with(Exit::Throttled, note)))
    }
}

// ---------- verify·status ----------

/// 장부의 `ok`·`skip_have`(key마다 마지막) 파일을 맞춰 본다. 돌려주는 값: (본 수, 문제 줄).
pub fn verify<D: Disk>(d: &D, upstream: &Path) -> Result<(usize, Vec<String>), String> {
    let ledger = upstream.join(LEDGER_FILE);
    let text = d
        .read(&ledger)
        .map_err(|e| format!("ledger read: {e}"))?
        .ok_or_else(|| format!("ledger not found: {}", ledger.display()))?;
    let (targets, mut problems) = verify_targets(&String::from_utf8_lossy(&text));
    for (key, have) in &targets {
        if let Err(m) = validate_rel_path(&have.path) {
            problems.push(format!("{key} {}: {m}", have.path));
            continue;
        }
        let problem = match d.read(&join_rel(upstream, &have.path)) {
            Ok(file) => check_file(have, file.as_deref()),
            Err(e) => Some(format!("read: {e}")),
        };
        if let Some(p) = problem {
            problems.push(format!("{key} {}: {p}", have.path));
        }
    }
    Ok((targets.len(), problems))
}

fn json_file<D: Disk>(d: &D, path: &Path) -> Value {
    match d.read(path) {
        Ok(None) => Value::Null,
        Ok(Some(bytes)) => serde_json::from_slice(&bytes)
            .unwrap_or_else(|e| Value::String(format!("unreadable: {e}"))),
        Err(e) => Value::String(format!("read failed: {e}")),
    }
}

pub fn status<D: Disk>(d: &D, upstream: &Path) -> Result<Value, String> {
    let ledger = d
        .read(&upstream.join(LEDGER_FILE))
        .map_err(|e| format!("ledger read: {e}"))?
        .map(|b| String::from_utf8_lossy(&b).into_owned());
    Ok(status_report(
        ledger.as_deref(),
        json_file(d, &upstream.join(STATE_FILE)),
        json_file(d, &upstream.join(LOCK_FILE)),
    ))
}
