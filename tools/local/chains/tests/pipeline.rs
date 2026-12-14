//! plan → chains → plan-ordin 을 메모리 저장소로 끝까지 돌려 본다.
//! 위임 조 응답은 실제 원 응답 사본(`tests/data/deleg_001814_9.json`, 출처
//! `upstream/delegation/by_name/주차장법/articles/9.json`)이고,
//! 목록·법령 정보·깨진 응답은 시험용으로 지은 것이다(법령 정보 응답 꼴은 아직 실제로 확인하지 못함).

use lawpro_chains::chains::build_chains;
use lawpro_chains::csvio;
use lawpro_chains::judge::Class;
use lawpro_chains::ordin::{ordin_job, parse_classes, plan_ordin};
use lawpro_chains::plan::{article_job, plan};
use lawpro_chains::sha256_hex;
use lawpro_chains::store::MemStore;
use lawpro_chains::{article::parse_article_label, store::Store};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const PROBE: &[u8] = include_bytes!("data/deleg_001814_9.json");

fn envelope(payload: &Value) -> Vec<u8> {
    let text = payload.to_string();
    json!({"jsonrpc": "2.0", "id": 1, "result": {"content": [{"type": "text", "text": text}]}})
        .to_string()
        .into_bytes()
}

fn base_store() -> MemStore {
    let mut s = MemStore::default();
    let list = json!({
        "결과": "조례 위임 있음",
        "법령": "주차장법",
        "조례_위임_조": [
            {"조": "제9조(노상주차장의 주차요금 징수 등)", "조례_수": 238, "위임_문구": ["② …"]},
            {"조": "제21조의2(주차장특별회계의 설치 등)", "조례_수": 306, "위임_문구": ["8. …"]}
        ]
    });
    s.put("delegation/by_name/주차장법/list.json", &envelope(&list));
    s.put(
        "delegation/by_name/관세법/list.json",
        &envelope(&json!({"결과": "조례 위임 없음", "법령": "관세법"})),
    );
    s.put(
        "delegation/by_name/깨진법/list.json",
        b"{\"jsonrpc\": \"2.0\", \"res",
    );
    let err = json!({"jsonrpc": "2.0", "id": 3, "result": {"content": [{"type": "text", "text": "법제처 오류"}], "isError": true}});
    s.put(
        "delegation/by_name/오류법/list.json",
        err.to_string().as_bytes(),
    );
    s
}

fn info_payload() -> Value {
    json!({"법령명": "주차장법", "법령ID": "001814", "법종구분": "법률", "현행_시행본": {"시행일자": "20260101"}})
}

#[test]
fn article_job_line_is_exact() {
    let a = parse_article_label("제21조의2(주차장특별회계의 설치 등)").expect("label");
    let (_, _, line) = article_job("주차장법", &a).expect("job");
    assert_eq!(
        line,
        r#"{"key":"mcp:get_delegated_ordinances:law_name=주차장법:no=21의2","job":"l2_deleg_article","source":"lawmcp","tool":"get_delegated_ordinances","arguments":{"law_name":"주차장법","no":"21의2"},"path":"delegation/by_name/주차장법/articles/21_2.json"}"#
    );
}

#[test]
fn article_labels() {
    let k = |s: &str| parse_article_label(s).map(|a| (a.no(), a.key()));
    assert_eq!(
        k("제9조(노상주차장의 주차요금 징수 등)"),
        Some(("9".into(), "9".into()))
    );
    assert_eq!(
        k("제103조의20(세율)"),
        Some(("103의20".into(), "103_20".into()))
    );
    assert_eq!(k("제9조의(x)"), None);
    assert_eq!(k("9조"), None);
    assert_eq!(k("제9항"), None);
    assert_eq!(k(""), None);
}

#[test]
fn plan_lists_sorted_and_skips_bad_files() {
    let s = base_store();
    let rep = plan(&s).expect("plan");
    assert_eq!(rep.lines.len(), 3);
    assert!(rep.lines[0].contains("no=21의2"));
    assert!(rep.lines[1].contains("no=9\""));
    assert!(rep.lines[2].contains("\"job\":\"l2_law_info\""));
    assert!(rep.lines[2].contains("\"path\":\"info/by_name/주차장법.json\""));
    let mut sorted = rep.lines.clone();
    sorted.sort();
    assert_eq!(sorted, rep.lines);
    assert_eq!(
        rep.no_delegation,
        vec![("관세법".to_string(), "조례 위임 없음".to_string())]
    );
    let reasons: Vec<&str> = rep.skipped.iter().map(|(_, r)| r.as_str()).collect();
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert!(reasons.iter().any(|r| r.starts_with("broken_json")));
    assert!(reasons.iter().any(|r| r.starts_with("is_error")));
    assert_eq!(
        rep.jsonl(),
        plan(&s).expect("again").jsonl(),
        "same input, same bytes"
    );
    assert!(rep.jsonl().ends_with("}\n"));
}

#[test]
fn plan_does_not_repeat_existing_paths() {
    let mut s = base_store();
    s.put("delegation/by_name/주차장법/articles/9.json", PROBE);
    let rep = plan(&s).expect("plan");
    assert_eq!(rep.lines.len(), 2);
    assert_eq!(rep.already_have, 1);
    assert!(rep.lines.iter().all(|l| !l.contains("no=9\"")));
}

#[test]
fn plan_reports_unknown_result_and_bad_label() {
    let mut s = MemStore::default();
    s.put(
        "delegation/by_name/가법/list.json",
        &envelope(&json!({"결과": "새 결과"})),
    );
    let list = json!({"결과": "조례 위임 있음", "조례_위임_조": [{"조": "부칙 제2조"}, {"조": "제3조(목적)"}]});
    s.put("delegation/by_name/나법/list.json", &envelope(&list));
    let rep = plan(&s).expect("plan");
    let reasons: Vec<&str> = rep.skipped.iter().map(|(_, r)| r.as_str()).collect();
    assert!(reasons.contains(&"unknown_result:새 결과"), "{reasons:?}");
    assert!(
        reasons.contains(&"bad_article_label:부칙 제2조"),
        "{reasons:?}"
    );
    assert_eq!(rep.lines.len(), 2);
}

fn rows_of(csv: &str) -> Vec<BTreeMap<String, String>> {
    let rows = csvio::parse(csv).expect("csv");
    let (head, body) = rows.split_first().expect("header");
    body.iter()
        .map(|r| head.iter().cloned().zip(r.iter().cloned()).collect())
        .collect()
}

#[test]
fn chains_from_real_article_response() {
    let mut s = base_store();
    s.put("delegation/by_name/주차장법/articles/9.json", PROBE);
    s.put("info/by_name/주차장법.json", &envelope(&info_payload()));
    let domains: BTreeMap<String, String> =
        [("주차장법".to_string(), "parking".to_string())].into();
    let out = build_chains(&s, &domains).expect("chains");
    assert!(
        out.csv
            .starts_with("chain_id,domain,law_name,law_id,ef_yd,law_kind,article,")
    );
    assert!(!out.csv.starts_with('\u{feff}'));
    assert!(!out.csv.contains('\r'));
    let rows = rows_of(&out.csv);
    assert_eq!(rows.len(), 2);
    assert_eq!(out.rows, 2);
    let r1 = &rows[0];
    assert_eq!(r1["chain_id"], "001814_9_1");
    assert_eq!(r1["domain"], "parking");
    assert_eq!(r1["upper_article_id"], "KR:act:001814:20260101#9");
    assert_eq!(r1["upper_node_id"], "KR:act:001814:20260101#9-2");
    assert_eq!(r1["class"], "matter");
    assert_eq!(r1["linked_count"], "238");
    assert_eq!(
        r1["source_path"],
        "delegation/by_name/주차장법/articles/9.json"
    );
    assert_eq!(r1["source_sha256"], sha256_hex(PROBE));
    let r2 = &rows[1];
    assert_eq!(r2["chain_id"], "001814_9_2");
    assert_eq!(r2["upper_node_id"], "KR:act:001814:20260101#9-3");
    assert_eq!(r2["class"], "numeric_range");
    assert_eq!(
        (
            r2["range_op"].as_str(),
            r2["range_hi"].as_str(),
            r2["range_unit"].as_str()
        ),
        ("le", "4/1", "ratio")
    );
    assert_eq!(r2["local_kind"], "ordinance");
    assert_eq!(r2["linked_count"], "236");
    let lg: usize = r2["linked_lg_estimate"].parse().expect("lg number");
    assert!(lg > 0 && lg <= 238, "{lg}");
    assert!(r2["wording"].contains("4배 이내"));
    let sum = &out.summary;
    assert_eq!(sum["by_class"]["numeric_range"], 1);
    assert_eq!(sum["by_class"]["matter"], 1);
    assert_eq!(sum["by_range_op"]["none"], 1);
    assert_eq!(sum["linked_count_total"], 474);
    assert_eq!(sum["laws"]["주차장법"]["delegated_articles_listed"], 2);
    assert_eq!(sum["laws"]["주차장법"]["article_files_read"], 1);
    assert_eq!(
        sum["missing_article_files"][0],
        "delegation/by_name/주차장법/articles/21_2.json"
    );
    assert_eq!(sum["no_delegation_laws"][0]["law_name"], "관세법");
    assert_eq!(sum["skipped_files"].as_array().map(Vec::len), Some(2));
    let again = build_chains(&s, &domains).expect("again");
    assert_eq!(again.csv, out.csv, "same input, same bytes");
}

#[test]
fn chains_without_info_use_name_hash() {
    let mut s = base_store();
    s.put("delegation/by_name/주차장법/articles/9.json", PROBE);
    let out = build_chains(&s, &BTreeMap::new()).expect("chains");
    let rows = rows_of(&out.csv);
    let id = &rows[0]["chain_id"];
    let prefix: String = sha256_hex("주차장법".as_bytes()).chars().take(8).collect();
    assert_eq!(id, &format!("{prefix}_9_1"));
    assert_eq!(rows[0]["domain"], "unknown");
    assert_eq!(rows[0]["upper_node_id"], "");
    assert_eq!(rows[0]["node_note"], "info_missing");
    assert_eq!(out.summary["info_missing_laws"][0], "주차장법");
}

#[test]
fn chains_skip_error_article() {
    let mut s = base_store();
    let err = json!({"jsonrpc": "2.0", "id": 9, "result": {"content": [{"type": "text", "text": "x"}], "isError": true}});
    s.put(
        "delegation/by_name/주차장법/articles/9.json",
        err.to_string().as_bytes(),
    );
    let out = build_chains(&s, &BTreeMap::new()).expect("chains");
    assert_eq!(out.rows, 0);
    let skipped = out.summary["skipped_files"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        skipped
            .iter()
            .any(|v| v["path"] == "delegation/by_name/주차장법/articles/9.json")
    );
}

fn probe_seqs() -> Vec<u64> {
    let v: Value = serde_json::from_slice(PROBE).expect("probe");
    let inner: Value =
        serde_json::from_str(v["result"]["content"][0]["text"].as_str().expect("text"))
            .expect("inner");
    let mut out: Vec<u64> = inner["조례"]
        .as_array()
        .expect("조례")
        .iter()
        .map(|o| {
            o["자치법규일련번호"]
                .as_str()
                .expect("seq")
                .parse()
                .expect("num")
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[test]
fn plan_ordin_order_dedup_and_existing() {
    let mut s = base_store();
    s.put("delegation/by_name/주차장법/articles/9.json", PROBE);
    s.put("info/by_name/주차장법.json", &envelope(&info_payload()));
    let out = build_chains(&s, &BTreeMap::new()).expect("chains");
    let seqs = probe_seqs();
    let all = parse_classes("numeric_range,other,matter").expect("classes");
    let p = plan_ordin(&s, &out.csv, &all).expect("plan-ordin");
    assert_eq!(p.lines.len(), seqs.len(), "each seq once");
    assert_eq!(p.chains_used, 2);
    // 숫자 범위 사슬(제9조③)이 먼저라 모든 일련번호가 numeric_range로 잡힌다.
    assert_eq!(
        p.lines[0],
        ordin_job(&seqs[0].to_string(), Class::NumericRange).expect("job")
    );
    assert!(
        p.lines
            .iter()
            .all(|l| l.contains("\"job\":\"l3_ordin:numeric_range\""))
    );
    let only_matter = plan_ordin(&s, &out.csv, &[Class::Matter]).expect("matter");
    assert!(only_matter.lines[0].contains("l3_ordin:matter"));
    s.put(&format!("ordin_seq/{}/body.html", seqs[0]), b"<html>");
    let p2 = plan_ordin(&s, &out.csv, &all).expect("again");
    assert_eq!(p2.lines.len(), seqs.len() - 1);
    assert_eq!(p2.already_have, 1);
    assert!(s.exists(&format!("ordin_seq/{}/body.html", seqs[0])));
    assert_eq!(
        ordin_job("2039645", Class::Other).expect("job"),
        r#"{"key":"lsw:ordinInfoR:2039645","job":"l3_ordin:other","source":"lsw","method":"POST","url":"https://www.law.go.kr/LSW/ordinInfoR.do","form":"ordinSeq=2039645","expect":"ordinId","path":"ordin_seq/2039645/body.html"}"#
    );
    assert!(parse_classes("numeric_range,bogus").is_err());
    assert!(parse_classes("").is_err());
}

#[test]
fn csv_round_trip_with_quotes_and_commas() {
    let fields = vec![
        "a,b".to_string(),
        "그 \"주차요금\"".to_string(),
        "줄\n바꿈".to_string(),
        String::new(),
    ];
    let line = csvio::line(&fields);
    let back = csvio::parse(&line).expect("parse");
    assert_eq!(back, vec![fields]);
    assert!(csvio::parse("\"open").is_err());
}
