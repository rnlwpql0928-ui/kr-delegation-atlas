//! 가짜 시계·가짜 네트워크·메모리 디스크로 실행 흐름을 본다(진짜 10초 대기 없이).

use lawpro_fetch::{
    Exit, LEDGER_FILE, LOCK_FILE, STATE_FILE, State, TransportFailure, parse_kst,
    runner::{Clock, Config, Disk, HttpRequest, Transport, run},
};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

const BASE_UNIX: u64 = 1_765_000_000;
const PAGE: &[u8] = b"<html><input id=\"ordinId\" value=\"1\"></html>";

struct FakeClock {
    now: Rc<Cell<Duration>>,
}

impl Clock for FakeClock {
    fn monotonic(&self) -> Duration {
        self.now.get()
    }
    fn now_unix(&self) -> u64 {
        BASE_UNIX + self.now.get().as_secs()
    }
    fn now_unix_ms(&self) -> u64 {
        BASE_UNIX
            .saturating_mul(1000)
            .saturating_add(u64::try_from(self.now.get().as_millis()).unwrap_or(u64::MAX))
    }
    fn sleep(&mut self, duration: Duration) {
        self.now.set(self.now.get() + duration);
    }
}

type Reply = Result<(u16, Vec<u8>), TransportFailure>;

struct FakeNet {
    now: Rc<Cell<Duration>>,
    replies: Vec<Reply>,
    seen: Vec<(Duration, HttpRequest)>,
    latency: Duration,
}

impl Transport for FakeNet {
    fn send(&mut self, request: &HttpRequest) -> Reply {
        self.seen.push((self.now.get(), request.clone()));
        self.now.set(self.now.get() + self.latency);
        if self.replies.is_empty() {
            Ok((200, PAGE.to_vec()))
        } else {
            self.replies.remove(0)
        }
    }
}

#[derive(Default)]
struct MemDisk {
    files: HashMap<PathBuf, Vec<u8>>,
}

impl Disk for MemDisk {
    fn read(&self, path: &Path) -> io::Result<Option<Vec<u8>>> {
        Ok(self.files.get(path).cloned())
    }
    fn write_atomic(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.files.insert(path.to_path_buf(), bytes.to_vec());
        Ok(())
    }
    fn create_new(&mut self, path: &Path, bytes: &[u8]) -> io::Result<bool> {
        if self.files.contains_key(path) {
            return Ok(false);
        }
        self.files.insert(path.to_path_buf(), bytes.to_vec());
        Ok(true)
    }
    fn append(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.files
            .entry(path.to_path_buf())
            .or_default()
            .extend_from_slice(bytes);
        Ok(())
    }
    fn remove(&mut self, path: &Path) -> io::Result<()> {
        self.files.remove(path);
        Ok(())
    }
    fn exists(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }
    fn modified_unix(&self, _path: &Path) -> Option<u64> {
        None
    }
    fn create_dir_all(&mut self, _path: &Path) -> io::Result<()> {
        Ok(())
    }
}

struct Rig {
    clock: FakeClock,
    net: FakeNet,
    disk: MemDisk,
    config: Config,
}

fn up() -> PathBuf {
    PathBuf::from("mem").join("상류 upstream")
}

fn lsw_line(key: &str, n: u32) -> String {
    json!({"key":key,"job":"fake","source":"lsw","method":"GET",
        "url":format!("https://www.law.go.kr/LSW/ordinInfoP.do?ordinSeq={n}"),
        "path":format!("ordin/{n}/page.html"),"expect":"id=\"ordinId\""})
    .to_string()
}

impl Rig {
    fn new(lines: &[String], delay_ms: u64) -> Self {
        let now = Rc::new(Cell::new(Duration::from_secs(1)));
        let mut disk = MemDisk::default();
        let jobs = PathBuf::from("mem").join("jobs.jsonl");
        disk.files
            .insert(jobs.clone(), lines.join("\n").into_bytes());
        Self {
            clock: FakeClock { now: now.clone() },
            net: FakeNet {
                now,
                replies: Vec::new(),
                seen: Vec::new(),
                latency: Duration::from_millis(40),
            },
            disk,
            config: Config {
                upstream: up(),
                jobs: vec![jobs],
                delay_ms,
                timeout_s: 5,
                max_calls: None,
                stop_file: None,
                endpoint: "http://127.0.0.1:1/lawmcp".into(),
                lsw_base: "http://127.0.0.1:1".into(),
            },
        }
    }

    fn go(&mut self) -> lawpro_fetch::runner::RunReport {
        run(&self.config, &mut self.net, &mut self.clock, &mut self.disk)
    }

    fn ledger(&self) -> Vec<Value> {
        let bytes = self
            .disk
            .files
            .get(&up().join(LEDGER_FILE))
            .cloned()
            .unwrap_or_default();
        String::from_utf8(bytes)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn outcomes(&self) -> Vec<String> {
        self.ledger()
            .iter()
            .map(|v| v["outcome"].as_str().unwrap().to_string())
            .collect()
    }
}

#[test]
fn pacing_with_fake_clock_keeps_300ms_between_starts() {
    let lines: Vec<String> = (1..=3).map(|n| lsw_line(&format!("k{n}"), n)).collect();
    let mut rig = Rig::new(&lines, 300);
    let report = rig.go();
    assert_eq!(report.exit, Exit::Done, "{:?}", report.message);
    assert_eq!(report.stats.calls, 3);
    let starts: Vec<Duration> = rig.net.seen.iter().map(|(t, _)| *t).collect();
    for pair in starts.windows(2) {
        assert!(
            pair[1] - pair[0] >= Duration::from_millis(300),
            "{starts:?}"
        );
    }
    assert_eq!(rig.outcomes(), ["ok", "ok", "ok"]);
    assert!(!rig.disk.files.contains_key(&up().join(LOCK_FILE)));
}

#[test]
fn state_delay_wins_over_smaller_cli_delay() {
    let lines: Vec<String> = (1..=2).map(|n| lsw_line(&format!("k{n}"), n)).collect();
    let mut rig = Rig::new(&lines, 300);
    let state = json!({"delay_ms":1500,"paused_until":null,"updated_at":"x"});
    rig.disk
        .files
        .insert(up().join(STATE_FILE), state.to_string().into_bytes());
    rig.go();
    let starts: Vec<Duration> = rig.net.seen.iter().map(|(t, _)| *t).collect();
    assert!(
        starts[1] - starts[0] >= Duration::from_millis(1500),
        "{starts:?}"
    );
}

#[test]
fn retry_once_after_500_then_ok() {
    let mut rig = Rig::new(&[lsw_line("k1", 1)], 0);
    rig.net.replies = vec![Ok((500, b"boom".to_vec())), Ok((200, PAGE.to_vec()))];
    let report = rig.go();
    assert_eq!(report.exit, Exit::Done);
    assert_eq!((report.stats.calls, report.stats.ok), (2, 1));
    assert_eq!(rig.outcomes(), ["retry", "ok"]);
    let gap = rig.net.seen[1].0 - rig.net.seen[0].0;
    assert!(gap >= Duration::from_secs(10), "{gap:?}");
    let ledger = rig.ledger();
    assert_eq!(ledger[0]["http_status"], 500);
    assert_eq!(ledger[0]["attempt"], 1);
    assert_eq!(ledger[1]["attempt"], 2);
}

#[test]
fn connection_failure_twice_is_fail() {
    let down = TransportFailure {
        retryable: true,
        reason: "transport: connection refused".into(),
    };
    let mut rig = Rig::new(&[lsw_line("k1", 1)], 0);
    rig.net.replies = vec![Err(down.clone()), Err(down)];
    let report = rig.go();
    assert_eq!(report.exit, Exit::Done);
    assert_eq!(report.stats.fail, 1);
    assert_eq!(rig.outcomes(), ["retry", "fail"]);
    assert!(!rig.disk.files.contains_key(&up().join("ordin/1/page.html")));
}

#[test]
fn traffic_text_throttles_and_doubles_delay() {
    let mut rig = Rig::new(&[lsw_line("k1", 1), lsw_line("k2", 2)], 700);
    rig.net.replies = vec![Ok((200, "일일 트래픽 한도 초과".as_bytes().to_vec()))];
    let report = rig.go();
    assert_eq!(report.exit, Exit::Throttled);
    assert_eq!(report.stats.calls, 1);
    let state: State = serde_json::from_slice(&rig.disk.files[&up().join(STATE_FILE)]).unwrap();
    assert_eq!(state.delay_ms, 1400);
    let until = parse_kst(state.paused_until.as_deref().unwrap()).unwrap();
    assert!(until >= BASE_UNIX + 600);
    assert_eq!(rig.outcomes(), ["throttled"]);
    assert!(!rig.disk.files.contains_key(&up().join(LOCK_FILE)));
}

#[test]
fn future_pause_means_zero_calls() {
    let mut rig = Rig::new(&[lsw_line("k1", 1)], 0);
    let until = lawpro_fetch::kst_timestamp(BASE_UNIX + 300);
    let state = json!({"delay_ms":4000,"paused_until":until,"updated_at":until});
    rig.disk
        .files
        .insert(up().join(STATE_FILE), state.to_string().into_bytes());
    let report = rig.go();
    assert_eq!(report.exit, Exit::Throttled);
    assert_eq!(report.stats.calls, 0);
    assert!(rig.net.seen.is_empty());
}

#[test]
fn max_calls_and_stop_file_end_normally() {
    let lines: Vec<String> = (1..=3).map(|n| lsw_line(&format!("k{n}"), n)).collect();
    let mut rig = Rig::new(&lines, 0);
    rig.config.max_calls = Some(2);
    let report = rig.go();
    assert_eq!(report.exit, Exit::Done);
    assert_eq!((report.stats.calls, report.stats.ok), (2, 2));

    let mut rig = Rig::new(&lines, 0);
    let stop = PathBuf::from("mem").join("STOP");
    rig.disk.files.insert(stop.clone(), Vec::new());
    rig.config.stop_file = Some(stop);
    let report = rig.go();
    assert_eq!(report.exit, Exit::Done);
    assert_eq!(report.stats.calls, 0);
}

#[test]
fn duplicate_key_in_one_run_is_called_once() {
    let mut rig = Rig::new(&[lsw_line("same", 1), lsw_line("same", 1)], 0);
    let report = rig.go();
    assert_eq!(
        (report.stats.calls, report.stats.ok, report.stats.skip),
        (1, 1, 1)
    );
    assert_eq!(rig.outcomes(), ["ok", "skip_have"]);
}

#[test]
fn lawmcp_request_shape() {
    let line = json!({"key":"m","job":"fake","source":"lawmcp","tool":"get_ordinance",
        "arguments":{"mst":"2112919"},"path":"ordin/m.json"})
    .to_string();
    let mut rig = Rig::new(&[line], 0);
    let envelope =
        br#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"{}"}]}}"#;
    rig.net.replies = vec![Ok((200, envelope.to_vec()))];
    let report = rig.go();
    assert_eq!(report.stats.ok, 1);
    let request = &rig.net.seen[0].1;
    assert_eq!(request.url, "http://127.0.0.1:1/lawmcp");
    assert_eq!(request.content_type, Some("application/json"));
    assert_eq!(request.accept, Some("application/json, text/event-stream"));
    let body: Value = serde_json::from_slice(request.body.as_deref().unwrap()).unwrap();
    assert_eq!(body["method"], "tools/call");
    assert_eq!(body["params"]["name"], "get_ordinance");
    assert_eq!(body["params"]["arguments"]["mst"], "2112919");
    assert_eq!(
        rig.disk.files[&up().join("ordin").join("m.json")],
        envelope.to_vec()
    );
}

#[test]
fn law_go_kr_target_refuses_fast_delay() {
    let mut rig = Rig::new(&[lsw_line("k1", 1)], 300);
    rig.config.lsw_base = lawpro_fetch::LSW_ORIGIN.into();
    let report = rig.go();
    assert_eq!(report.exit, Exit::Input);
    assert!(rig.net.seen.is_empty());
}

/// 첫 호출 직후 다른 수집기가 잠금을 넘겨받은 것처럼 보이게 하는 네트워크·디스크.
struct Thief {
    inner: FakeNet,
    stolen: Rc<Cell<bool>>,
}

impl Transport for Thief {
    fn send(&mut self, request: &HttpRequest) -> Reply {
        self.stolen.set(true);
        self.inner.send(request)
    }
}

struct StealingDisk {
    inner: MemDisk,
    stolen: Rc<Cell<bool>>,
}

const OTHER_LOCK: &[u8] = br#"{"pid":1,"token":"other","started_at":"x","started_unix":1,"heartbeat_at":"x","heartbeat_unix":1}"#;

impl Disk for StealingDisk {
    fn read(&self, path: &Path) -> io::Result<Option<Vec<u8>>> {
        if self.stolen.get() && path == up().join(LOCK_FILE) {
            return Ok(Some(OTHER_LOCK.to_vec()));
        }
        self.inner.read(path)
    }
    fn write_atomic(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.inner.write_atomic(path, bytes)
    }
    fn create_new(&mut self, path: &Path, bytes: &[u8]) -> io::Result<bool> {
        self.inner.create_new(path, bytes)
    }
    fn append(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.inner.append(path, bytes)
    }
    fn remove(&mut self, path: &Path) -> io::Result<()> {
        self.inner.remove(path)
    }
    fn exists(&self, path: &Path) -> bool {
        self.inner.exists(path)
    }
    fn modified_unix(&self, path: &Path) -> Option<u64> {
        self.inner.modified_unix(path)
    }
    fn create_dir_all(&mut self, path: &Path) -> io::Result<()> {
        self.inner.create_dir_all(path)
    }
}

#[test]
fn lost_lock_stops_with_exit_2_and_leaves_other_lock() {
    let mut rig = Rig::new(&[lsw_line("k1", 1), lsw_line("k2", 2)], 0);
    let stolen = Rc::new(Cell::new(false));
    let mut thief = Thief {
        inner: FakeNet {
            now: rig.net.now.clone(),
            replies: Vec::new(),
            seen: Vec::new(),
            latency: Duration::ZERO,
        },
        stolen: stolen.clone(),
    };
    let mut disk = StealingDisk {
        inner: std::mem::take(&mut rig.disk),
        stolen,
    };
    let report = run(&rig.config, &mut thief, &mut rig.clock, &mut disk);
    assert_eq!(report.exit, Exit::Input, "{:?}", report.message);
    assert_eq!(report.stats.calls, 1);
    assert!(report.message.unwrap_or_default().contains("lock"));
    // 남의 잠금으로 보이는 파일은 지우지 않는다.
    assert!(disk.inner.files.contains_key(&up().join(LOCK_FILE)));
}

#[test]
fn restart_respects_pacing_from_persisted_state() {
    let mut rig = Rig::new(&[lsw_line("k1", 1)], 2250);
    let r1 = rig.go();
    assert_eq!(r1.exit, Exit::Done);
    assert_eq!(r1.stats.calls, 1);
    let t1 = rig.net.seen[0].0;

    // Simulate a fresh process restart 1s later with a new job `k2`: must wait remaining >=1.25s.
    rig.clock.sleep(Duration::from_secs(1));
    let job_path = rig.config.jobs[0].clone();
    rig.disk
        .files
        .insert(job_path, format!("{}\n", lsw_line("k2", 2)).into_bytes());
    let r2 = rig.go();
    assert_eq!(r2.exit, Exit::Done);
    assert_eq!(r2.stats.calls, 1);
    let t2 = rig.net.seen[1].0;
    assert!(
        t2.saturating_sub(t1) >= Duration::from_millis(2250),
        "restart gap too short: t1={t1:?} t2={t2:?}"
    );
}

#[test]
fn restart_at_subsecond_boundary_respects_full_2250ms_pacing() {
    let mut rig = Rig::new(&[lsw_line("k1", 1)], 2250);
    rig.net.latency = Duration::ZERO;
    // Start and finish at 100.999s (worst-case subsecond boundary right before 101.000s).
    rig.clock.now.set(Duration::from_millis(100_999));
    let r1 = rig.go();
    assert_eq!(r1.exit, Exit::Done);
    assert_eq!(r1.stats.calls, 1);
    let t1 = rig.net.seen[0].0;

    // Verify fetch_state.json persists both last_call_unix and last_call_unix_ms.
    let st_bytes = rig.disk.files.get(&up().join(STATE_FILE)).unwrap();
    let st: State = serde_json::from_slice(st_bytes).unwrap();
    assert_eq!(st.last_call_unix, Some(BASE_UNIX + 100));
    assert_eq!(st.last_call_unix_ms, Some(BASE_UNIX * 1000 + 100_999));

    // Restart 1ms later at 101.000s: must wait 2,249ms so total spacing is >= 2,250ms.
    rig.clock.sleep(Duration::from_millis(1));
    let job_path = rig.config.jobs[0].clone();
    rig.disk
        .files
        .insert(job_path, format!("{}\n", lsw_line("k2", 2)).into_bytes());
    let r2 = rig.go();
    assert_eq!(r2.exit, Exit::Done);
    assert_eq!(r2.stats.calls, 1);
    let t2 = rig.net.seen[1].0;
    assert_eq!(
        t2.saturating_sub(t1),
        Duration::from_millis(2250),
        "subsecond restart gap wrong: t1={t1:?} t2={t2:?}"
    );
}

#[test]
fn restart_with_legacy_whole_second_state_uses_conservative_fallback() {
    let mut rig = Rig::new(&[lsw_line("k2", 2)], 2250);
    // Simulate a legacy fetch_state.json written at 100.999s containing ONLY last_call_unix.
    let legacy_json = json!({
        "delay_ms": 2250,
        "paused_until": null,
        "updated_at": "2026-12-14T10:00:00+09:00",
        "last_call_unix": BASE_UNIX + 100
    });
    rig.disk.files.insert(
        up().join(STATE_FILE),
        serde_json::to_vec_pretty(&legacy_json).unwrap(),
    );
    // Fresh process restarts at 101.000s (1ms after 100.999s): conservative fallback must wait >= 2,250ms.
    rig.clock.now.set(Duration::from_millis(101_000));
    let r = rig.go();
    assert_eq!(r.exit, Exit::Done);
    assert_eq!(r.stats.calls, 1);
    let t_call = rig.net.seen[0].0;
    assert!(
        t_call >= Duration::from_millis(101_000 + 2250),
        "legacy fallback under-waited: t_call={t_call:?}"
    );
}
