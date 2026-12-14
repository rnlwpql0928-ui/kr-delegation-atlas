//! 손으로 쓴 작은 md 조각: 종류마다 잡는 예·안 잡는 예, 깨진 입력의 실패 경로, 끝까지 흐름.

use crate::bundle::{self, Mode, Opts};
use crate::doc::{load_doc, node_join, parse_doc, Doc, Num};
use crate::numerals::{korean_values, native, sino};
use crate::refs::{extract, Level};
use crate::scan::{run, GovRef, Kind, LawDoc, ScanOut};
use crate::util::{csv_field, node_id_ok, pat, sha256_hex};
use serde_json::{json, Value};
use std::path::PathBuf;

fn md(title: &str, body: &str) -> String {
    format!("---\n제목: {title}\n법령MST: 1\n법령ID: '000001'\n---\n\n# {title}\n\n{body}\n")
}

fn law(root: &str, level: Level, name: &str, body: &str) -> LawDoc {
    let p = pat().expect("정규식");
    let doc = parse_doc(p, &format!("{name}.md"), &md(name, body)).expect("파싱");
    LawDoc {
        root: root.to_string(),
        level,
        name: name.to_string(),
        node_id: format!("KR:{}:{:06}:20260101", level.code(), law_num(name)),
        edition_match: true,
        source_ref: format!("{name}.md"),
        source_sha256: sha256_hex(body.as_bytes()),
        doc,
    }
}

/// 이름마다 다른 6자리 법령ID(같은 종류라도 노드 id가 겹치지 않게).
fn law_num(name: &str) -> u32 {
    name.chars().fold(7u32, |a, c| {
        (a.wrapping_mul(31).wrapping_add(c as u32)) % 1_000_000
    })
}

const GOV: &str = "##### 제1조 (재정경제부)\n\n**①** 재정경제부장관 소속으로 국세청을 둔다.\n";
const OLD_GOV: &str = "##### 제1조 (기획재정부)\n\n**①** 기획재정부장관 소속으로 국세청을 둔다.\n";

/// 현행 판은 `GOV`, 옛 판은 `old` 차례대로(sha는 `sha0`, `sha1` …).
fn gov_ref(old: &[&str]) -> GovRef {
    let p = pat().expect("정규식");
    let cur = parse_doc(p, "gov.md", &md("정부조직법", GOV)).expect("정부조직법");
    let olds: Vec<(String, Doc)> = old
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let rel = format!("gov_old/sha{i}.md");
            let d = parse_doc(p, &rel, &md("정부조직법", b)).expect("옛 판");
            (format!("sha{i}"), d)
        })
        .collect();
    GovRef::build(p, &cur, &olds)
}

fn scan_with(laws: &[LawDoc], g: &GovRef) -> ScanOut {
    let p = pat().expect("정규식");
    run(p, laws, Some(g), (2026, 12, 11))
}

fn scan(laws: &[LawDoc]) -> ScanOut {
    scan_with(laws, &gov_ref(&[OLD_GOV]))
}

fn n(o: &ScanOut, k: Kind) -> usize {
    o.cands.iter().filter(|c| c.kind == k).count()
}

fn act(body: &str) -> Vec<LawDoc> {
    vec![law("시험법", Level::Act, "시험법", body)]
}

fn tmp(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("taxcus 시험 {tag} {}", std::process::id()))
}

#[test]
fn dangling_ref_catch_and_pass() {
    let o = scan(&act("##### 제1조 (목적)\n\n제9조에 따른다.\n"));
    assert_eq!(n(&o, Kind::DanglingRef), 1);
    let o = scan(&act("##### 제1조 (목적)\n\n제1조에 따른다.\n"));
    assert_eq!(n(&o, Kind::DanglingRef), 0);
}

#[test]
fn dangling_path_and_wrong_level() {
    let body = "##### 제1조 (목적)\n\n제2조제1항에 따른다. 제2조제3호에 따른다. 제2조제2호에 따른다.\n\n##### 제2조 (정의)\n\n다음 각 호와 같다.\n\n  1\\. 가\n  2\\. 나\n";
    let o = scan(&act(body));
    assert_eq!(n(&o, Kind::WrongLevel), 1);
    assert_eq!(n(&o, Kind::DanglingRef), 1);
    assert_eq!(n(&o, Kind::MissingList), 0);
    let o = scan(&act(
        "##### 제1조 (목적)\n\n제2조제1호에 따른다.\n\n##### 제2조 (정의)\n\n다음 각 호와 같다.\n\n  1\\. 가\n",
    ));
    assert_eq!(n(&o, Kind::WrongLevel) + n(&o, Kind::DanglingRef), 0);
}

#[test]
fn ref_to_inactive() {
    let o = scan(&act(
        "##### 제1조 (목적)\n\n제2조에 따른다.\n\n##### 제2조\n\n삭제 <2020.1.1>\n",
    ));
    assert_eq!(n(&o, Kind::RefToInactive), 1);
    let o = scan(&act(
        "##### 제1조 (목적)\n\n제2조에 따른다.\n\n##### 제2조 (정의)\n\n살아 있다.\n",
    ));
    assert_eq!(n(&o, Kind::RefToInactive), 0);
}

#[test]
fn delegation_gap() {
    let a = "##### 제1조 (목적)\n\n대통령령으로 정하는 바에 따른다.\n\n##### 제2조 (세율)\n\n세율은 대통령령으로 정한다.\n";
    let lacks = [
        law("시험법", Level::Act, "시험법", a),
        law(
            "시험법",
            Level::Decree,
            "시험법 시행령",
            "##### 제1조 (목적)\n\n법 제1조에 따른다.\n",
        ),
    ];
    let o = scan(&lacks);
    assert_eq!(n(&o, Kind::DelegationGap), 1);
    assert_eq!(o.deleg.len(), 2);
    let ranged = [
        law("시험법", Level::Act, "시험법", a),
        law(
            "시험법",
            Level::Decree,
            "시험법 시행령",
            "##### 제1조 (목적)\n\n법 제1조부터 제2조까지에 따른다.\n",
        ),
    ];
    assert_eq!(n(&scan(&ranged), Kind::DelegationGap), 0);
    let o = scan(&act(a));
    assert_eq!(n(&o, Kind::DelegationGap), 0);
    assert_eq!(o.delegation_lower_missing, 2);
}

#[test]
fn duplicate_and_gap() {
    let o = scan(&act("##### 제1조 (가)\n\n가.\n\n##### 제1조 (나)\n\n나.\n"));
    assert_eq!(n(&o, Kind::DuplicateDesignation), 1);
    let o = scan(&act("##### 제1조 (가)\n\n가.\n\n##### 제3조 (다)\n\n다.\n"));
    assert_eq!(n(&o, Kind::DesignationGap), 1);
    let o = scan(&act(
        "##### 제1조 (가)\n\n가.\n\n##### 제1조의2 (나)\n\n나.\n\n##### 제2조\n\n삭제 <2020.1.1>\n\n##### 제3조 (다)\n\n**①** 가.\n\n**②** 나.\n",
    ));
    assert_eq!(
        n(&o, Kind::DesignationGap) + n(&o, Kind::DuplicateDesignation),
        0
    );
    let o = scan(&act("##### 제1조 (가)\n\n**①** 가.\n\n**③** 다.\n"));
    assert_eq!(n(&o, Kind::DesignationGap), 1);
}

#[test]
fn figure_slip() {
    let o = scan(&act("##### 제1조 (기한)\n\n10일(아흐레) 안에 한다.\n"));
    assert_eq!(n(&o, Kind::FigureSlip), 1);
    let o = scan(&act(
        "##### 제1조 (기한)\n\n10일(열흘) 안에 한다. 3분의 1(삼분의 일)을 넘지 않는다.\n",
    ));
    assert_eq!(n(&o, Kind::FigureSlip), 0);
    assert_eq!(o.figure_pairs, 2);
}

#[test]
fn missing_list() {
    let o = scan(&act(
        "##### 제1조 (가)\n\n**①** 다음 각 호의 사람.\n\n**②** 끝.\n",
    ));
    assert_eq!(n(&o, Kind::MissingList), 1);
    let o = scan(&act(
        "##### 제1조 (가)\n\n**①** 다음 각 호의 사람.\n\n  1\\. 가\n\n**②** 끝.\n",
    ));
    assert_eq!(n(&o, Kind::MissingList), 0);
}

#[test]
fn expired_dates() {
    let o = scan(&act(
        "##### 제1조 (가)\n\n2020년 12월 31일까지 신청한다. <개정 2019.1.1>\n\n2020. 12. 31.까지 낸다.\n",
    ));
    assert_eq!(n(&o, Kind::Expired), 2);
    let o = scan(&act(
        "##### 제1조 (가)\n\n2030년 1월 1일까지 신청한다. 2030. 1. 1.까지 낸다. <개정 2019.1.1>\n",
    ));
    assert_eq!(n(&o, Kind::Expired), 0);
}

#[test]
fn stale_name() {
    let o = scan(&act("##### 제1조 (가)\n\n기획재정부장관이 정한다.\n"));
    assert_eq!(n(&o, Kind::StaleName), 1);
    let o = scan(&act(
        "##### 제1조 (가)\n\n재정경제부장관과 지방국세청장이 정하고 구청장이 따른다.\n",
    ));
    assert_eq!(n(&o, Kind::StaleName), 0);
}

#[test]
fn buchik_is_not_scanned() {
    let o = scan(&act(
        "##### 제1조 (가)\n\n가.\n\n## 부칙\n\n부칙 <제1호,2020.1.1>\n\n제99조에 따른다. 2020년 1월 1일까지 한다.\n",
    ));
    assert_eq!(o.cands.len(), 0);
}

#[test]
fn unresolved_and_chained() {
    let o = scan(&act(
        "##### 제1조 (가)\n\n「다른법」 제5조 및 제7조에 따른다. 구 소득세법 제3조에 따른다.\n",
    ));
    assert_eq!(o.cands.len(), 0);
    assert_eq!(o.unresolved.values().sum::<usize>(), 3);
    let laws = [
        law(
            "시험법",
            Level::Act,
            "시험법",
            "##### 제1조 (가)\n\n「다른법」 제1조 및 제9조에 따른다.\n",
        ),
        law("다른법", Level::Act, "다른법", "##### 제1조 (가)\n\n가.\n"),
    ];
    let o = scan(&laws);
    assert_eq!(n(&o, Kind::DanglingRef), 1);
    assert!(o.cands.iter().any(|c| c.target.starts_with("다른법 제9조")));
}

#[test]
fn korean_numerals() {
    assert_eq!(sino("삼천오백"), Some(3500));
    assert_eq!(sino("이만"), Some(20000));
    assert_eq!(sino("십일"), Some(11));
    assert_eq!(sino("일일"), None);
    assert_eq!(native("열다섯"), Some(15));
    assert_eq!(native("스물"), Some(20));
    assert_eq!(native("하나"), Some(1));
    assert!(korean_values("열흘").contains(&(10, 1)));
    assert!(korean_values("이하").is_empty());
    assert_eq!(csv_field("a,\"b\""), "\"a,\"\"b\"\"\"");
}

#[test]
fn broken_inputs_fail() {
    let p = pat().expect("정규식");
    assert!(parse_doc(p, "a.md", "").is_err());
    assert!(parse_doc(p, "a.md", "   \n\n").is_err());
    assert!(parse_doc(p, "a.md", "# 제목만\n\n##### 제1조 (가)\n").is_err());
    assert!(parse_doc(p, "a.md", "---\n제목: 가\n---\n본문\n").is_err());
    assert!(parse_doc(p, "a.md", "---\n제목: 가\n법령MST: 1\n법령ID: '1'\n본문\n").is_err());
    assert!(load_doc(p, &tmp("없는 곳").join("없음.md"), "없음.md").is_err());
    assert!(bundle::read_log(&tmp("없는 곳 2").join("asof_log.tsv")).is_err());
    assert!(bundle::read_requests(&tmp("없는 곳 3").join("요청.jsonl")).is_err());
}

#[test]
fn bad_tables_fail() {
    let dir = tmp("깨진 표");
    std::fs::create_dir_all(&dir).expect("폴더");
    let log = dir.join("asof_log.tsv");
    std::fs::write(&log, "칸\t둘\n").expect("쓰기");
    assert!(bundle::read_log(&log).is_err());
    std::fs::write(&log, "").expect("쓰기");
    assert!(bundle::read_log(&log).is_err());
    let req = dir.join("요청 파일.jsonl");
    std::fs::write(&req, "{깨진 json\n").expect("쓰기");
    assert!(bundle::read_requests(&req).is_err());
    std::fs::write(&req, "{\"kind\": \"history\"}\n").expect("쓰기");
    assert!(bundle::read_requests(&req).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn end_to_end_writes_outputs() {
    let root = tmp("전체 흐름");
    let src = root.join("legalize");
    let w = |rel: &str, text: &str| {
        let p = src.join(rel);
        std::fs::create_dir_all(p.parent().expect("부모")).expect("폴더");
        std::fs::write(&p, text).expect("쓰기");
    };
    w(
        "asof_log.tsv",
        "시험법\t법률\t시험법\t1\t20260101\t2\tabc\t1\n정부조직법\t법률\t정부조직법\t9\t20261002\t-\tdef\t9\n",
    );
    w(
        "asof/시험법/법률.md",
        &md(
            "시험법",
            "##### 제1조 (목적)\n\n제9조에 따르고 대통령령으로 정한다.\n",
        ),
    );
    w("asof/정부조직법/법률.md", &md("정부조직법", GOV));
    let commits = json!([
        {"commit": {"message": "법률: 시험법 (일부개정)\n\n공포일자: 2024-01-01\n법령MST: 1", "author": {"date": "2024-01-01T00:00:00Z"}}},
        {"commit": {"message": "법률: 시험법 (제정)\n\n공포일자: 2001-01-01\n법령MST: 0", "author": {"date": "2001-01-01T00:00:00Z"}}}
    ]);
    w("commits/시험법__법률.json", &commits.to_string());
    let hier = root.join("lawgokr");
    std::fs::create_dir_all(&hier).expect("폴더");
    let inner =
        json!({"체계": {"법령": "시험법", "법령ID": "000001", "행정규칙": ["시험 규정 (훈령)"]}})
            .to_string();
    let env = json!({"jsonrpc": "2.0", "result": {"content": [{"type": "text", "text": inner}]}});
    std::fs::write(hier.join("001_hier_시험법.json"), env.to_string()).expect("쓰기");
    let req = root.join("요청.jsonl");
    std::fs::write(
        &req,
        "{\"kind\": \"law\", \"law_name\": \"시험법\", \"mst\": \"1\", \"ef_yd\": \"20260101\", \"kind_name\": \"법률\", \"domain\": \"tax\"}\n",
    )
    .expect("쓰기");
    let opts = Opts {
        src: src.clone(),
        lawgokr: hier,
        requests: req,
        as_of: "2026-12-11".to_string(),
        domains_out: Some(root.join("domains")),
        t2_out: Some(root.join("t2")),
        gov_old: Some(root.join("gov_old")),
        central_web: None,
    };
    std::fs::create_dir_all(root.join("gov_old")).expect("폴더");
    std::fs::write(
        root.join("gov_old").join("abc123.md"),
        md("정부조직법", OLD_GOV),
    )
    .expect("쓰기");
    bundle::run(&opts, Mode::All).expect("실행");
    let read = |rel: &str| std::fs::read_to_string(root.join(rel)).expect("읽기");
    let b: Value = serde_json::from_str(&read("domains/tax/bundle.json")).expect("json");
    let l = &b["laws"][0];
    assert_eq!(l["node_id"], "KR:act:000001:20260101");
    assert_eq!(l["amendments_5y"], 1);
    assert_eq!(l["admrules"][0], "시험 규정 (훈령)");
    let c: Value = serde_json::from_str(&read("domains/customs/bundle.json")).expect("json");
    assert_eq!(c["laws"].as_array().map(|a| a.len()), Some(0));
    assert!(read("t2/candidates.jsonl").contains("\"kind\":\"danglingRef\""));
    assert!(read("domains/tax/delegation.csv").contains("(묶음에 없음)"));
    let s: Value = serde_json::from_str(&read("t2/summary.json")).expect("json");
    assert_eq!(s["by_kind"]["danglingRef"], 1);
    let sr = &s["staleName_reference"];
    assert_eq!(sr["skipped"], false);
    assert_eq!(sr["old_editions"][0]["sha"], "abc123");
    assert_eq!(sr["old_editions"][0]["file"], "gov_old/abc123.md");
    assert!(s["node_id_check"]["checked"].as_u64().unwrap_or(0) > 0);
    assert_eq!(s["node_id_check"]["mismatched"], 0);
    let no_old = Opts {
        gov_old: Some(root.join("없는 폴더")),
        ..opts.clone()
    };
    assert!(bundle::run(&no_old, Mode::All).is_err());
    let bad = Opts {
        as_of: "2026/12/11".to_string(),
        ..opts.clone()
    };
    assert!(bundle::run(&bad, Mode::All).is_err());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn paren_chain_and_empty_target() {
    let o = scan(&act(
        "##### 제1조 (가)\n\n「다른법」 제5조(제7조에 따른 것을 포함한다), 제9조에 따른다.\n",
    ));
    assert_eq!(o.cands.len(), 0);
    assert_eq!(o.unresolved.values().sum::<usize>(), 3);
    let laws = [
        law("빈법", Level::Act, "빈법", "가."),
        law(
            "빈법",
            Level::Decree,
            "빈법 시행령",
            "##### 제1조 (가)\n\n법 제3조에 따른다.\n",
        ),
    ];
    let o = scan(&laws);
    assert_eq!(n(&o, Kind::DanglingRef), 0);
    assert_eq!(o.unresolved.get("대상 파일 본문에 조 없음"), Some(&1));
}

#[test]
fn quoted_and_qualifier_chain() {
    let laws = [
        law("시험법", Level::Act, "시험법", "##### 제1조 (가)\n\n**①** 가.\n\n##### 제2조 (나)\n\n**①** 나.\n"),
        law("시험법", Level::Decree, "시험법 시행령", "##### 제1조 (가)\n\n법 제1조제1항 단서 및 제2조제1항 단서에서 \"제9조에 따른 것\"이란 가.\n"),
    ];
    let o = scan(&laws);
    assert_eq!(n(&o, Kind::DanglingRef), 0);
    assert_eq!(o.unresolved.get("따옴표 안 인용"), Some(&1));
}

#[test]
fn same_law_chain_line_787() {
    let laws = [
        law(
            "관세법",
            Level::Act,
            "관세법",
            "##### 제97조 (재수출면세)\n\n**①** 가.\n\n**②** 나.\n\n**③** 다.\n",
        ),
        law(
            "개별소비세법",
            Level::Decree,
            "개별소비세법 시행령",
            "##### 제33조 (가)\n\n**①** 다만, 「관세법」에 따라 관세를 감면받은 물품인 경우로서 같은 법 제97조제3항 또는 제102조제2항에 따라 납부해야 한다.\n",
        ),
    ];
    let o = scan(&laws);
    let d: Vec<_> = o
        .cands
        .iter()
        .filter(|c| c.kind == Kind::DanglingRef)
        .collect();
    assert_eq!(
        d.len(),
        1,
        "{:?}",
        d.iter().map(|c| &c.target).collect::<Vec<_>>()
    );
    assert!(d[0].target.starts_with("관세법 제102조"), "{}", d[0].target);
    assert_eq!(o.unresolved.get("같은 법 앞 인용 없음"), None);
}

#[test]
fn dongjo_resolves_to_prior_article() {
    let body = |hang: u32| {
        format!("##### 제1조 (가)\n\n**①** 가.\n\n**②** 나.\n\n**③** 다.\n\n##### 제2조 (나)\n\n제1조제1항에 따르고 동조 제{hang}항에 따른다.\n\n##### 제3조 (다)\n\n**①** 가.\n")
    };
    let o = scan(&act(&body(3)));
    assert_eq!(n(&o, Kind::DanglingRef), 0);
    let o = scan(&act(&body(4)));
    let d: Vec<_> = o
        .cands
        .iter()
        .filter(|c| c.kind == Kind::DanglingRef)
        .collect();
    assert_eq!(d.len(), 1);
    assert!(d[0].target.contains("제1조"), "{}", d[0].target);
    assert_eq!(d[0].evidence["anchor"], "same-jo");
}

#[test]
fn hangul_before_dong_is_not_a_cite() {
    let p = pat().expect("정규식");
    let cur = Some(Num::new(1, 0));
    assert!(extract(p, "농업협동조합과 공동항만에 따른다.", Level::Act, cur).is_empty());
    assert_eq!(
        extract(p, "제2조에 따르고 동조 제1항에 따른다.", Level::Act, cur).len(),
        2
    );
    let o = scan(&act(
        "##### 제1조 (가)\n\n농업협동조합과 공동항만에 따른다.\n",
    ));
    assert_eq!(o.cites_total, 0);
    assert_eq!(o.unresolved.values().sum::<usize>(), 0);
}

#[test]
fn node_ids_follow_spec() {
    let p = pat().expect("정규식");
    let base = "KR:decree:005308:20261130";
    let a = node_join(base, Num::new(33, 0), Some(1), None, None);
    assert_eq!(a, "KR:decree:005308:20261130#33-1");
    let b = node_join(
        base,
        Num::new(5, 2),
        None,
        Some(Num::new(3, 2)),
        Some(Num::new(1, 0)),
    );
    assert_eq!(b, "KR:decree:005308:20261130#5_2-0-3_2-1");
    for ok in [a.as_str(), b.as_str(), base] {
        assert!(node_id_ok(p, ok), "{ok}");
    }
    for bad in [
        "KR:시험법",
        "KR:act:1:20260101",
        "KR:act:000001:20260101#제1조",
        "KR:act:000001:20260101#1-",
    ] {
        assert!(!node_id_ok(p, bad), "{bad}");
    }
    let o = scan(&act(
        "##### 제1조 (목적)\n\n제9조에 따르고 대통령령으로 정한다.\n",
    ));
    assert!(o.node_check.checked > 0);
    assert_eq!(o.node_check.mismatched, 0);
    let c = o
        .cands
        .iter()
        .find(|c| c.kind == Kind::DanglingRef)
        .expect("후보");
    assert!(c.node.ends_with("#1-0"), "{}", c.node);
}

#[test]
fn stale_name_uses_old_editions() {
    let old = "##### 제1조 (환경부)\n\n**①** 환경부장관 소속으로 기상청을 둔다.\n";
    let g = gov_ref(&[old]);
    assert!(g.old_only.contains_key("환경부"));
    assert!(!g.old_only.contains_key("국세청"));
    let said = |who: &str| act(&format!("##### 제1조 (가)\n\n{who}장관이 정한다.\n"));
    assert_eq!(n(&scan_with(&said("환경부"), &g), Kind::StaleName), 1);
    assert_eq!(n(&scan_with(&said("재정경제부"), &g), Kind::StaleName), 0);
    assert_eq!(
        n(&scan_with(&said("미래창조과학부"), &g), Kind::StaleName),
        0
    );
    let empty = gov_ref(&[]);
    assert_eq!(n(&scan_with(&said("환경부"), &empty), Kind::StaleName), 0);
    assert_eq!(empty.summary()["skipped"], true);
    assert_eq!(g.summary()["old_editions"][0]["sha"], "sha0");
}

#[test]
fn v3_circled_paras_21_to_50() {
    let body = "##### 제15조 (서식)\n\n**⑳** 가.\n\n  1\\. 가\n  2\\. 나\n\n**㉑** ㉑ 나.\n\n  1\\. 다\n  2\\. 라\n\n**㉒** ㉒ 다.\n\n  1\\. 마\n\n##### 제16조 (준용)\n\n제15조제21항 및 제22항을 준용한다.\n";
    let o = scan(&act(body));
    assert_eq!(n(&o, Kind::DuplicateDesignation), 0);
    assert_eq!(n(&o, Kind::DanglingRef), 0);
}

#[test]
fn v3_particle_iyeong_and_same_statute() {
    let laws = [
        law(
            "시험법",
            Level::Act,
            "시험법",
            "##### 제25조 (가)\n\n**①** 가.\n\n**②** 나.\n\n**④** 라.\n",
        ),
        law(
            "시험법",
            Level::Decree,
            "시험법 시행령",
            "##### 제98조 (나)\n\n**①** 가.\n\n##### 제138조 (다)\n\n**①** 가.\n\n  1\\. 가\n  2\\. 나\n",
        ),
        law(
            "시험법",
            Level::Rule,
            "시험법 시행규칙",
            "##### 제1조 (라)\n\n물품이 영 제98조제1항에 따르고, 건축물(4층 이상은 제외한다)이 영 제138조제1항제2호에 따른다. 법 제25조제2항 및 영 제98조제1항에 따르고 같은 법 제25조제4항 및 같은 영 제138조제1항에 따른다.\n",
        ),
    ];
    let o = scan(&laws);
    assert_eq!(
        n(&o, Kind::DanglingRef),
        0,
        "{:?}",
        o.cands
            .iter()
            .map(|c| (&c.kind, &c.target))
            .collect::<Vec<_>>()
    );
}

#[test]
fn v3_treaty_decimal_and_annex() {
    let body = "##### 제24조 (조사)\n\n  1\\. 협정 제2.11조제5항과 미합중국과의 협정 제4.3조제3항부터 제6항까지 및 유럽연합 협정 부속서 Ⅰ 제16조제1항에 따른다.\n";
    let o = scan(&act(body));
    assert_eq!(n(&o, Kind::DanglingRef), 0);
    assert_eq!(n(&o, Kind::WrongLevel), 0);
    assert!(o.unresolved.get("협정·조약 조문").copied().unwrap_or(0) >= 3);
}

#[test]
fn v3_multiline_bracket_block_and_unclosed_guard() {
    let body = "##### 제1조 (가)\n\n**①** 다음 각 호의 물품.\n\n  1\\. 가\n\n[법률 제9921호 부칙 제1조 단서규정\n< 아 래 >\n① 다음 각 호의 물품.\n산업통상자원부장관이 고시한 것.]\n\n##### 제2조 (나)\n\n제99조에 따른다.\n";
    let o = scan(&act(body));
    assert_eq!(n(&o, Kind::MissingList), 0);
    assert_eq!(n(&o, Kind::StaleName), 0);
    assert_eq!(n(&o, Kind::DanglingRef), 1);

    // 닫히지 않은 대괄호는 뒤쪽 조문을 삼키지 않는다.
    let unclosed =
        "##### 제1조 (가)\n\n[법률 제9921호 깨진 주석\n\n##### 제2조 (나)\n\n제99조에 따른다.\n";
    let o2 = scan(&act(unclosed));
    assert_eq!(n(&o2, Kind::DanglingRef), 1);
}

#[test]
fn v3_box_tables_ho_and_heavy_dot() {
    let body = "##### 제1조 (호별표)\n\n**①** 다음 각 호의 세율.\n\n<img src=\"x\" alt=\"x\">\n┌──┬────┬────┐\n│호별│과세표준│세율│\n├──┼────┼────┤\n│1   │가     │10% │\n│2   │나     │20% │\n│3   │삭제 <2010.12.30>│   │\n└──┴────┴────┘\n</img>\n\n##### 제2조 (인지표)\n\n**①** 과세문서는 다음과 같다.\n\n┏━━━━━━━━┯━━━━┓\n┃1. 부동산 증서│1만원┃\n┃2.금전소비대차│2만원┃\n┃   1.5%       │     ┃\n┖━━━━━━━━┷━━━━┚\n\n##### 제3조 (인용)\n\n제1조제1항제2호와 제2조제1항제2호에 따르고, 제1조제1항제3호도 본다.\n";
    let o = scan(&act(body));
    assert_eq!(n(&o, Kind::MissingList), 0);
    assert_eq!(n(&o, Kind::DanglingRef), 0);
    assert_eq!(n(&o, Kind::RefToInactive), 1);
}

#[test]
fn v3_lexical_scope_and_paren_chain_rules() {
    let laws = [
        law(
            "시험법",
            Level::Act,
            "시험법",
            "##### 제21조 (수출)\n\n**①** 가.\n\n##### 제60조 (가산세)\n\n**①** 가.\n\n**②** 나.\n\n  1\\. 가\n  2\\. 나\n\n##### 제68조 (준용)\n\n**①** 가.\n\n**②** 나.\n",
        ),
        law(
            "시험법",
            Level::Decree,
            "시험법 시행령",
            "##### 제31조 (원료)\n\n**①** 가.\n\n  5\\. 원료\n\n##### 제1조 (적용)\n\n**①** 법 제60조제1항(같은 법 제68조제2항에서 준용하는 경우를 포함한다), 같은 조 제2항제1호에 따르고, 법 제21조(제31조제1항제5호에 따른 원료는 제외한다)에 따른다. 법 제21조에서 제31조에 따른 금액을 뺀 금액도 본다.\n",
        ),
    ];
    let o = scan(&laws);
    assert_eq!(
        n(&o, Kind::DanglingRef),
        0,
        "{:?}",
        o.cands
            .iter()
            .map(|c| (&c.kind, &c.target))
            .collect::<Vec<_>>()
    );
}

#[test]
fn v3_definition_parallel_same_hang_and_chain_extensions() {
    let laws = [
        law(
            "지특법",
            Level::Act,
            "지특법",
            "##### 제109조 (가)\n\n**①** 가.\n\n  1\\. 가\n  2\\. 나\n\n##### 제121조의2 (나)\n\n**①** 가.\n\n  1\\. 가\n",
        ),
        law(
            "조특령",
            Level::Decree,
            "조특령",
            "##### 제21조 (가)\n\n**②** 가.\n\n**③** 나.\n",
        ),
        law(
            "지특법",
            Level::Decree,
            "지특법 시행령",
            "##### 제1조 (정의)\n\n**①** 법 제109조제1항제1호에서 \"시설\"이란 「조특령」 제21조제2항에 따른 시설을 말하고, 같은 항 제2호에서 \"설비\"란 「조특령」 제21조제3항에 따른 설비를 말한다.\n\n**②** 「액화석유가스법」 제2조제5호ㆍ제9호 및 제44조제2항, 「형법」 제129조에서 제132조까지, 법 제109조제1항제1호[「조특령」 제21조제2항] 및 제121조의2제1항제1호에 따른다. “제99조에 따른 것”은 제외한다.\n",
        ),
    ];
    let o = scan(&laws);
    assert_eq!(
        n(&o, Kind::DanglingRef),
        0,
        "{:?}",
        o.cands
            .iter()
            .map(|c| (&c.kind, &c.target))
            .collect::<Vec<_>>()
    );
}

#[test]
fn v3_historical_cites_and_expired_ranges() {
    let body = "##### 제1조 (경과)\n\n종전의 제9조(법률 제1호로 개정되기 전의 것을 말한다)에 따르되, 제8조에는 따르지 않는다.\n\n1999년 8월 20일부터 2001년 12월 31일까지의 기간 중에 신축된 주택과 (2024년 12월 31일까지는 100분의 50) 및 2014년 12월 31일까지 분양계약이 체결되지 아니하였을 것은 제외한다. 다만, 2015년 12월 31일까지 면제한다.\n\n##### 제9조\n\n삭제 <2018.1.1>\n";
    let o = scan(&act(body));
    // 종전의 제9조는 제외되지만, 다음 절의 살아 있는 제8조 누락은 그대로 잡혀야 한다.
    assert_eq!(n(&o, Kind::RefToInactive), 0);
    assert_eq!(n(&o, Kind::DanglingRef), 1);
    assert!(o.cands.iter().any(|c| c.target.contains("제8조")));
    // 기간 범위·괄호 경과 세율·과거 요건은 제외되고, 2015-12-31 면제 기한 1건만 잡힌다.
    assert_eq!(n(&o, Kind::Expired), 1);
    assert!(o
        .cands
        .iter()
        .any(|c| c.kind == Kind::Expired && c.target == "2015-12-31"));
}

#[test]
fn v3_unmatched_zero_article_copy_no_gap() {
    let mut l = law(
        "폐지령",
        Level::Decree,
        "폐지령",
        "##### 제0조\n\n폐지한다.\n",
    );
    l.edition_match = false;
    let o = scan(&[l]);
    assert_eq!(n(&o, Kind::DesignationGap), 0);
}

#[test]
fn v3_micro_fixes_ho_space_subitem_treaty_junyong() {
    let laws = [
        law(
            "소득세법",
            Level::Act,
            "소득세법",
            "##### 제88조 (정의)\n\n  6\\. 1세대\n",
        ),
        law(
            "시험법",
            Level::Decree,
            "시험법 시행령",
            "##### 제1조 (특례)\n\n**①** 「소득세법」 제88조제6호의 1세대와 「외국인투자 촉진법」 제2조제1항제4호가목2), 제5조제2항제1호 및 뉴질랜드와의 협정 제7.3조2제5항에 따른다.\n\n**②** 「외국인관광객 특례규정」 제5조의2제2항 내지 제5항, 제10조의2를 준용한다. 이 경우 제10조의2중 “갑”은 “을”로 본다.\n",
        ),
    ];
    let o = scan(&laws);
    assert_eq!(
        n(&o, Kind::DanglingRef),
        0,
        "{:?}",
        o.cands
            .iter()
            .map(|c| (&c.kind, &c.target))
            .collect::<Vec<_>>()
    );
}

#[test]
fn v3_cos_review_p0_p1_regressions() {
    // P0-01: 이 법 ... 같은 법 (동일 법령) 누락 방지
    let o = scan(&act(
        "##### 제1조 (가)\n\n이 법 제1조에 따르고 같은 법 제99조에 따른다.\n",
    ));
    assert_eq!(n(&o, Kind::DanglingRef), 1);
    assert!(o.cands.iter().any(|c| c.target.contains("제99조")));

    // P0-02: 닫힌 괄호 안 외부법이 바깥 `같은 법`으로 유출되지 않아야 함
    let laws = [
        law("시험법", Level::Act, "시험법", "##### 제1조 (가)\n\n가.\n"),
        law(
            "시험법",
            Level::Decree,
            "시험법 시행령",
            "##### 제1조 (가)\n\n법 제1조(「다른법」 제1조에 따른 경우를 포함한다)에 따르고, 같은 법 제99조에 따른다.\n",
        ),
    ];
    let o = scan(&laws);
    assert_eq!(n(&o, Kind::DanglingRef), 1);
    assert!(o.cands.iter().any(|c| c.target == "시험법 제99조"));

    // P0-04: `종전의 세율을 적용받은 자는 제99조`는 현행 인용으로 잡혀야 함
    let o = scan(&act(
        "##### 제1조 (가)\n\n종전의 세율을 적용받은 자는 제99조에 따른다.\n",
    ));
    assert_eq!(n(&o, Kind::DanglingRef), 1);

    // P0-05: 무관한 앞 문장의 외부 참조가 준용 치환 판정에 번지지 않아야 함
    let o = scan(&act(
        "##### 제1조 (가)\n\n「다른법」 제1조에 따른다. 제2조를 준용한다. 이 경우 제99조중 신고에 관한 규정은 적용하지 않는다.\n\n##### 제2조 (나)\n\n나.\n",
    ));
    assert_eq!(n(&o, Kind::DanglingRef), 1);

    // P0-06: 따옴표로 제외한 인용은 `같은 조` 선행 대상에서 제외
    let o = scan(&act(
        "##### 제1조 (가)\n\n제1조에 따라 “제2조”라는 문구를 표시하고 같은 조 제99항에 따른다.\n\n##### 제2조 (나)\n\n나.\n",
    ));
    assert_eq!(n(&o, Kind::DanglingRef), 1);
    assert!(o.cands.iter().any(|c| c.target == "시험법 제1조제99항"));

    // P0-07: 자체 종결 `<img .../>` 뒤 정상 본문이 누락되지 않아야 함
    let o = scan(&act(
        "##### 제1조 (계산)\n\n<img src=\"formula.png\"/>\n제99조에 따른다.\n",
    ));
    assert_eq!(n(&o, Kind::DanglingRef), 1);

    // P0-08 & P0-09: `┣` 구분선 및 숫자로 시작하는 표 내부 호(`┃1. 1년 미만`)
    let o = scan(&act(
        "##### 제1조 (표)\n\n**①** 다음 각 호.\n\n┏━━━━━━━━┳━━━━┓\n┃1. 1년 미만 보유한 주택│10%┃\n┣━━━━━━━━╋━━━━┫\n┃2. 건물│20%┃\n┗━━━━━━━━┻━━━━┛\n\n##### 제2조 (인용)\n\n제1조제1항제1호 및 제1조제1항제2호에 따른다.\n",
    ));
    assert_eq!(n(&o, Kind::DanglingRef), 0);
    assert_eq!(n(&o, Kind::MissingList), 0);

    // P0-11: 항 내부 호가 삭제된 상태에서 항 생략 인용 시 refToInactive 탐지
    let o = scan(&act(
        "##### 제1조 (가)\n\n제2조제1호에 따른다.\n\n##### 제2조 (나)\n\n**①** 나.\n\n  1\\. 삭제 <2020.1.1>\n",
    ));
    assert_eq!(n(&o, Kind::RefToInactive), 1);

    // P1-04: `제1항목`은 조문 참조가 아님
    let o = scan(&act("##### 제1조 (가)\n\n제1항목의 금액을 합산한다.\n"));
    assert_eq!(n(&o, Kind::DanglingRef), 0);
    assert_eq!(o.cites_total, 0);

    // P2-01: 원문자 경계(㉟=35, ㊱=36, ㊿=50, <51>=51)
    let p = pat().expect("정규식");
    let d = parse_doc(
        p,
        "circled.md",
        &md(
            "시험법",
            "##### 제1조 (가)\n\n**㉟** 35.\n\n**㊱** 36.\n\n**㊿** 50.\n\n**<51>** 51.\n",
        ),
    )
    .expect("파싱");
    let nums: Vec<u32> = d.articles[0].paras.iter().map(|x| x.num).collect();
    assert_eq!(nums, vec![35, 36, 50, 51]);

    // COS 30-sample expired 과거 완료형 자격 한정 제외 + SHA-256 표준 벡터 검증
    let ex = scan(&act(
        "##### 제1조 (특례)\n\n2025년 12월 31일까지 출자함으로써 취득한 주식등과 2018년 12월 31일까지 공급받은 용역 및 2020년 12월 31일까지 공급한 분은 제외하고, 2012년 12월 31일까지 양도함으로써 발생하는 소득은 적용하지 아니한다.\n",
    ));
    assert_eq!(n(&ex, Kind::Expired), 1);
    assert_eq!(ex.cands[0].target, "2012-12-31");
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn cos_pass2_root_cause_fixes() {
    // 1. 외부 법령 병렬 인용(`같은 법 제45조에 따라 ... 자 및 제45조의2에 따라 ... 자`)
    let o = scan(&act(
        "##### 제101조 (과세)\n\n「자동차관리법」 제45조에 따라 지정정비사업자로 지정된 자 및 제45조의2에 따라 종합검사 지정정비사업자로 지정된 자.\n",
    ));
    assert_eq!(n(&o, Kind::DanglingRef), 0);

    // 2. 보충 제외 절(`재정경제부령으로 정하는 것을 제외하고는`)은 delegationGap 제외,
    //    반면 `재정경제부령으로 정하는 자는 제외한다`는 유지
    let laws = [
        law(
            "관세특례법",
            Level::Decree,
            "관세특례법 시행령",
            "##### 제53조 (서식)\n\n재정경제부령으로 정하는 것을 제외하고는 관세청장이 정하여 고시한다.\n\n##### 제54조 (제외)\n\n재정경제부령으로 정하는 자는 제외한다.\n",
        ),
        law(
            "관세특례법",
            Level::Rule,
            "관세특례법 시행규칙",
            "##### 제1조 (목적)\n\n가.\n",
        ),
    ];
    let o = scan(&laws);
    assert_eq!(n(&o, Kind::DelegationGap), 1);
    assert!(o.cands.iter().any(|c| c.node.contains("#54")));

    // 3. `종전의 「법인세법」(법률 제15222호로 개정된 것을 말한다) 제56조제7항` 및 후속 `같은 법`/`같은 조`
    let laws = [
        law(
            "법인세법",
            Level::Act,
            "법인세법",
            "##### 제56조 (삭제)\n\n**⑤** 삭제 <2018.12.24>\n\n**⑥** 삭제 <2018.12.24>\n\n**⑦** 삭제 <2018.12.24>\n",
        ),
        law(
            "조세특례제한법",
            Level::Act,
            "조세특례제한법",
            "##### 제100조의32 (환류)\n\n**①** 직전 사업연도에 종전의 「법인세법」(법률 제15222호로 개정된 것을 말한다) 제56조제7항에 따라 공제한다.\n\n**②** 「법인세법」(법률 제16008호로 개정되기 전의 것을 말한다) 제56조제5항에서 같은 조 제6항을 빼고 같은 법 제56조제7항을 더한다.\n",
        ),
    ];
    let o = scan(&laws);
    assert_eq!(n(&o, Kind::RefToInactive), 0);
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }
    fn range(&mut self, lo: u32, hi_excl: u32) -> u32 {
        lo + (self.next() % u64::from(hi_excl - lo)) as u32
    }
}

fn para_marker(k: u32) -> String {
    match k {
        1..=20 => char::from_u32(0x2460 + k - 1).expect("①-⑳").to_string(),
        21..=35 => char::from_u32(0x3251 + k - 21).expect("㉑-㉟").to_string(),
        36..=50 => char::from_u32(0x32B1 + k - 36).expect("㊱-㊿").to_string(),
        _ => format!("<{k}>"),
    }
}

#[test]
fn prop_circled_numerals_1_to_80() {
    let mut rng = Rng(0x2026_1214_0001);
    let p = pat().expect("정규식");
    for case_i in 0..60u32 {
        let count = rng.range(21, 65);
        let mut body = String::from("##### 제1조 (다항 조문)\n\n");
        for k in 1..=count {
            body.push_str(&format!("**{}** 내용 {k}.\n\n", para_marker(k)));
        }
        let d = parse_doc(p, "prop.md", &md("시험법", &body)).expect("파싱");
        let got: Vec<u32> = d.articles[0].paras.iter().map(|x| x.num).collect();
        let exp: Vec<u32> = (1..=count).collect();
        assert_eq!(got, exp, "case {case_i} count={count}");
        let o = scan(&act(&body));
        assert_eq!(n(&o, Kind::DuplicateDesignation), 0, "case {case_i}");
        assert_eq!(n(&o, Kind::DesignationGap), 0, "case {case_i}");

        // 양성 대조군: 임의 1개 항을 빠뜨리면 designationGap 1건 반드시 탐지
        let drop_k = rng.range(1, count);
        let mut gapped = String::from("##### 제1조 (누락 대조)\n\n");
        for k in 1..=count {
            if k != drop_k {
                gapped.push_str(&format!("**{}** 내용 {k}.\n\n", para_marker(k)));
            }
        }
        let og = scan(&act(&gapped));
        assert!(
            n(&og, Kind::DesignationGap) >= 1,
            "positive control missed gap at {drop_k}/{count} (case {case_i})"
        );
    }
    // 축소 실패 시드 고정 확인: ㉑ 중복 시 duplicateDesignation 탐지
    let dup = scan(&act(
        "##### 제1조 (중복 대조)\n\n**⑳** 20.\n\n**㉑** 21a.\n\n**㉑** 21b.\n",
    ));
    assert_eq!(n(&dup, Kind::DuplicateDesignation), 1);
}

#[test]
fn prop_treaty_decimals_and_annex() {
    let mut rng = Rng(0x2026_1214_0002);
    let annexes = ["부속서 2-가", "부속서 3-나 제1장", "부속서 IV", "부속서 A"];
    for case_i in 0..60u32 {
        let a = rng.range(1, 25);
        let b = rng.range(1, 30);
        let c = rng.range(1, 9);
        let h = rng.range(1, 8);
        let ax = annexes[(rng.next() as usize) % annexes.len()];
        let body = format!(
            "##### 제1조 (협정)\n\n협정 제{a}.{b}조제{h}항, 제{a}.{b}.{c}조, 제{a}.{b}조{c}제{h}항 및 {ax} 제{a}조에 따른다.\n"
        );
        let o = scan(&act(&body));
        assert_eq!(
            n(&o, Kind::DanglingRef),
            0,
            "treaty FP case {case_i}: {body}"
        );
        assert_eq!(
            n(&o, Kind::WrongLevel),
            0,
            "treaty wrongLevel case {case_i}"
        );

        // 양성 대조군: 같은 줄에 실제 없는 일반 조문 제99조제{h}항을 넣으면 반드시 danglingRef 탐지
        let pos = format!("{body} 또한 제99조제{h}항에 따른다.\n");
        let op = scan(&act(&pos));
        assert_eq!(
            n(&op, Kind::DanglingRef),
            1,
            "positive control missed case {case_i}"
        );
    }
}

#[test]
fn prop_expired_ranges_past_participles_and_active_sunsets() {
    let mut rng = Rng(0x2026_1214_0003);
    let past_quals = [
        "취득한 주택",
        "공급받은 용역",
        "공급한 재화",
        "체결된 계약",
        "신축된 건축물",
        "양도한 주식",
        "가입한 근로자",
        "출자한 금액",
    ];
    let active_verbs = [
        "적용한다.",
        "면제한다.",
        "신청한다.",
        "제출하여야 한다.",
        "수입신고하는 분에만 적용한다.",
    ];
    for case_i in 0..60u32 {
        let y1 = rng.range(2005, 2020);
        let y2 = rng.range(y1, 2025);
        let m = rng.range(1, 13);
        let d = rng.range(1, 28);
        let pq = past_quals[(rng.next() as usize) % past_quals.len()];
        let av = active_verbs[(rng.next() as usize) % active_verbs.len()];
        // 1) 과거 기간 범위 + 과거 완료형 자격 한정 -> expired 0건
        let neg = format!(
            "##### 제1조 (특례)\n\n{y1}년 {m}월 {d}일부터 {y2}년 12월 31일까지의 기간 중 {y2}년 {m}월 {d}일까지 {pq}에 대해서는 공제한다.\n"
        );
        let on = scan(&act(&neg));
        assert_eq!(n(&on, Kind::Expired), 0, "expired FP case {case_i}: {neg}");

        // 2) 양성 대조군: 현재 시점(2026-12-13) 이전의 열린 일몰/기한 -> expired 1건 탐지
        let pos = format!("##### 제1조 (일몰)\n\n내국인은 {y2}년 {m}월 {d}일까지 {av}\n");
        let op = scan(&act(&pos));
        assert_eq!(
            n(&op, Kind::Expired),
            1,
            "positive control missed case {case_i}: {pos}"
        );
    }
}

#[test]
fn prop_historical_parallel_and_exclusion_delegation() {
    let mut rng = Rng(0x2026_1214_0004);
    let nouns = ["사업자", "조합원", "투자회사", "검사대행자", "납세의무자"];
    let excl_objs = [
        "것을 제외하고",
        "서식을 제외하고",
        "사항을 제외하고",
        "바를 제외하고",
    ];
    for case_i in 0..50u32 {
        let law_no = rng.range(10000, 19999);
        let art_a = rng.range(10, 40);
        let art_b = art_a + 1;
        let noun = nouns[(rng.next() as usize) % nouns.len()];
        let eo = excl_objs[(rng.next() as usize) % excl_objs.len()];

        // 1) 과거 법령(괄호 법률번호 포함) + 같은 법/같은 조 -> refToInactive 0건, 양성 대조 현행 인용 -> 1건
        let laws_h = [
            law(
                "기준법",
                Level::Act,
                "기준법",
                &format!("##### 제{art_a}조 (삭제)\n\n**①** 삭제 <2020.1.1>\n\n**②** 삭제 <2020.1.1>\n"),
            ),
            law(
                "인용법",
                Level::Act,
                "인용법",
                &format!(
                    "##### 제1조 (경과)\n\n직전 연도에 종전의 「기준법」(법률 제{law_no}호로 개정된 것을 말한다) 제{art_a}조제1항 및 같은 조 제2항과 같은 법 제{art_a}조제1항에 따른다.\n"
                ),
            ),
        ];
        assert_eq!(
            n(&scan(&laws_h), Kind::RefToInactive),
            0,
            "hist FP case {case_i}"
        );

        let laws_h_pos = [
            laws_h[0].clone(),
            law(
                "인용법",
                Level::Act,
                "인용법",
                &format!("##### 제1조 (현행)\n\n「기준법」 제{art_a}조제1항에 따른다.\n"),
            ),
        ];
        assert_eq!(
            n(&scan(&laws_h_pos), Kind::RefToInactive),
            1,
            "hist pos case {case_i}"
        );

        // 2) 외부 법령 병렬 인용 -> danglingRef 0건, 양성 대조 단독 bare -> 1건
        let par_neg = format!(
            "##### 제1조 (병렬)\n\n「외부법」 제{art_a}조에 따라 지정된 {noun} 및 제{art_b}조에 따라 등록된 {noun}에 적용한다.\n"
        );
        assert_eq!(
            n(&scan(&act(&par_neg)), Kind::DanglingRef),
            0,
            "par FP case {case_i}"
        );
        let par_pos =
            format!("##### 제1조 (단독)\n\n제{art_b}조에 따라 등록된 {noun}에 적용한다.\n");
        assert_eq!(
            n(&scan(&act(&par_pos)), Kind::DanglingRef),
            1,
            "par pos case {case_i}"
        );

        // 3) 보충 제외 절 -> delegationGap 0건, 양성 대조 실질 위임 -> 1건
        let laws_d = [
            law(
                "세법",
                Level::Decree,
                "세법 시행령",
                &format!(
                    "##### 제1조 (서식)\n\n재정경제부령으로 정하는 {eo}는 국세청장이 고시한다.\n"
                ),
            ),
            law(
                "세법",
                Level::Rule,
                "세법 시행규칙",
                "##### 제1조 (목적)\n\n가.\n",
            ),
        ];
        assert_eq!(
            n(&scan(&laws_d), Kind::DelegationGap),
            0,
            "deleg FP case {case_i}"
        );
        let laws_d_pos = [
            law(
                "세법",
                Level::Decree,
                "세법 시행령",
                "##### 제1조 (위임)\n\n세부 사항은 재정경제부령으로 정한다.\n",
            ),
            laws_d[1].clone(),
        ];
        assert_eq!(
            n(&scan(&laws_d_pos), Kind::DelegationGap),
            1,
            "deleg pos case {case_i}"
        );
    }
}

#[test]
fn ad06_prose_before_unclosed_img_and_formula_block_property() {
    // 1. 관세법 제74조 / 관세법 시행령 제95조① 회귀: `<img alt=...` 앞 본문 및 뒤따르는 항이 누락되면 안 됨
    let laws = [
        law(
            "관세법",
            Level::Act,
            "관세법",
            "##### 제74조 (편익관세)\n\n**②** 편익관세의 적용 대상 국가 및 물품은 대통령령으로 정한다.\n",
        ),
        law(
            "관세법",
            Level::Decree,
            "관세법 시행령",
            "##### 제95조 (편익관세)\n\n**①** 법 제74조에 따라 관세에 관한 편익을 적용받을 수 있는 국가는 다음 표와 같다. <개정 2026. 2. 27.> <img alt=\"지역 국가\n\n**②** 제1항의 표에 따른 국가의 생산물에 적용한다.\n\n**③** 법 제999조는 존재하지 않는 양성 대조 인용이다.\n",
        ),
    ];
    let o = scan(&laws);
    assert_eq!(n(&o, Kind::DelegationGap), 0);
    assert_eq!(n(&o, Kind::DanglingRef), 1);
    assert!(o.cands.iter().any(|c| c.target == "관세법 제999조"));

    // 2. 결정론 시드 속성 시험: `<img alt=...` 앞 본문은 항상 인용을 추출하고, 단독 `<img>...</img>` 수식 블록 내부는 제외
    let mut rng = Rng(0xAD06_2026_1214);
    for case_i in 0..50u32 {
        let art = rng.range(10, 90);
        let laws_p = [
            law(
                "관세법",
                Level::Act,
                "관세법",
                &format!("##### 제{art}조 (위임)\n\n**①** 세부 사항은 대통령령으로 정한다.\n"),
            ),
            law(
                "관세법",
                Level::Decree,
                "관세법 시행령",
                &format!(
                    "##### 제1조 (시행)\n\n**①** 법 제{art}조에 따른 기준은 다음 표와 같다. <img alt=\"표 {case_i}\n\n<img>\n제999조 수식 내부\n</img>\n\n**②** 정상 후속 항.\n"
                ),
            ),
        ];
        let op = scan(&laws_p);
        assert_eq!(
            n(&op, Kind::DelegationGap),
            0,
            "img prose delegation case {case_i}"
        );
        assert_eq!(
            n(&op, Kind::DanglingRef),
            0,
            "img formula block leaked case {case_i}"
        );
    }
}
