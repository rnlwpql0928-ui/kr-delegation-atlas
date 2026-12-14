//! 순수 함수 시험: 경로·일감·시각·판정·잠금·장부·끝 줄.

use lawpro_fetch::*;
use serde_json::{Value, json};
use std::time::Duration;

#[test]
fn rel_path_accepts_korean_and_spaces() {
    for p in [
        "ordin/_pending/2112919/page.html",
        "central_web/한글 이름 1.html",
        "a/b c/d..e.json",
    ] {
        assert_eq!(validate_rel_path(p), Ok(()), "{p}");
    }
}

#[test]
fn rel_path_rejects_escape_and_absolute() {
    for p in [
        "",
        "../evil.html",
        "a/../../evil.html",
        "/abs.html",
        concat!("C", ":/x.html"),
        "c:x.html",
        "a\\b.html",
        "a//b.html",
        "./a.html",
        "a/./b.html",
        "dir./a.html",
        "dir /a.html",
        "a/b?.html",
        "con/a.html",
        "a/NUL.txt",
        "a/com1.json",
        "fetch_ledger.jsonl",
        ".fetch.lock",
        ".FETCH_STATE.json",
        "a/\u{0007}.html",
    ] {
        assert!(validate_rel_path(p).is_err(), "{p:?} should be rejected");
    }
}

#[test]
fn join_rel_builds_os_path() {
    let root = std::path::Path::new("root dir");
    let joined = join_rel(root, "가/나 다.html");
    assert_eq!(joined, root.join("가").join("나 다.html"));
}

#[test]
fn parse_job_reads_the_three_spec_examples() {
    let lsw = parse_job(r#"{"key":"ordin_page:2112919","job":"l1_probe","source":"lsw","method":"GET","url":"https://www.law.go.kr/LSW/ordinInfoP.do?ordinSeq=2112919","form":null,"tool":null,"arguments":null,"path":"ordin/_pending/2112919/page.html","expect":"id=\"ordinId\""}"#).unwrap();
    assert_eq!(lsw.key, "ordin_page:2112919");
    assert_eq!(
        lsw.source,
        Source::Lsw {
            method: Method::Get,
            url: "https://www.law.go.kr/LSW/ordinInfoP.do?ordinSeq=2112919".into(),
            form: None,
            expect: Some("id=\"ordinId\"".into()),
        }
    );
    let mcp = parse_job(r#"{"key":"mcp:get_ordinance:2112919","job":"l1_probe","source":"lawmcp","tool":"get_ordinance","arguments":{"mst":"2112919"},"path":"ordin/_pending/2112919/ordinance.json"}"#).unwrap();
    assert_eq!(
        mcp.source,
        Source::Lawmcp {
            tool: "get_ordinance".into(),
            arguments: json!({"mst":"2112919"}),
        }
    );
    let hash = "AB".repeat(32);
    let copy = parse_job(
        &json!({"key":"copy:web:1","job":"request:taxcus:12","source":"copy",
        "copy_from":"sibling/kr-law-atlas/x.html","copy_sha256":hash,"path":"central_web/1.html"})
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        copy.source,
        Source::Copy {
            from: "sibling/kr-law-atlas/x.html".into(),
            sha256: Some("ab".repeat(32)),
        }
    );
}

#[test]
fn parse_job_rejects_bad_fields() {
    let base = json!({"key":"k","job":"j","source":"lsw","method":"GET",
        "url":"https://www.law.go.kr/LSW/a.do","path":"a.html"});
    let cases: Vec<(Value, &str)> = vec![
        (json!({"key":"k"}), "job"),
        (
            json!({"key":"","job":"j","source":"lsw","path":"a"}),
            "key is empty",
        ),
        (
            json!({"key":"k","job":"j","source":"ftp","path":"a.html"}),
            "unknown source",
        ),
        (
            json!({"key":"k","job":"j","source":"lsw","method":"PUT","url":"https://www.law.go.kr/x","path":"a.html"}),
            "GET or POST",
        ),
        (
            json!({"key":"k","job":"j","source":"lsw","method":"GET","url":"https://example.com/x","path":"a.html"}),
            "must start with",
        ),
        (
            json!({"key":"k","job":"j","source":"lsw","method":"POST","url":"https://www.law.go.kr/x","path":"a.html"}),
            "POST needs form",
        ),
        (
            json!({"key":"k","job":"j","source":"lsw","method":"GET","url":"https://www.law.go.kr/x","form":"a=1","path":"a.html"}),
            "GET must not",
        ),
        (
            json!({"key":"k","job":"j","source":"lawmcp","tool":"t","arguments":null,"path":"a.json"}),
            "arguments",
        ),
        (
            json!({"key":"k","job":"j","source":"copy","copy_from":"x","copy_sha256":"64f5…","path":"a"}),
            "64 hex",
        ),
        (
            json!({"key":"k","job":"j","source":"copy","copy_from":"x","path":"../a"}),
            "..",
        ),
    ];
    for (v, needle) in cases {
        let e = parse_job(&v.to_string()).unwrap_err();
        assert!(e.contains(needle), "{v} -> {e}");
    }
    assert!(parse_job(&base.to_string()).is_ok());
    assert!(parse_job("not json").unwrap_err().starts_with("not JSON"));
    assert!(parse_job("[1,2]").unwrap_err().contains("object"));
    assert_eq!(
        key_hint(r#"{"key":"x","path":"../a"}"#).as_deref(),
        Some("x")
    );
    assert_eq!(key_hint("nope"), None);
}

#[test]
fn lsw_target_swaps_origin_only() {
    assert_eq!(
        lsw_target("https://www.law.go.kr/LSW/a.do?x=1", "http://127.0.0.1:9/").unwrap(),
        "http://127.0.0.1:9/LSW/a.do?x=1"
    );
    assert_eq!(
        lsw_target("https://www.law.go.kr/LSW/a.do", LSW_ORIGIN).unwrap(),
        "https://www.law.go.kr/LSW/a.do"
    );
    assert!(lsw_target("https://www.law.go.kr.evil.com/a", "http://x").is_err());
}

#[test]
fn rpc_body_is_json_rpc_tools_call() {
    let v: Value =
        serde_json::from_slice(&rpc_body(7, "get_ordinance", &json!({"mst":"1"}))).unwrap();
    assert_eq!(
        v,
        json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"get_ordinance","arguments":{"mst":"1"}}})
    );
}

#[test]
fn law_go_kr_needs_two_second_floor() {
    assert_eq!(min_delay_ms(DEFAULT_ENDPOINT, "http://127.0.0.1:1"), 2000);
    assert_eq!(min_delay_ms("http://127.0.0.1:1/lawmcp", LSW_ORIGIN), 2000);
    assert_eq!(
        min_delay_ms("http://127.0.0.1:1/lawmcp", "http://127.0.0.1:1"),
        0
    );
    assert!(targets_law_go_kr("https://LAW.GO.KR:443/x"));
    assert!(!targets_law_go_kr("https://notlaw.go.kr.example/x"));
}

#[test]
fn kst_round_trip_and_anchors() {
    assert_eq!(kst_timestamp(0), "1970-01-01T09:00:00+09:00");
    assert_eq!(kst_timestamp(951_782_400), "2000-02-29T09:00:00+09:00");
    assert_eq!(kst_timestamp(951_868_800 - 1), "2000-03-01T08:59:59+09:00");
    assert_eq!(parse_kst("2000-03-01T09:00:00+09:00"), Some(951_868_800));
    for t in [0, 1, 86_399, 951_782_400, 1_765_000_000, 4_102_444_800] {
        assert_eq!(parse_kst(&kst_timestamp(t)), Some(t), "{t}");
    }
    for bad in [
        "2026-02-29T00:00:00+09:00",
        "2026-13-01T00:00:00+09:00",
        "2026-12-11T24:00:00+09:00",
        "2026-12-11T00:00:00Z",
        "2026-12-11 00:00:00+09:00",
        "1970-01-01T08:59:59+09:00",
        "２026-12-11T00:00:00+09:00",
    ] {
        assert_eq!(parse_kst(bad), None, "{bad}");
    }
}

fn reply(status: u16, body: &[u8]) -> Result<(u16, &[u8]), &'static TransportFailure> {
    Ok((status, body))
}

fn lsw(expect: Option<&str>) -> Source {
    Source::Lsw {
        method: Method::Get,
        url: "https://www.law.go.kr/LSW/a.do".into(),
        form: None,
        expect: expect.map(str::to_string),
    }
}

fn mcp() -> Source {
    Source::Lawmcp {
        tool: "get_ordinance".into(),
        arguments: json!({"mst":"1"}),
    }
}

#[test]
fn judge_throttle_and_retry_classes() {
    let s = lsw(None);
    assert_eq!(
        judge(&s, reply(429, b"x")),
        Verdict::Throttle("http_429".into())
    );
    assert_eq!(
        judge(&s, reply(403, b"x")),
        Verdict::Throttle("http_403".into())
    );
    let text = "요청 트래픽이 한도를 초과했습니다".as_bytes();
    assert!(matches!(judge(&s, reply(200, text)), Verdict::Throttle(_)));
    assert!(matches!(
        judge(&s, reply(200, "트래픽 안내".as_bytes())),
        Verdict::Ok
    ));
    assert_eq!(
        judge(&s, reply(503, b"x")),
        Verdict::Retry("http_503".into())
    );
    assert_eq!(
        judge(&s, reply(404, b"x")),
        Verdict::Fail("http_404".into())
    );
    let timeout = TransportFailure {
        retryable: true,
        reason: "timeout".into(),
    };
    assert_eq!(judge(&s, Err(&timeout)), Verdict::Retry("timeout".into()));
    let bad = TransportFailure {
        retryable: false,
        reason: "bad uri".into(),
    };
    assert_eq!(judge(&s, Err(&bad)), Verdict::Fail("bad uri".into()));
}

#[test]
fn judge_lawmcp_envelopes() {
    let ok = json!({"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"{}"}]}})
        .to_string();
    assert_eq!(judge(&mcp(), reply(200, ok.as_bytes())), Verdict::Ok);
    let long = "가".repeat(300);
    let is_error = json!({"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":long}],"isError":true}}).to_string();
    match judge(&mcp(), reply(200, is_error.as_bytes())) {
        Verdict::Missing {
            reason,
            rejected_file: false,
        } => assert_eq!(reason.chars().count(), 200),
        other => panic!("{other:?}"),
    }
    let rpc_error = br#"{"jsonrpc":"2.0","id":1,"error":{"code":-1,"message":"x"}}"#;
    assert!(
        matches!(judge(&mcp(), reply(200, rpc_error)), Verdict::Fail(r) if r.starts_with("rpc_error"))
    );
    let no_text = br#"{"jsonrpc":"2.0","id":1,"result":{"content":[]}}"#;
    assert!(matches!(
        judge(&mcp(), reply(200, no_text)),
        Verdict::Fail(_)
    ));
    assert_eq!(
        judge(&mcp(), reply(200, b"not json")),
        Verdict::Fail("invalid_json".into())
    );
}

#[test]
fn judge_lsw_expect() {
    let page = b"<input id=\"ordinId\" value=\"1\">";
    assert_eq!(
        judge(&lsw(Some("id=\"ordinId\"")), reply(200, page)),
        Verdict::Ok
    );
    assert_eq!(
        judge(&lsw(Some("id=\"admRulId\"")), reply(200, page)),
        Verdict::Missing {
            reason: "expect_absent".into(),
            rejected_file: true
        }
    );
    assert_eq!(judge(&lsw(None), reply(200, page)), Verdict::Ok);
    assert_eq!(
        judge(&lsw(None), reply(200, b"")),
        Verdict::Fail("empty_body".into())
    );
}

#[test]
fn pacing_counts_from_previous_end() {
    let d = Duration::from_millis(300);
    assert_eq!(pace_wait(None, Duration::from_secs(5), d), Duration::ZERO);
    assert_eq!(
        pace_wait(
            Some(Duration::from_millis(1000)),
            Duration::from_millis(1100),
            d
        ),
        Duration::from_millis(200)
    );
    assert_eq!(
        pace_wait(
            Some(Duration::from_millis(1000)),
            Duration::from_millis(1400),
            d
        ),
        Duration::ZERO
    );
}

#[test]
fn streak_counts_only_consecutive_failures() {
    let mut s = 0;
    for _ in 0..4 {
        s = next_streak(s, Outcome::Fail);
    }
    assert_eq!(s, 4);
    assert_eq!(next_streak(s, Outcome::Retry), 4);
    assert_eq!(next_streak(s, Outcome::Rejected), 4);
    assert_eq!(next_streak(s, Outcome::Missing), 0);
    assert_eq!(next_streak(s, Outcome::Ok), 0);
    assert_eq!(next_streak(s, Outcome::SkipHave), 0);
}

#[test]
fn state_pause_and_doubling() {
    let now = 1_765_000_000;
    let s = throttled_state(now, 2000);
    assert_eq!(s.delay_ms, 4000);
    assert_eq!(
        parse_kst(s.paused_until.as_deref().unwrap()),
        Some(now + 600)
    );
    assert_eq!(
        pause_check(&s, now + 10),
        Ok(PauseCheck::Paused {
            until: s.paused_until.clone().unwrap(),
            remaining_s: 590
        })
    );
    assert_eq!(pause_check(&s, now + 600), Ok(PauseCheck::Clear));
    let broken = State {
        delay_ms: 1,
        paused_until: Some("soon".into()),
        updated_at: String::new(),
        last_call_unix: None,
        last_call_unix_ms: None,
    };
    assert!(pause_check(&broken, now).is_err());
    assert_eq!(effective_delay_ms(300, Some(&s)), 4000);
    assert_eq!(effective_delay_ms(9000, Some(&s)), 9000);
    assert_eq!(effective_delay_ms(300, None), 300);
}

#[test]
fn initial_pace_wait_subsecond_ms_and_conservative_whole_second_fallback() {
    let delay = Duration::from_millis(2250);
    // Whole-second conservative fallback: 100.999s -> 101.000s has only 1ms elapsed, so never under-wait.
    assert_eq!(initial_pace_wait(None, 101, delay), Duration::ZERO);
    assert_eq!(initial_pace_wait(Some(100), 100, delay), delay);
    assert_eq!(initial_pace_wait(Some(100), 101, delay), delay);
    assert_eq!(
        initial_pace_wait(Some(100), 102, delay),
        Duration::from_millis(1250)
    );
    assert_eq!(
        initial_pace_wait(Some(100), 103, delay),
        Duration::from_millis(250)
    );
    assert_eq!(initial_pace_wait(Some(100), 104, delay), Duration::ZERO);
    assert_eq!(initial_pace_wait(Some(105), 101, delay), delay);

    // Millisecond precision when last_call_unix_ms is persisted.
    assert_eq!(
        initial_pace_wait_ms(Some(100_999), Some(100), 101_000, delay),
        Duration::from_millis(2249)
    );
    assert_eq!(
        initial_pace_wait_ms(Some(100_999), Some(100), 103_249, delay),
        Duration::ZERO
    );
    assert_eq!(
        initial_pace_wait_ms(Some(102_000), Some(102), 101_000, delay),
        delay
    );

    // Legacy state JSON lacking last_call_unix_ms deserializes cleanly and uses conservative fallback.
    let legacy: State = serde_json::from_str(
        r#"{"delay_ms":2250,"paused_until":null,"updated_at":"2026-12-14T10:00:00+09:00","last_call_unix":100}"#,
    )
    .unwrap();
    assert_eq!(legacy.last_call_unix, Some(100));
    assert_eq!(legacy.last_call_unix_ms, None);
    assert_eq!(
        initial_pace_wait_ms(
            legacy.last_call_unix_ms,
            legacy.last_call_unix,
            101_000,
            delay
        ),
        delay
    );
}

#[test]
fn lock_age_from_heartbeat_or_mtime() {
    let now = 1_765_000_000;
    let live = LockInfo::new(1, "t".into(), now - 600).to_bytes().unwrap();
    assert_eq!(
        judge_lock(Some(live.as_slice()), None, now),
        LockAge::Live(600)
    );
    let stale = LockInfo::new(1, "t".into(), now - 601).to_bytes().unwrap();
    assert_eq!(
        judge_lock(Some(stale.as_slice()), Some(now), now),
        LockAge::Stale(601)
    );
    assert_eq!(
        judge_lock(Some(&b"torn"[..]), Some(now - 700), now),
        LockAge::Stale(700)
    );
    assert_eq!(judge_lock(Some(&b"torn"[..]), None, now), LockAge::Unknown);
    let beat = LockInfo::new(1, "t".into(), now - 900).beat(now);
    assert_eq!(beat.started_unix, now - 900);
    assert_eq!(beat.heartbeat_unix, now);
}

#[test]
fn ledger_index_keeps_last_decisive_line() {
    let body = b"page";
    let sha = sha256_hex(body);
    let text = format!(
        "{}\n{}\n{}\n{}\n{}\n{{\"key\":\"torn",
        json!({"ts":"x","source":"lsw","outcome":"ok","job":"chain:1"}),
        json!({"key":"a","outcome":"ok","path":"a.html","sha256":sha,"bytes":4}),
        json!({"key":"a","outcome":"retry"}),
        json!({"key":"b","outcome":"ok","path":"b.html","sha256":sha}),
        json!({"key":"b","outcome":"fail"}),
    );
    let (index, unparsed) = LedgerIndex::from_text(&text);
    assert_eq!(unparsed, 1);
    let have = index.have("a").unwrap();
    assert!(resume_matches(have, "a.html", body));
    assert!(!resume_matches(have, "other.html", body));
    assert!(!resume_matches(have, "a.html", b"pagf"));
    assert!(index.have("b").is_none());
    assert!(index.have("c").is_none());
}

#[test]
fn verify_targets_and_check_file() {
    let sha = sha256_hex(b"abc");
    let text = format!(
        "{}\n{}\n{}\n",
        json!({"key":"a","outcome":"ok","path":"a.html","sha256":"old","bytes":3}),
        json!({"key":"a","outcome":"skip_have","path":"a.html","sha256":sha,"bytes":3}),
        json!({"key":"b","outcome":"ok"}),
    );
    let (targets, problems) = verify_targets(&text);
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].1.sha256, sha);
    assert_eq!(problems.len(), 1);
    let have = &targets[0].1;
    assert_eq!(check_file(have, Some(&b"abc"[..])), None);
    assert!(check_file(have, Some(&b"abd"[..])).is_some());
    assert!(
        check_file(have, Some(&b"abcd"[..]))
            .unwrap()
            .starts_with("size")
    );
    assert_eq!(check_file(have, None).as_deref(), Some("file missing"));
}

#[test]
fn status_counts_by_outcome_and_job() {
    let text = format!(
        "{}\n{}\n",
        json!({"ts":"2026-12-11T00:00:00+09:00","outcome":"ok","job":"j1"}),
        json!({"ts":"2026-12-11T00:00:05+09:00","outcome":"fail","job":"j1"}),
    );
    let v = status_report(Some(text.as_str()), json!({"delay_ms":4000}), Value::Null);
    assert_eq!(v["outcomes"]["ok"], 1);
    assert_eq!(v["outcomes"]["fail"], 1);
    assert_eq!(v["jobs"]["j1"], 2);
    assert_eq!(v["last_ts"], "2026-12-11T00:00:05+09:00");
    assert_eq!(v["state"]["delay_ms"], 4000);
}

#[test]
fn summary_line_shape() {
    let s = Stats {
        calls: 3,
        ok: 2,
        skip: 1,
        missing: 0,
        fail: 1,
        rejected: 4,
    };
    assert_eq!(
        summary_line(&s, 7, Exit::Throttled),
        "calls=3 ok=2 skip=1 missing=0 fail=1 rejected=4 elapsed_s=7 exit=4"
    );
    assert_eq!(Exit::Done.code(), 0);
    assert_eq!(Exit::Failures.code(), 1);
    assert_eq!(Exit::Input.code(), 2);
    for o in Outcome::ALL {
        assert_eq!(Outcome::parse(o.as_str()), Some(o));
    }
}

#[test]
fn throttle_text_only_in_short_bodies() {
    let short = "트래픽 초과로 인해 잠시 후 다시 시도하세요".as_bytes();
    assert!(is_throttle_body(short));
    let mut long = vec![b'x'; THROTTLE_BODY_MAX];
    long.extend_from_slice("정보통신 트래픽이 기준을 초과하는 경우".as_bytes());
    assert!(!is_throttle_body(&long));
    assert!(!is_throttle_body("트래픽만 있음".as_bytes()));
}
