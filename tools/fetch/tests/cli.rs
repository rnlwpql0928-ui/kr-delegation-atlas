//! 실행 파일 + 127.0.0.1 흉내 서버 통합 시험. 바깥 서버는 부르지 않는다:
//! 모든 `run`은 `run_cli`를 거쳐 `--endpoint`·`--lsw-base`를 흉내 서버로 준다.
//! 흉내 서버 꼴은 형제 저장소 `kr-law-atlas/tools/lawfetch/tests/cli.rs`를 본떴다.

use lawpro_fetch::{LEDGER_FILE, LOCK_FILE, STATE_FILE, kst_timestamp, parse_kst, sha256_hex};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug)]
struct Hit {
    method: String,
    key: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
    at: Instant,
}

type Routes = Arc<Mutex<HashMap<String, VecDeque<(u16, Vec<u8>)>>>>;

struct Server {
    base: String,
    routes: Routes,
    hits: Arc<Mutex<Vec<Hit>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Server {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let routes: Routes = Arc::default();
        let hits = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (r, h, s) = (routes.clone(), hits.clone(), stop.clone());
        let worker = thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => serve(stream, &r, &h),
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(1))
                    }
                    Err(e) => panic!("accept: {e}"),
                }
            }
        });
        Self {
            base,
            routes,
            hits,
            stop,
            worker: Some(worker),
        }
    }

    /// 차례로 돌려줄 응답. 마지막 것은 계속 쓴다.
    fn route(&self, key: &str, replies: Vec<(u16, Vec<u8>)>) {
        self.routes
            .lock()
            .unwrap()
            .insert(key.to_string(), replies.into());
    }

    fn hits(&self) -> Vec<Hit> {
        self.hits.lock().unwrap().clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn serve(mut stream: TcpStream, routes: &Routes, hits: &Mutex<Vec<Hit>>) {
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap().to_string();
    let target = parts.next().unwrap().to_string();
    let mut headers = HashMap::new();
    loop {
        line.clear();
        reader.read_line(&mut line).unwrap();
        let t = line.trim_end();
        if t.is_empty() {
            break;
        }
        let (k, v) = t.split_once(':').unwrap();
        headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
    }
    let length: usize = headers
        .get("content-length")
        .map_or(0, |v| v.parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let at = Instant::now();
    let key = if target == "/lawmcp" {
        let v: Value = serde_json::from_slice(&body).unwrap();
        format!(
            "lawmcp:{}:{}",
            v["params"]["name"].as_str().unwrap(),
            v["params"]["arguments"]["mst"].as_str().unwrap_or("")
        )
    } else {
        format!("{method} {target}")
    };
    let (status, bytes) = {
        let mut r = routes.lock().unwrap();
        match r.get_mut(&key) {
            Some(q) if q.len() > 1 => q.pop_front().unwrap(),
            Some(q) => q.front().cloned().unwrap(),
            None => (404, b"no route".to_vec()),
        }
    };
    hits.lock().unwrap().push(Hit {
        method,
        key,
        headers,
        body,
        at,
    });
    write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    )
    .unwrap();
    stream.write_all(&bytes).unwrap();
    stream.flush().unwrap();
}

static SERIAL: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    dir: PathBuf,
    up: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-data")
            .join(format!(
                "한글 경로 {}-{}",
                std::process::id(),
                SERIAL.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir_all(&dir).unwrap();
        let up = dir.join("상류 upstream");
        Self { dir, up }
    }

    fn jobs(&self, name: &str, lines: &[String]) -> PathBuf {
        let path = self.dir.join(name);
        fs::write(&path, lines.join("\n") + "\n").unwrap();
        path
    }

    fn ledger(&self) -> Vec<Value> {
        fs::read_to_string(self.up.join(LEDGER_FILE))
            .unwrap_or_default()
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

    fn file(&self, rel: &str) -> PathBuf {
        rel.split('/').fold(self.up.clone(), |p, s| p.join(s))
    }
}

fn exe() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lawpro-fetch"))
}

/// 바깥 서버를 부르지 않도록 두 주소를 늘 흉내 서버로 준다.
fn run_cli(
    server: &Server,
    fx: &Fixture,
    jobs: &[&PathBuf],
    delay_ms: u64,
    extra: &[&str],
) -> Output {
    let mut cmd = exe();
    cmd.arg("run")
        .arg("--upstream")
        .arg(&fx.up)
        .args(["--endpoint", &format!("{}/lawmcp", server.base)])
        .args(["--lsw-base", &server.base])
        .args(["--delay-ms", &delay_ms.to_string(), "--timeout-s", "5"]);
    for j in jobs {
        cmd.arg("--jobs").arg(j);
    }
    cmd.args(extra).output().unwrap()
}

fn tool(command: &str, fx: &Fixture) -> Output {
    exe()
        .arg(command)
        .arg("--upstream")
        .arg(&fx.up)
        .output()
        .unwrap()
}

fn last_line(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .last()
        .unwrap_or("")
        .to_string()
}

fn envelope(text: &str, is_error: bool) -> Vec<u8> {
    // 일부러 군더더기 공백을 넣어 바이트 그대로 보관하는지 본다.
    format!(
        "  {}\r\n",
        json!({"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":text}],"isError":is_error}})
    )
    .into_bytes()
}

fn mcp_job(key: &str, tool: &str, mst: &str, path: &str) -> String {
    json!({"key":key,"job":"cli","source":"lawmcp","tool":tool,"arguments":{"mst":mst},"path":path})
        .to_string()
}

fn lsw_get(key: &str, query: &str, path: &str, expect: Option<&str>) -> String {
    json!({"key":key,"job":"cli","source":"lsw","method":"GET",
        "url":format!("https://www.law.go.kr{query}"),"form":null,"path":path,"expect":expect})
    .to_string()
}

fn copy_job(key: &str, from: &Path, sha: Option<String>, path: &str) -> String {
    json!({"key":key,"job":"cli-copy","source":"copy","copy_from":from,"copy_sha256":sha,"path":path})
        .to_string()
}

const PAGE: &[u8] = b"<html>\r\n<input id=\"ordinId\" value=\"2145180\">\r\n</html>";

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[test]
fn full_run_then_resume_verify_and_status() {
    let server = Server::new();
    let fx = Fixture::new();
    let ord = envelope("{\"자치법규명\":\"시험 조례\"}", false);
    let info = envelope("{\"법령명\":\"시험법\"}", false);
    let hist = "<table>판 목록</table>".as_bytes().to_vec();
    server.route("lawmcp:get_ordinance:2112919", vec![(200, ord.clone())]);
    server.route("lawmcp:get_law_info:2", vec![(200, info.clone())]);
    server.route(
        "GET /LSW/ordinInfoP.do?ordinSeq=2112919",
        vec![(200, PAGE.to_vec())],
    );
    server.route("POST /LSW/ordinHstListR.do", vec![(200, hist.clone())]);
    let source = fx.dir.join("원본 사본.html");
    let copied = "<p>중앙 사본</p>".as_bytes().to_vec();
    fs::write(&source, &copied).unwrap();
    let post = json!({"key":"hist:1","job":"cli","source":"lsw","method":"POST",
        "url":"https://www.law.go.kr/LSW/ordinHstListR.do","form":"ordinSeq=2112919&ordinId=2145180",
        "path":"ordin_hist/3040000/2145180.html"})
    .to_string();
    let jobs = fx.jobs(
        "일감 목록.jsonl",
        &[
            lsw_get(
                "ordin_page:2112919",
                "/LSW/ordinInfoP.do?ordinSeq=2112919",
                "ordin/_pending/2112919/page.html",
                Some("id=\"ordinId\""),
            ),
            mcp_job(
                "mcp:get_ordinance:2112919",
                "get_ordinance",
                "2112919",
                "ordin/_pending/2112919/ordinance.json",
            ),
            mcp_job("mcp:info:2", "get_law_info", "2", "info/한글 법령/2.json"),
            post,
            copy_job(
                "copy:web:1",
                &source,
                Some(sha256_hex(&copied)),
                "central_web/한글 이름 1.html",
            ),
        ],
    );
    let out = run_cli(&server, &fx, &[&jobs], 0, &[]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(
        last_line(&out).starts_with("calls=4 ok=5 skip=0 missing=0 fail=0 rejected=0 "),
        "{out:?}"
    );
    assert!(last_line(&out).ends_with(" exit=0"));
    let expected: [(&str, &[u8]); 5] = [
        ("ordin/_pending/2112919/page.html", PAGE),
        ("ordin/_pending/2112919/ordinance.json", &ord),
        ("info/한글 법령/2.json", &info),
        ("ordin_hist/3040000/2145180.html", &hist),
        ("central_web/한글 이름 1.html", &copied),
    ];
    for (rel, bytes) in expected {
        assert_eq!(fs::read(fx.file(rel)).unwrap(), bytes, "{rel}");
    }
    let ledger = fx.ledger();
    assert_eq!(ledger.len(), 5);
    for (v, (rel, bytes)) in ledger.iter().zip(expected) {
        assert_eq!(v["outcome"], "ok");
        assert_eq!(v["path"], rel);
        assert_eq!(v["sha256"], sha256_hex(bytes));
        assert_eq!(v["bytes"], bytes.len());
        assert!(parse_kst(v["ts"].as_str().unwrap()).is_some());
    }
    assert_eq!(ledger[1]["tool"], "get_ordinance");
    assert_eq!(ledger[3]["arguments"], "ordinSeq=2112919&ordinId=2145180");
    assert!(!fx.up.join(LOCK_FILE).exists());

    let hits = server.hits();
    assert_eq!(hits.len(), 4);
    for h in hits.iter().filter(|h| h.key.starts_with("lawmcp:")) {
        assert_eq!(h.method, "POST");
        assert_eq!(h.headers["content-type"], "application/json");
        assert_eq!(h.headers["accept"], "application/json, text/event-stream");
        let rpc: Value = serde_json::from_slice(&h.body).unwrap();
        assert_eq!(rpc["jsonrpc"], "2.0");
        assert_eq!(rpc["method"], "tools/call");
        assert!(rpc["id"].is_u64());
    }
    let form = hits
        .iter()
        .find(|h| h.method == "POST" && h.key.contains("Hst"))
        .unwrap();
    assert_eq!(
        form.headers["content-type"],
        "application/x-www-form-urlencoded"
    );
    assert_eq!(form.body, b"ordinSeq=2112919&ordinId=2145180");

    // 2. 이어받기: 바깥 호출 0.
    let again = run_cli(&server, &fx, &[&jobs], 0, &[]);
    assert_eq!(again.status.code(), Some(0), "{again:?}");
    assert!(
        last_line(&again).starts_with("calls=0 ok=0 skip=5 "),
        "{again:?}"
    );
    assert_eq!(server.hits().len(), 4);
    assert_eq!(&fx.outcomes()[5..], ["skip_have"; 5]);

    // 13. verify, 상태 보기.
    let ok = tool("verify", &fx);
    assert_eq!(ok.status.code(), Some(0));
    assert_eq!(last_line(&ok), "verified=5");
    let status = tool("status", &fx);
    assert_eq!(status.status.code(), Some(0));
    let v: Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(v["outcomes"]["ok"], 5);
    assert_eq!(v["outcomes"]["skip_have"], 5);
    assert_eq!(v["jobs"]["cli"], 8);
    assert!(v["state"].is_null());
    let page = fx.file("ordin/_pending/2112919/page.html");
    let mut bytes = fs::read(&page).unwrap();
    bytes[3] ^= 1;
    fs::write(page, bytes).unwrap();
    let bad = tool("verify", &fx);
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stdout).contains("page.html: sha256"));
}

#[test]
fn pacing_300ms_seen_by_server() {
    let server = Server::new();
    let fx = Fixture::new();
    let mut lines = Vec::new();
    for n in 1..=3 {
        let q = format!("/LSW/ordinInfoP.do?ordinSeq={n}");
        server.route(&format!("GET {q}"), vec![(200, PAGE.to_vec())]);
        lines.push(lsw_get(&format!("p{n}"), &q, &format!("p/{n}.html"), None));
    }
    let jobs = fx.jobs("jobs.jsonl", &lines);
    let out = run_cli(&server, &fx, &[&jobs], 300, &[]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let hits = server.hits();
    assert_eq!(hits.len(), 3);
    for pair in hits.windows(2) {
        let gap = pair[1].at - pair[0].at;
        assert!(gap >= Duration::from_millis(300), "{gap:?}");
    }
}

#[test]
fn http_429_pauses_and_second_run_makes_no_call() {
    let server = Server::new();
    let fx = Fixture::new();
    server.route("GET /LSW/a.do", vec![(429, b"slow down".to_vec())]);
    let jobs = fx.jobs("jobs.jsonl", &[lsw_get("a", "/LSW/a.do", "a.html", None)]);
    let before = now_unix();
    let out = run_cli(&server, &fx, &[&jobs], 300, &[]);
    assert_eq!(out.status.code(), Some(4), "{out:?}");
    let state: Value = serde_json::from_slice(&fs::read(fx.up.join(STATE_FILE)).unwrap()).unwrap();
    assert_eq!(state["delay_ms"], 600);
    let until = parse_kst(state["paused_until"].as_str().unwrap()).unwrap();
    assert!(until >= before + 600, "{state}");
    assert_eq!(fx.outcomes(), ["throttled"]);
    assert_eq!(fx.ledger()[0]["http_status"], 429);
    assert!(!fx.file("a.html").exists());

    let again = run_cli(&server, &fx, &[&jobs], 300, &[]);
    assert_eq!(again.status.code(), Some(4), "{again:?}");
    assert!(last_line(&again).starts_with("calls=0 "));
    assert_eq!(server.hits().len(), 1);
    assert!(!fx.up.join(LOCK_FILE).exists());
}

#[test]
fn is_error_and_expect_absent_are_missing_with_files() {
    let server = Server::new();
    let fx = Fixture::new();
    let tool_error = envelope("자치법규를 찾을 수 없습니다", true);
    server.route("lawmcp:get_ordinance:9", vec![(200, tool_error.clone())]);
    server.route(
        "GET /LSW/b.do",
        vec![(200, b"<html>other page</html>".to_vec())],
    );
    let jobs = fx.jobs(
        "jobs.jsonl",
        &[
            mcp_job("m9", "get_ordinance", "9", "ordin/9.json"),
            lsw_get("b", "/LSW/b.do", "b/page.html", Some("id=\"ordinId\"")),
        ],
    );
    let out = run_cli(&server, &fx, &[&jobs], 0, &[]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(last_line(&out).starts_with("calls=2 ok=0 skip=0 missing=2 "));
    assert_eq!(fs::read(fx.file("ordin/9.json")).unwrap(), tool_error);
    assert_eq!(
        fs::read(fx.file("b/page.html.rejected")).unwrap(),
        b"<html>other page</html>"
    );
    assert!(!fx.file("b/page.html").exists());
    let ledger = fx.ledger();
    assert_eq!(ledger[0]["outcome"], "missing");
    assert_eq!(ledger[0]["reason"], "자치법규를 찾을 수 없습니다");
    assert_eq!(ledger[1]["outcome"], "missing");
    assert_eq!(ledger[1]["reason"], "expect_absent");
    assert_eq!(ledger[1]["path"], "b/page.html.rejected");
    // missing은 다음 실행에서 다시 한다.
    let again = run_cli(&server, &fx, &[&jobs], 0, &[]);
    assert!(last_line(&again).starts_with("calls=2 "), "{again:?}");
}

#[test]
fn bad_lines_are_rejected_and_rest_continues() {
    let server = Server::new();
    let fx = Fixture::new();
    server.route("GET /LSW/ok.do", vec![(200, PAGE.to_vec())]);
    let jobs = fx.jobs(
        "jobs.jsonl",
        &[
            lsw_get("up", "/LSW/ok.do", "../evil.html", None),
            lsw_get("abs", "/LSW/ok.do", "/abs.html", None),
            lsw_get("drive", "/LSW/ok.do", concat!("C", ":/drive.html"), None),
            "not json at all".to_string(),
            String::new(),
            lsw_get("good", "/LSW/ok.do", "good.html", None),
        ],
    );
    let out = run_cli(&server, &fx, &[&jobs], 0, &[]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(last_line(&out).starts_with("calls=1 ok=1 skip=0 missing=0 fail=0 rejected=4 "));
    assert_eq!(
        fx.outcomes(),
        ["rejected", "rejected", "rejected", "rejected", "ok"]
    );
    let ledger = fx.ledger();
    assert_eq!(ledger[0]["key"], "up");
    assert!(ledger[0]["reason"].as_str().unwrap().contains(":1: "));
    assert!(
        ledger[3]["reason"]
            .as_str()
            .unwrap()
            .contains(":4: not JSON")
    );
    assert!(ledger[3]["key"].is_null());
    assert!(!fx.dir.join("evil.html").exists());
    assert_eq!(fs::read(fx.file("good.html")).unwrap(), PAGE);
}

fn lock_with_heartbeat(fx: &Fixture, beat: u64) -> Vec<u8> {
    fs::create_dir_all(&fx.up).unwrap();
    let lock = json!({"pid":424242,"token":"someone-else","started_at":kst_timestamp(beat),
        "started_unix":beat,"heartbeat_at":kst_timestamp(beat),"heartbeat_unix":beat})
    .to_string()
    .into_bytes();
    fs::write(fx.up.join(LOCK_FILE), &lock).unwrap();
    lock
}

#[test]
fn live_lock_exits_2_and_stale_lock_is_taken_over() {
    let server = Server::new();
    server.route("GET /LSW/a.do", vec![(200, PAGE.to_vec())]);
    let fx = Fixture::new();
    let jobs = fx.jobs("jobs.jsonl", &[lsw_get("a", "/LSW/a.do", "a.html", None)]);

    let live = lock_with_heartbeat(&fx, now_unix());
    let out = run_cli(&server, &fx, &[&jobs], 0, &[]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(last_line(&out).ends_with("exit=2"));
    assert_eq!(fs::read(fx.up.join(LOCK_FILE)).unwrap(), live);
    assert!(server.hits().is_empty());

    lock_with_heartbeat(&fx, now_unix() - 700);
    let out = run_cli(&server, &fx, &[&jobs], 0, &[]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(fx.outcomes(), ["lock_takeover", "ok"]);
    assert!(
        fx.ledger()[0]["reason"]
            .as_str()
            .unwrap()
            .contains("someone-else")
    );
    assert!(!fx.up.join(LOCK_FILE).exists());
}

#[test]
fn copy_hash_mismatch_fails_without_file() {
    let server = Server::new();
    let fx = Fixture::new();
    let source = fx.dir.join("사본 원본.html");
    fs::write(&source, b"real bytes").unwrap();
    let jobs = fx.jobs(
        "jobs.jsonl",
        &[copy_job("c", &source, Some("0".repeat(64)), "c/copy.html")],
    );
    let out = run_cli(&server, &fx, &[&jobs], 0, &[]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(last_line(&out).starts_with("calls=0 ok=0 skip=0 missing=0 fail=1 "));
    assert_eq!(fx.outcomes(), ["fail"]);
    assert_eq!(fx.ledger()[0]["reason"], "copy_sha256 mismatch");
    assert!(!fx.file("c/copy.html").exists());
}

#[test]
fn five_failures_in_a_row_exit_1_and_keep_ledger_valid() {
    let server = Server::new();
    let fx = Fixture::new();
    server.route("GET /LSW/never.do", vec![(200, PAGE.to_vec())]);
    let source = fx.dir.join("first.html");
    fs::write(&source, b"first").unwrap();
    let mut lines = vec![copy_job("first", &source, None, "first.html")];
    for n in 1..=5 {
        lines.push(lsw_get(
            &format!("gone{n}"),
            &format!("/LSW/gone{n}.do"),
            &format!("g/{n}.html"),
            None,
        ));
    }
    lines.push(lsw_get("never", "/LSW/never.do", "never.html", None));
    let jobs = fx.jobs("jobs.jsonl", &lines);
    let out = run_cli(&server, &fx, &[&jobs], 0, &[]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(last_line(&out).starts_with("calls=5 ok=1 skip=0 missing=0 fail=5 "));
    assert_eq!(
        fx.outcomes(),
        ["ok", "fail", "fail", "fail", "fail", "fail"]
    );
    assert!(server.hits().iter().all(|h| !h.key.contains("never")));
    assert!(!fx.up.join(LOCK_FILE).exists());
    let verify = tool("verify", &fx);
    assert_eq!(verify.status.code(), Some(0), "{verify:?}");
    assert_eq!(last_line(&verify), "verified=1");
}

#[test]
fn two_job_files_and_input_errors() {
    let server = Server::new();
    let fx = Fixture::new();
    server.route("GET /LSW/a.do", vec![(200, PAGE.to_vec())]);
    server.route("GET /LSW/b.do", vec![(200, PAGE.to_vec())]);
    let first = fx.jobs("첫째.jsonl", &[lsw_get("a", "/LSW/a.do", "a.html", None)]);
    let second = fx.jobs("둘째.jsonl", &[lsw_get("b", "/LSW/b.do", "b.html", None)]);
    let out = run_cli(&server, &fx, &[&first, &second], 0, &[]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(last_line(&out).starts_with("calls=2 ok=2 "));

    let missing = fx.dir.join("없는 파일.jsonl");
    let out = run_cli(&server, &fx, &[&missing], 0, &[]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let out = exe().arg("run").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    let out = exe()
        .args(["verify", "--upstream"])
        .arg(fx.dir.join("없음"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
