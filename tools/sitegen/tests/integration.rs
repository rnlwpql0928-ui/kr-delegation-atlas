use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use sitegen::csv::parse_csv;
use sitegen::html::{build_grounded_jsonld, escape_html};
use sitegen::ids::{
    is_allowed_external_url, is_valid_ef_yd, is_valid_node_id, is_valid_sha256_hex, parse_node_id,
};
use sitegen::ingest::format_path_korean;
use sitegen::json::{self, Json};
use sitegen::model::{BoundOp, DecisionTable, DecisionTableRow, Method, MunicipalDot, Rational};
use sitegen::render::{render_decision_table, select_strip_dots, take_char_prefix};
use sitegen::sha256;
use sitegen::{
    build_site, check_site, manifest_dir, normalize_repo_rel_path, verify_build_inputs_on_disk,
    verify_generated_files, verify_html_page, verify_tracked_repo_shas,
};

struct XorShift64(u64);

impl XorShift64 {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn range(&mut self, lo: u64, hi_excl: u64) -> u64 {
        lo + (self.next_u64() % (hi_excl - lo))
    }
}

fn temp_test_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sitegen_test_{tag}_{pid}_{nanos}"));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn sha256_matches_nist_vectors() {
    assert_eq!(
        sha256::digest_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256::digest_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256::digest_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

#[test]
fn ids_spec_v1_valid_and_invalid_examples() {
    let valid = [
        "KR:act:001814:20260828#9-3",
        "KR:act:001814:20260828#19_13-6",
        "KR:decree:004946:20260828#byeolpyo-1_2",
        "KR:decree:002118:20261112#byeolpyo-1/4.1",
        "KR:admrule:2002630:20260701#1-0",
        "KR:ordin:3040000:2145180:20260227#1-0",
        "KR:ordin:6110000:2000351:20261001",
        "KR:act:001649:20260701#111-1-1-3",
        "KR:act:001649:20260701#reason",
        "KR:ordin:3040000:2145180:20260227#buchik-1579-1-2",
    ];
    for id in valid {
        assert!(is_valid_node_id(id), "expected valid node_id: {id}");
    }

    let invalid = [
        "",
        "KR:act:12345:20260828",
        "KR:ordin:0000000:2145180:20260227#1-0",
        "KR:act:001814:20260230#1",
        "KR:act:001814:20250229#1",
        "KR:act:001814:20260828#",
        "KR:act:001814:20260828#제1조",
        "JP:act:001814:20260828#1",
    ];
    for id in invalid {
        assert!(!is_valid_node_id(id), "expected invalid node_id: {id}");
    }
    assert!(is_valid_ef_yd("20240229"));
    assert!(!is_valid_ef_yd("20250229"));
    assert_eq!(
        parse_node_id("KR:ordin:3040000:2145180:20260227#15-3")
            .unwrap()
            .lg_code
            .as_deref(),
        Some("3040000")
    );
}

#[test]
fn external_url_allowlist_blocks_untrusted_schemes_and_hosts() {
    assert!(is_allowed_external_url(
        "https://www.law.go.kr/LSW/lsInfoP.do?lsId=001649"
    ));
    assert!(is_allowed_external_url(
        "https://www.q-net.or.kr/man004.do?ARTL_SEQ=5252135"
    ));
    assert!(!is_allowed_external_url(
        "http://www.law.go.kr/LSW/lsInfoP.do?lsId=001649"
    ));
    assert!(!is_allowed_external_url("javascript:alert(1)"));
    assert!(!is_allowed_external_url("https://evil.example/law.go.kr"));
}

#[test]
fn jsonld_and_hygiene_gates_reject_defects() {
    let good_ld = build_grounded_jsonld("테스트 제목", "테스트 설명");
    let filler = "상위법 숫자 범위와 전국 지자체 조례 수치 대조 본문 안내 문단입니다. ".repeat(20);
    let good_html = format!(
        "<!doctype html><html><body><main><h1>{}</h1><p>{}</p><h2>테스트 제목</h2><p>테스트 설명</p><p>{}</p><script type=\"application/ld+json\">{}</script></main></body></html>",
        sitegen::html::SITE_NAME,
        sitegen::html::SITE_DESC,
        filler,
        good_ld
    );
    assert!(
        verify_html_page("ok.html", &good_html).is_ok(),
        "unexpected error: {:?}",
        verify_html_page("ok.html", &good_html)
    );

    let bloated_script = format!(
        "<!doctype html><html><body><main><h1>{}</h1><p>{}</p><p>테스트 제목</p><p>테스트 설명</p><script>var x = \"{}\";</script><script type=\"application/ld+json\">{}</script></main></body></html>",
        sitegen::html::SITE_NAME,
        sitegen::html::SITE_DESC,
        "a".repeat(2000),
        good_ld
    );
    assert!(verify_html_page("bloated.html", &bloated_script).is_err());

    let ungrounded = format!(
        "<!doctype html><html><body><main><h1>다른 제목</h1><p>{}</p><script type=\"application/ld+json\">{}</script></main></body></html>",
        filler, good_ld
    );
    assert!(verify_html_page("bad.html", &ungrounded).is_err());

    let dangling = format!(
        "<!doctype html><html><body><main><h1>제목</h1><p>{}</p><script type=\"application/ld+json\">{{\"@context\":\"https://schema.org\",\"@graph\":[{{\"@id\":\"#page\",\"@type\":\"WebPage\",\"name\":\"제목\",\"isPartOf\":{{\"@id\":\"#missing\"}}}}]}}</script></main></body></html>",
        filler
    );
    assert!(verify_html_page("dangling.html", &dangling).is_err());

    for bad_word in [
        "위반이다",
        "불법이다",
        "적법하다",
        "위법이다",
        "자주 나온다",
    ] {
        let mut bad_files = BTreeMap::new();
        bad_files.insert("bad.txt".to_string(), format!("이 조례는 {bad_word}."));
        assert!(
            verify_generated_files(&bad_files).is_err(),
            "hygiene failed to catch {bad_word}"
        );
    }

    let mut bad_path = BTreeMap::new();
    bad_path.insert(
        "leak.txt".to_string(),
        concat!("C", ":\\Users\\alice\\secret").to_string(),
    );
    assert!(verify_generated_files(&bad_path).is_err());
}

#[test]
fn bound_op_formatting_and_pm50_exact_interval() {
    let pm = BoundOp::Pm {
        base: Rational::new(1, 1).unwrap(),
        delta: Rational::new(50, 100).unwrap(),
    };
    assert!(pm.contains(Rational::new(50, 100).unwrap()));
    assert!(pm.contains(Rational::new(150, 100).unwrap()));
    assert!(!pm.contains(Rational::new(49, 100).unwrap()));
    assert!(!pm.contains(Rational::new(151, 100).unwrap()));
    assert!(pm.label("ratio").contains("[50%, 150%]"));

    let fine = BoundOp::Le {
        hi: Rational::new(2_000_000, 1).unwrap(),
    };
    assert_eq!(fine.label("won"), "[0, 200만원]");
    assert!(fine.contains(Rational::new(2_000_000, 1).unwrap()));
    assert!(!fine.contains(Rational::new(2_000_001, 1).unwrap()));
}

#[test]
fn prop_ids_boundary_and_calendar_oracle() {
    let mut rng = XorShift64(0x517E_2026_0001);
    for _ in 0..300 {
        let kind = match rng.range(0, 4) {
            0 => "act",
            1 => "decree",
            2 => "rule",
            _ => "ordin",
        };
        let year = rng.range(1990, 2035);
        let month = rng.range(1, 15);
        let day = rng.range(1, 33);
        let ef = format!("{year:04}{month:02}{day:02}");
        let leap =
            (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
        let max_d = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if leap {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        };
        let date_ok = (1..=12).contains(&month) && day >= 1 && day <= max_d;

        let art = rng.range(1, 200);
        let sub = rng.range(0, 5);
        let (candidate, oracle_ok) = if kind == "ordin" {
            let lg_num = if rng.range(0, 10) == 0 {
                0
            } else {
                rng.range(3000000, 6999999)
            };
            let oid = rng.range(1000000, 2999999);
            let id = format!("KR:ordin:{lg_num:07}:{oid}:{ef}#{art}-{sub}");
            (id, date_ok && lg_num != 0)
        } else {
            let law_id = rng.range(1, 999999);
            let id = format!("KR:{kind}:{law_id:06}:{ef}#{art}-{sub}");
            (id, date_ok)
        };
        assert_eq!(
            is_valid_node_id(&candidate),
            oracle_ok,
            "mismatch for {candidate}"
        );
    }

    assert!(!is_valid_node_id("KR:ordin:0000000:2145180:20260227#1-0"));
    assert!(!is_valid_node_id("KR:act:001814:20260230#1-0"));
}

#[test]
fn prop_rational_bound_contains_oracle() {
    let mut rng = XorShift64(0x517E_2026_0002);
    for _ in 0..400 {
        let den = rng.range(1, 1000) as i64;
        let v_num = rng.range(0, 2000) as i64;
        let val = Rational::new(v_num, den).unwrap();

        match rng.range(0, 3) {
            0 => {
                let hi_n = rng.range(1, 1500) as i64;
                let hi_d = rng.range(1, 1000) as i64;
                let op = BoundOp::Le {
                    hi: Rational::new(hi_n, hi_d).unwrap(),
                };
                let oracle = (v_num as i128) * (hi_d as i128) <= (hi_n as i128) * (den as i128);
                assert_eq!(op.contains(val), oracle);
            }
            1 => {
                let a = rng.range(1, 500) as i64;
                let b = a + rng.range(0, 500) as i64;
                let op = BoundOp::Between {
                    lo: Rational::new(a, 100).unwrap(),
                    hi: Rational::new(b, 100).unwrap(),
                };
                let lhs = (v_num as i128) * 100;
                let oracle =
                    lhs >= (a as i128) * (den as i128) && lhs <= (b as i128) * (den as i128);
                assert_eq!(op.contains(val), oracle);
            }
            _ => {
                let base_n = rng.range(1, 500) as i64;
                let base_d = rng.range(1, 500) as i64;
                let delta_n = rng.range(1, 90) as i64;
                let op = BoundOp::Pm {
                    base: Rational::new(base_n, base_d).unwrap(),
                    delta: Rational::new(delta_n, 100).unwrap(),
                };
                let lo_n = (base_n as i128) * (100 - delta_n as i128);
                let hi_n = (base_n as i128) * (100 + delta_n as i128);
                let b_den = (base_d as i128) * 100;
                let oracle = (v_num as i128) * b_den >= lo_n * (den as i128)
                    && (v_num as i128) * b_den <= hi_n * (den as i128);
                assert_eq!(op.contains(val), oracle);
            }
        }
    }

    let exact_edge = BoundOp::Le {
        hi: Rational::new(50, 100).unwrap(),
    };
    assert!(exact_edge.contains(Rational::new(1, 2).unwrap()));
    assert!(!exact_edge.contains(Rational::new(51, 100).unwrap()));
    assert!(Rational::new(1, 0).is_err());
}

#[test]
fn prop_json_roundtrip_and_html_escape_oracle() {
    let mut rng = XorShift64(0x517E_2026_0003);
    let alphabet = [
        "가", "나", "법", "조", "<", ">", "&", "\"", "'", "\\", "\n", "\t", "123", "KR:act", "😀",
    ];
    for _ in 0..250 {
        let len = rng.range(1, 25) as usize;
        let mut s = String::new();
        for _ in 0..len {
            let idx = rng.range(0, alphabet.len() as u64) as usize;
            s.push_str(alphabet[idx]);
        }
        let mut obj = BTreeMap::new();
        obj.insert("text".to_string(), Json::Str(s.clone()));
        let encoded = Json::Obj(obj).to_compact_string();
        assert!(!encoded.contains("</script>"));
        let decoded = json::parse(&encoded).expect("valid roundtrip JSON");
        assert_eq!(decoded.get_str("text"), Some(s.as_str()));

        let esc = escape_html(&s);
        assert!(!esc.contains('<'));
        assert!(!esc.contains('>'));
    }

    let xss = "<script>alert(\"x\")</script>";
    let escaped = escape_html(xss);
    assert!(!escaped.contains("<script>"));
    assert!(escaped.contains("&lt;script&gt;"));
}

#[test]
fn prop_csv_quoted_roundtrip_oracle() {
    let mut rng = XorShift64(0x517E_2026_0004);
    let toks = ["a", "가나다", ",", "\"", " ", "100"];
    for _ in 0..200 {
        let cols = rng.range(2, 6) as usize;
        let mut expected = Vec::with_capacity(cols);
        let mut line = String::new();
        for c in 0..cols {
            let parts = rng.range(0, 6) as usize;
            let mut val = String::new();
            for _ in 0..parts {
                val.push_str(toks[rng.range(0, toks.len() as u64) as usize]);
            }
            if c > 0 {
                line.push(',');
            }
            if val.contains(',') || val.contains('"') {
                line.push('"');
                line.push_str(&val.replace('"', "\"\""));
                line.push('"');
            } else {
                line.push_str(&val);
            }
            expected.push(val);
        }
        let parsed = parse_csv(&line).expect("parse generated CSV");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0], expected);
    }
}

#[test]
fn end_to_end_fixture_double_gen_determinism_and_osh_hwp_autodiscovery() {
    let repo = temp_test_dir("mini_repo");
    fs::create_dir_all(repo.join("spec")).unwrap();
    fs::create_dir_all(repo.join("domains/housing")).unwrap();
    fs::create_dir_all(repo.join("domains/osh")).unwrap();
    fs::create_dir_all(repo.join("results/local")).unwrap();
    fs::create_dir_all(repo.join("results/housing")).unwrap();
    fs::create_dir_all(repo.join("results/osh")).unwrap();
    fs::create_dir_all(repo.join("results/hwp")).unwrap();
    fs::create_dir_all(repo.join("lean/osh/Osh")).unwrap();

    fs::write(
        repo.join("lean/lean-toolchain"),
        "leanprover/lean4:v4.35.0\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/lg_codes.csv"),
        "lg_code,level,full_name,name,parent_code,parent_name,status,source_file\n\
6110000,광역,서울특별시,본청,6110000,서울특별시,현행,a.xml\n\
3040000,기초,서울특별시 광진구,광진구,6110000,서울특별시,현행,a.xml\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/chains.csv"),
        "chain_id,domain,law_name,law_id,ef_yd,law_kind,article,upper_article_id,upper_node_id,node_note,wording,class,range_op,range_lo,range_hi,range_unit,range_text,local_kind,linked_count,linked_lg_estimate,source_path,source_sha256\n\
001814_9_2,housing,주차장법,001814,20260828,act,제9조(노상주차장의 주차요금),KR:act:001814:20260828#9,KR:act:001814:20260828#9-3,,4배 이내의 금액에 해당하는 가산금,numeric_range,le,,4,ratio,4배 이내,ordinance,151,151,a.json,aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
    )
    .unwrap();

    fs::write(
        repo.join("domains/housing/bundle.json"),
        r#"{"schema":"law-atlas-pro.bundle.v1","domain":"housing","laws":[{"node_id":"KR:act:001814:20260828","law_name":"주차장법","kind":"법률","law_id":"001814","ef_yd":"20260828","articles_live":30,"byeolpyo_live":1}]}"#,
    )
    .unwrap();
    fs::write(
        repo.join("domains/housing/study.json"),
        r#"{"schema":"law-atlas-pro.study.v1","domain":"housing","exams":[{"exam":"공인중개사 자격시험","subject":"부동산공법","issuer":"공고 제2026-117호","source":{"url":"https://www.law.go.kr/LSW/lsInfoP.do?lsId=001814","file":"notice_housing.html","sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},"scope_items":[{"label":"부동산공법","limitation":"한정 있음: 부동산 중개에 관련되는 규정","laws":[{"law_name":"주차장법","node_ids":["KR:act:001814:20260828"]}],"quote":"부동산 중개에 관련되는 규정"}]}],"concepts":[],"edges":[]}"#,
    )
    .unwrap();

    fs::write(
        repo.join("domains/osh/bundle.json"),
        r#"{"schema":"law-atlas-pro.bundle.v1","domain":"osh","laws":[{"node_id":"KR:act:001766:20260701","law_name":"산업안전보건법","kind":"법률","law_id":"001766","ef_yd":"20260701","articles_live":175,"byeolpyo_live":0}]}"#,
    )
    .unwrap();
    fs::write(
        repo.join("domains/osh/study.json"),
        r#"{"schema":"law-atlas-pro.study.v1","domain":"osh","exams":[{"exam":"산업안전기사 필기","subject":"산업안전관리론","issuer":"한국산업인력공단","source":{"url":"https://www.q-net.or.kr/cst006.do","file":"notice_osh.html","sha256":"cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"},"scope_items":[{"label":"산업안전보건법","limitation":null,"laws":[{"law_name":"산업안전보건법","node_ids":["KR:act:001766:20260701"]}],"quote":"산업안전보건법"}]}],"concepts":[{"id":"osh_mgr","label":"안전보건관리책임자 개념 요약","anchors":["KR:act:001766:20260701#15-1"]}],"edges":[]}"#,
    )
    .unwrap();

    fs::write(
        repo.join("results/local/candidates_verified.jsonl"),
        "{\"from_node_id\":\"KR:ordin:3040000:2145180:20260227#15-3\",\"ordin_title\":\"광진구 주차장 조례\",\"lg_name\":\"서울특별시 광진구\",\"ordin_ef_yd\":\"20260227\",\"resolve_reason\":\"missing_target\",\"target_label\":\"제9조\",\"kernel_verified\":false,\"human_verified\":false,\"evidence\":[{\"role\":\"ordinance\",\"quote\":\"가산금 4배\",\"sha256\":\"6666666666666666666666666666666666666666666666666666666666666666\",\"file\":\"ordin.xml\"}]}\n",
    )
    .unwrap();
    fs::write(
        repo.join("results/local/l5_bounds.jsonl"),
        "{\"chain_id\":\"001814_9_2\",\"hi_den\":1,\"hi_num\":4,\"key\":\"art9\",\"op\":\"le\",\"quote\":\"주차요금의 4배 이내\",\"quote_sha256\":\"1111111111111111111111111111111111111111111111111111111111111111\",\"source_sha256\":\"2222222222222222222222222222222222222222222222222222222222222222\",\"unit\":\"ratio\",\"upper_node_id\":\"KR:act:001814:20260828#9-3\"}\n",
    )
    .unwrap();
    fs::write(
        repo.join("results/local/l5_values.jsonl"),
        "{\"chain_id\":\"001814_9_2\",\"den\":1,\"key\":\"art9\",\"lg_code\":\"3040000\",\"num\":4,\"ordin_doc_id\":\"KR:ordin:3040000:2145180:20260227\",\"ordin_seq\":\"2112919\",\"quote\":\"가산금은 4배로 한다.\",\"quote_sha256\":\"3333333333333333333333333333333333333333333333333333333333333333\",\"read_by\":\"machine\",\"site\":\"KR:ordin:3040000:2145180:20260227#15-3\",\"unit\":\"ratio\",\"upper_node_id\":\"KR:act:001814:20260828#9-3\"}\n",
    )
    .unwrap();
    fs::write(
        repo.join("results/housing/candidates.jsonl"),
        "{\"id\":\"HS-H2-01\",\"stage\":\"H2\",\"kind\":\"missing_target\",\"family\":\"주차장법\",\"node_id\":\"KR:act:001814:20260828#9-3\",\"file\":\"a.md\",\"source_sha256\":\"4444444444444444444444444444444444444444444444444444444444444444\",\"evidence\":\"법 제9조 인용\",\"target\":\"제99조\",\"method\":\"기계 검사\",\"human_checked\":false,\"sample30_checked\":true,\"sample30_verdict\":\"TP\"}\n",
    )
    .unwrap();
    fs::write(
        repo.join("results/hwp/summary.json"),
        r#"{"files_total":1,"cells_total":2,"parsed_count":2,"merged_header_count":0,"review_count":0,"unparsed_count":0,"numeric_values_count":1,"human_checked":false,"model_reviewed":false,"tables_jsonl_sha256":"5555555555555555555555555555555555555555555555555555555555555555","files":[{"title":"서울특별시 주택 중개보수 조례 별표 1","node_id":"KR:ordin:6110000:2000188:20221230#byeolpyo-1","format":"hwp5","cells_total":2,"parsed_count":2,"review_count":0,"unparsed_count":0,"numeric_values_count":1,"source_sha256":"5555555555555555555555555555555555555555555555555555555555555555"}]}"#,
    )
    .unwrap();
    fs::write(
        repo.join("results/hwp/tables.jsonl"),
        "{\"doc_id\":\"KR:ordin:6110000:2000188:20221230\",\"node_id\":\"KR:ordin:6110000:2000188:20221230#byeolpyo-1\",\"title\":\"서울특별시 주택 중개보수 조례 별표 1\",\"table_idx\":0,\"row\":3,\"col\":2,\"header_row\":\"매매\",\"header_col\":\"상한요율\",\"raw_text\":\"1천분의 6\",\"parsed_value\":{\"num\":6,\"den\":1000,\"unit\":\"ratio\"},\"status\":\"parsed\",\"source_sha256\":\"5555555555555555555555555555555555555555555555555555555555555555\",\"human_checked\":false,\"model_reviewed\":false}\n",
    )
    .unwrap();
    fs::write(
        repo.join("lean/osh/Osh/Table.lean"),
        "/- @source id=KR:act:001766:20260701#1 -/\nnamespace Osh.Table\ntheorem ok_rule : True := trivial\nend Osh.Table\n",
    )
    .unwrap();

    let out1 = temp_test_dir("out1");
    let out2 = temp_test_dir("out2");

    let r1 = build_site(&repo, &out1).expect("build 1");
    let r2 = build_site(&repo, &out2).expect("build 2");
    assert_eq!(r1.tree_sha256, r2.tree_sha256);
    assert_eq!(r1.files_written, r2.files_written);

    let (_, disk_sha1) = manifest_dir(&out1).expect("manifest 1");
    let (_, disk_sha2) = manifest_dir(&out2).expect("manifest 2");
    assert_eq!(disk_sha1, disk_sha2);

    check_site(&repo, &out1).expect("check_site passes on clean output");

    let osh_page = fs::read_to_string(out1.join("domains/osh/index.html")).expect("osh page");
    assert!(osh_page.contains("산업안전기사"));
    assert!(osh_page.contains("산업안전보건법"));
    assert!(osh_page.contains("학습 개념 요약 · 원문 아님"));

    let map_json = json::parse(&fs::read_to_string(out1.join("data/map.json")).expect("map.json"))
        .expect("parse map.json");
    let arts = map_json
        .get("articles")
        .and_then(|v| match v {
            Json::Obj(m) => Some(m),
            _ => None,
        })
        .expect("articles obj");
    for (nid, art) in arts {
        let sha = art.get_str("source_sha256").unwrap_or("");
        let quote = art.get_str("quote").unwrap_or("");
        if sha.is_empty() {
            assert!(
                quote.is_empty(),
                "article {nid} has non-empty quote without source_sha256"
            );
        }
    }
    let osh_art = arts
        .get("KR:act:001766:20260701#15-1")
        .expect("osh concept article");
    assert_eq!(osh_art.get_str("quote"), Some(""));
    assert_eq!(osh_art.get_str("source_sha256"), Some(""));
    assert_eq!(
        osh_art.get_str("study_summary"),
        Some("안전보건관리책임자 개념 요약")
    );

    let build_json =
        json::parse(&fs::read_to_string(out1.join("data/build.json")).expect("build.json"))
            .expect("parse build.json");
    assert_eq!(
        build_json
            .get("counts")
            .and_then(|c| c.get_u64("candidates_model_reviewed")),
        Some(1),
        "local candidate without model_reviewed must default to false"
    );
    let inputs = build_json
        .get("inputs")
        .and_then(Json::as_arr)
        .expect("inputs arr");
    let mut seen_inputs = std::collections::BTreeSet::new();
    for inp in inputs {
        let p = inp.get_str("path").unwrap_or("");
        assert!(seen_inputs.insert(p.to_string()), "duplicate input: {p}");
    }

    let index_html = fs::read_to_string(out1.join("index.html")).expect("index.html");
    assert!(index_html.contains("부동산 중개에 관련되는 규정"));
    assert!(!index_html.contains("한정 있음: 한정 있음:"));
    assert!(index_html.contains("사람 미확인"));
    assert!(index_html.contains("model_reviewed: true"));
    assert!(index_html.contains("data-ordin-regions=\"6110000\""));

    let housing_page =
        fs::read_to_string(out1.join("domains/housing/index.html")).expect("housing page");
    assert!(housing_page.contains("한정 있음: 부동산 중개에 관련되는 규정"));
    assert!(!housing_page.contains("한정 있음: 한정 있음:"));

    let llms_txt = fs::read_to_string(out1.join("llms.txt")).expect("llms.txt");
    assert!(llms_txt.contains("한정 있음: 부동산 중개에 관련되는 규정"));
    assert!(!llms_txt.contains("한정 있음: 한정 있음:"));

    let lean_html = fs::read_to_string(out1.join("lean.html")).expect("lean.html");
    assert!(lean_html.contains("Osh.Table.ok_rule"));
    assert!(lean_html.contains("HWP5/HWPX 별표 원문 파일 추출 현황"));
    assert!(lean_html.contains("HWP5/HWPX 별표 수치·검토 셀 표본"));
    assert!(lean_html.contains("표0 R3C2 (매매 / 상한요율)"));

    fs::write(out1.join("robots.txt"), "tampered").unwrap();
    assert!(check_site(&repo, &out1).is_err());

    let _ = fs::remove_dir_all(&repo);
    let _ = fs::remove_dir_all(&out1);
    let _ = fs::remove_dir_all(&out2);
}

#[test]
fn eight_domain_envfood_autodiscovery_and_dual_license_grounding() {
    let repo = temp_test_dir("repo8");
    for slug in [
        "tax", "customs", "building", "fire", "housing", "osh", "envfood",
    ] {
        fs::create_dir_all(repo.join(format!("domains/{slug}"))).unwrap();
    }
    fs::create_dir_all(repo.join("spec")).unwrap();
    fs::create_dir_all(repo.join("results/envfood")).unwrap();
    fs::create_dir_all(repo.join("lean/envfood/EnvFood")).unwrap();

    fs::write(
        repo.join("lean/lean-toolchain"),
        "leanprover/lean4:v4.35.0\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/lg_codes.csv"),
        "lg_code,level,full_name,name,parent_code,parent_name,status,source_file\n\
6110000,광역,서울특별시,본청,6110000,서울특별시,현행,a.xml\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/chains.csv"),
        "chain_id,domain,law_name,law_id,ef_yd,law_kind,article,upper_article_id,upper_node_id,node_note,wording,class,range_op,range_lo,range_hi,range_unit,range_text,local_kind,linked_count,linked_lg_estimate,source_path,source_sha256\n",
    )
    .unwrap();

    let stub_domains = [
        ("tax", "KR:act:001649:20260701", "지방세법", "001649"),
        ("customs", "KR:act:001616:20260701", "관세법", "001616"),
        ("building", "KR:act:001823:20260701", "건축법", "001823"),
        (
            "fire",
            "KR:act:009503:20260701",
            "소방시설 설치 및 관리에 관한 법률",
            "009503",
        ),
        ("housing", "KR:act:001809:20260701", "주택법", "001809"),
        ("osh", "KR:act:001766:20260701", "산업안전보건법", "001766"),
    ];
    for (slug, nid, name, lid) in stub_domains {
        fs::write(
            repo.join(format!("domains/{slug}/bundle.json")),
            format!(
                "{{\"schema\":\"law-atlas-pro.bundle.v1\",\"domain\":\"{slug}\",\"laws\":[{{\"node_id\":\"{nid}\",\"law_name\":\"{name}\",\"kind\":\"법률\",\"law_id\":\"{lid}\",\"ef_yd\":\"20260701\",\"articles_live\":10,\"byeolpyo_live\":1}}]}}"
            ),
        )
        .unwrap();
    }

    fs::write(
        repo.join("domains/envfood/bundle.json"),
        r#"{"schema":"law-atlas-pro.envfood.bundle.v1","domain":"envfood","statutes":[{"doc_id":"KR:act:001773:20260701","title":"대기환경보전법","kind":"act","law_id":"001773","ef_yd":"20260701","articles_live":95,"byeolpyo_count":0},{"doc_id":"KR:act:001805:20260701","title":"식품위생법","kind":"act","law_id":"001805","ef_yd":"20260701","articles_live":102,"byeolpyo_count":0},{"doc_id":"KR:act:001771:20260701","title":"폐기물관리법","kind":"act","law_id":"001771","ef_yd":"20260701","articles_live":68,"byeolpyo_count":0},{"doc_id":"KR:act:013993:20260701","title":"중대재해 처벌 등에 관한 법률","kind":"act","law_id":"013993","ef_yd":"20260701","articles_live":16,"byeolpyo_count":0}]}"#,
    )
    .unwrap();
    fs::write(
        repo.join("domains/envfood/study.json"),
        r#"{"schema":"law-atlas-pro.study.v1","domain":"envfood","exams":[{"exam":"대기환경기사 필기","subject":"대기환경관계법규","issuer":"한국산업인력공단","source":{"url":"https://www.q-net.or.kr/cst006.do","file":"notice_air.html","sha256":"dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"},"scope_items":[{"label":"대기환경보전법","limitation":null,"laws":[{"law_name":"대기환경보전법","node_ids":["KR:act:001773:20260701"]}],"quote":"대기환경보전법"}]},{"exam":"식품기사 필기","subject":"식품위생관계법규","issuer":"한국산업인력공단","source":{"url":"https://www.q-net.or.kr/cst006.do","file":"notice_food.html","sha256":"eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"},"scope_items":[{"label":"식품위생법","limitation":null,"laws":[{"law_name":"식품위생법","node_ids":["KR:act:001805:20260701"]}],"quote":"식품위생법"}]},{"exam":"폐기물처리기사 필기","subject":"폐기물처리관계법규","issuer":"한국산업인력공단","source":{"url":"https://www.q-net.or.kr/cst006.do","file":"notice_waste.html","sha256":"ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"},"scope_items":[{"label":"폐기물관리법","limitation":null,"laws":[{"law_name":"폐기물관리법","node_ids":["KR:act:001771:20260701"]}],"quote":"폐기물관리법"}]}],"concepts":[{"id":"ef_sapa","label":"중대재해처벌법 상시근로자 5명 적용 문턱","anchors":["KR:act:013993:20260701#3"]}],"edges":[]}"#,
    )
    .unwrap();
    fs::write(
        repo.join("results/envfood/candidates.jsonl"),
        "{\"id\":\"EF-E2-001\",\"stage\":\"E2\",\"kind\":\"missing_target\",\"family\":\"대기환경보전법\",\"node_id\":\"KR:act:001773:20260701#16-1\",\"file\":\"air.html\",\"source_sha256\":\"7777777777777777777777777777777777777777777777777777777777777777\",\"evidence\":\"제16조 인용\",\"target\":\"제99조\",\"method\":\"기계 검사\",\"human_checked\":false,\"model_reviewed\":true}\n",
    )
    .unwrap();
    fs::write(
        repo.join("results/envfood/upper_numbers.jsonl"),
        "{\"node\":\"KR:act:013993:20260701#3\",\"law\":\"중대재해 처벌 등에 관한 법률\",\"what\":\"적용 범위 상시근로자 수\",\"cmp\":\"ge\",\"value\":5,\"unit\":\"명\",\"quote\":\"상시 근로자가 5명 미만인 사업 또는 사업장의 사업주\",\"source\":\"sapa.html\",\"source_sha256\":\"8888888888888888888888888888888888888888888888888888888888888888\",\"quote_sha256\":\"9999999999999999999999999999999999999999999999999999999999999999\",\"note\":\"EnvFood.Sapa.minWorkers\"}\n",
    )
    .unwrap();
    fs::write(
        repo.join("results/envfood/summary.json"),
        r#"{"schema":"law-atlas-pro.envfood.summary.v1","domain":"envfood","lean":{"double_build_match":true,"axioms_standard_only":true,"olean_bundle_sha256":"abababababababababababababababababababababababababababababababab"}}"#,
    )
    .unwrap();
    fs::write(
        repo.join("results/envfood/poteto_controls.json"),
        r#"{"lean_anti_vacuous_controls":{"negative_controls":[{"id":"nc01_ef","module":"EnvFood.Sapa","mutation":"4 workers","decide_proved_false":true,"error":"false"}]}}"#,
    )
    .unwrap();
    fs::write(
        repo.join("lean/envfood/EnvFood/Sapa.lean"),
        "/- @source id=KR:act:013993:20260701#3 -/\nnamespace EnvFood.Sapa\ntheorem min_workers_5 : True := trivial\nend EnvFood.Sapa\n",
    )
    .unwrap();

    let out = temp_test_dir("out8");
    let r = build_site(&repo, &out).expect("build 8-domain site");
    assert_eq!(r.warnings.len(), 0);
    check_site(&repo, &out).expect("check_site 8-domain PASS");

    let build_json =
        json::parse(&fs::read_to_string(out.join("data/build.json")).unwrap()).unwrap();
    assert_eq!(
        build_json.get("counts").and_then(|c| c.get_u64("domains")),
        Some(8)
    );
    assert_eq!(
        build_json
            .get("counts")
            .and_then(|c| c.get_u64("candidates_model_reviewed")),
        Some(1)
    );
    let inp_arr = build_json
        .get("inputs")
        .and_then(Json::as_arr)
        .expect("inputs");
    let mut seen = std::collections::BTreeSet::new();
    for inp in inp_arr {
        let p = inp.get_str("path").unwrap_or("");
        assert!(seen.insert(p.to_string()), "duplicate input: {p}");
    }

    let ef_page = fs::read_to_string(out.join("domains/envfood/index.html")).expect("envfood page");
    assert!(ef_page.contains("대기환경기사"));
    assert!(ef_page.contains("식품기사"));
    assert!(ef_page.contains("폐기물처리기사"));
    assert!(ef_page.contains("중대재해 처벌 등에 관한 법률"));
    assert!(ef_page.contains("학습 개념 요약 · 원문 아님"));
    assert!(ef_page.contains("https://opensource.org/license/mit"));
    assert!(ef_page.contains("https://creativecommons.org/publicdomain/zero/1.0/"));

    let llms = fs::read_to_string(out.join("llms.txt")).unwrap();
    assert!(llms.contains("분야 수: 8"));
    assert!(llms.contains("수록 중앙 법령 수:"));
    assert!(llms.contains("지자체 추출 수치:"));
    assert!(llms.contains("연결 시험·학습 범위 수: 3"));
    assert!(llms.contains("위임 사슬 0건 (전체 통합)"));
    assert!(!llms.contains("docs/03_분야확장.md"));
    assert!(!llms.contains("산업안전보건법 N2"));
    assert!(llms.contains("MIT (`LICENSE-MIT`"));
    assert!(llms.contains("CC0 1.0 Universal (`LICENSE-CC0-1.0`"));

    let lean_html = fs::read_to_string(out.join("lean.html")).unwrap();
    assert!(lean_html.contains("EnvFood.Sapa.min_workers_5"));
    assert!(lean_html.contains("abababababababababababababababababababababababababababababababab"));
    assert!(lean_html.contains("환경·식품·중대재해 법령 기준·벌칙·과태료 수치 경계"));

    let map_json = json::parse(&fs::read_to_string(out.join("data/map.json")).unwrap()).unwrap();
    if let Some(Json::Obj(arts)) = map_json.get("articles") {
        for (nid, art) in arts {
            if art.get_str("source_sha256").unwrap_or("").is_empty() {
                assert_eq!(
                    art.get_str("quote"),
                    Some(""),
                    "unbacked quote in 8-domain map for {nid}"
                );
            }
        }
    }

    let _ = fs::remove_dir_all(&repo);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn w3_ad05_strict_sha256_hex_and_utf8_prefix_safety() {
    assert!(!is_valid_sha256_hex(&"g".repeat(64)));
    assert!(!is_valid_sha256_hex(&"A".repeat(64)));
    assert!(!is_valid_sha256_hex(&format!("{}한", "0".repeat(15))));
    assert!(is_valid_sha256_hex(&"0123456789abcdef".repeat(4)));

    let tricky_16 = format!("{}한", "0".repeat(15));
    assert_eq!(take_char_prefix(&tricky_16, 16), tricky_16);
    assert_eq!(take_char_prefix(&tricky_16, 12), "0".repeat(12));
    let tricky_12 = format!("{}한가", "0".repeat(11));
    assert_eq!(
        take_char_prefix(&tricky_12, 12),
        format!("{}한", "0".repeat(11))
    );

    let dt = DecisionTable {
        id: "utf8_sha_test".to_string(),
        domain: "envfood".to_string(),
        title: "UTF-8 SHA 안전성 검사".to_string(),
        source_label: "unit".to_string(),
        headers: vec!["항목".to_string()],
        rows: vec![
            DecisionTableRow {
                cells: vec!["행1".to_string()],
                status: "범위 안".to_string(),
                method: Method::Machine,
                human_checked: false,
                model_reviewed: false,
                lean_ref: Some("EnvFood.Test".to_string()),
                source_sha256: tricky_12.clone(),
            },
            DecisionTableRow {
                cells: vec!["행2".to_string()],
                status: "범위 안".to_string(),
                method: Method::Machine,
                human_checked: false,
                model_reviewed: false,
                lean_ref: None,
                source_sha256: tricky_16.clone(),
            },
        ],
    };
    let html = render_decision_table(&dt);
    assert!(html.contains(&format!("EnvFood.Test · {}한…", "0".repeat(11))));
    assert!(html.contains(&tricky_16));

    let repo = temp_test_dir("w3_ad05_repo");
    fs::create_dir_all(repo.join("spec")).unwrap();
    fs::create_dir_all(repo.join("domains/envfood")).unwrap();
    fs::create_dir_all(repo.join("results/local")).unwrap();
    fs::create_dir_all(repo.join("results/envfood")).unwrap();
    fs::create_dir_all(repo.join("lean")).unwrap();
    fs::write(
        repo.join("lean/lean-toolchain"),
        "leanprover/lean4:v4.35.0\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/lg_codes.csv"),
        "lg_code,level,full_name,name,parent_code,parent_name,status,source_file\n\
6110000,광역,서울특별시,본청,6110000,서울특별시,현행,a.xml\n",
    )
    .unwrap();
    let bad_hex = "g".repeat(64);
    fs::write(
        repo.join("spec/chains.csv"),
        format!(
            "chain_id,domain,law_name,law_id,ef_yd,law_kind,article,upper_article_id,upper_node_id,node_note,wording,class,range_op,range_lo,range_hi,range_unit,range_text,local_kind,linked_count,linked_lg_estimate,source_path,source_sha256\n\
001814_badhex,housing,주차장법,001814,20260828,act,제9조,KR:act:001814:20260828#9,KR:act:001814:20260828#9-3,,비검증 해시 문구,numeric_range,le,,4,ratio,4배 이내,ordinance,1,1,a.json,{bad_hex}\n"
        ),
    )
    .unwrap();
    fs::write(
        repo.join("results/local/l5_bounds.jsonl"),
        format!(
            "{{\"chain_id\":\"001814_badhex\",\"hi_den\":1,\"hi_num\":4,\"key\":\"art9\",\"op\":\"le\",\"quote\":\"비검증 해시 문구\",\"quote_sha256\":\"{bad_hex}\",\"source_sha256\":\"{bad_hex}\",\"unit\":\"ratio\",\"upper_node_id\":\"KR:act:001814:20260828#9-3\"}}\n"
        ),
    )
    .unwrap();
    fs::write(
        repo.join("domains/envfood/bundle.json"),
        r#"{"schema":"law-atlas-pro.envfood.bundle.v1","domain":"envfood","statutes":[{"doc_id":"KR:act:013993:20260701","title":"중대재해 처벌 등에 관한 법률","kind":"act","law_id":"013993","ef_yd":"20260701","articles_live":16,"byeolpyo_count":0}]}"#,
    )
    .unwrap();
    fs::write(
        repo.join("results/envfood/upper_numbers.jsonl"),
        format!(
            "{{\"node\":\"KR:act:013993:20260701#3\",\"law\":\"중대재해 처벌 등에 관한 법률\",\"what\":\"상시근로자\",\"cmp\":\"ge\",\"value\":5,\"unit\":\"명\",\"quote\":\"상시 근로자 5명\",\"source\":\"sapa.html\",\"source_sha256\":\"{tricky_16}\",\"note\":\"\"}}\n"
        ),
    )
    .unwrap();

    let out = temp_test_dir("w3_ad05_out");
    assert!(
        build_site(&repo, &out).is_err(),
        "W4-F04: non-hex UTF-8 source_sha256 on untracked upper_numbers must be rejected at N7 gate"
    );
    fs::write(
        repo.join("results/envfood/upper_numbers.jsonl"),
        format!(
            "{{\"node\":\"KR:act:013993:20260701#3\",\"law\":\"중대재해 처벌 등에 관한 법률\",\"what\":\"상시근로자\",\"cmp\":\"ge\",\"value\":5,\"unit\":\"명\",\"quote\":\"상시 근로자 5명\",\"source\":\"sapa.html\",\"source_sha256\":\"{}\",\"note\":\"\"}}\n",
            "8".repeat(64)
        ),
    )
    .unwrap();
    build_site(&repo, &out).expect("build_site handles bad hex on article quotes safely");
    let map_json = json::parse(&fs::read_to_string(out.join("data/map.json")).unwrap()).unwrap();
    let art = map_json
        .get("articles")
        .and_then(|a| a.get("KR:act:001814:20260828#9-3"))
        .expect("article exists");
    assert_eq!(art.get_str("source_sha256"), Some(""));
    assert_eq!(art.get_str("quote"), Some(""));
    assert_eq!(art.get_str("study_summary"), Some("비검증 해시 문구"));

    let mut bad_map_files = BTreeMap::new();
    bad_map_files.insert(
        "data/map.json".to_string(),
        format!(
            "{{\"articles\":{{\"KR:act:001814:20260828#9-3\":{{\"quote\":\"x\",\"source_sha256\":\"{bad_hex}\"}}}},\"chains\":{{}}}}"
        ),
    );
    assert!(
        verify_generated_files(&bad_map_files).is_err(),
        "verify_generated_files must reject non-hex 64-char source_sha256"
    );

    let _ = fs::remove_dir_all(&repo);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn w3_ad04_all_chains_in_selector_and_out_of_range_dots_prioritized() {
    let make_dot = |idx: usize, in_range: bool| MunicipalDot {
        lg_code: format!("{:07}", 3000000 + idx),
        lg_name: format!("시군구{idx}"),
        parent_code: "6110000".to_string(),
        parent_name: "서울특별시".to_string(),
        ordin_doc_id: format!("KR:ordin:{:07}:{}:20260101", 3000000 + idx, 1000000 + idx),
        ordin_seq: format!("{}", 1000000 + idx),
        site: format!(
            "KR:ordin:{:07}:{}:20260101#1-0",
            3000000 + idx,
            1000000 + idx
        ),
        value: Rational::new(if in_range { 2 } else { 9 }, 1).unwrap(),
        unit: "ratio".to_string(),
        in_range,
        quote: "조례 문구".to_string(),
        quote_sha256: "3".repeat(64),
        read_by: "machine".to_string(),
        law_url: None,
    };

    let mut mixed = Vec::new();
    for i in 0..100 {
        mixed.push(make_dot(i, true));
    }
    for i in 100..105 {
        mixed.push(make_dot(i, false));
    }
    let picked = select_strip_dots(&mixed, 48);
    assert_eq!(picked.len(), 48);
    assert!(picked[..5].iter().all(|d| !d.in_range));
    assert!(picked[5..].iter().all(|d| d.in_range));

    let mut many_out = Vec::new();
    for i in 0..10 {
        many_out.push(make_dot(i, true));
    }
    for i in 10..62 {
        many_out.push(make_dot(i, false));
    }
    let picked_out = select_strip_dots(&many_out, 48);
    assert_eq!(picked_out.len(), 52);
    assert!(picked_out.iter().all(|d| !d.in_range));

    let repo = temp_test_dir("w3_ad04_repo");
    fs::create_dir_all(repo.join("spec")).unwrap();
    fs::create_dir_all(repo.join("domains/housing")).unwrap();
    fs::create_dir_all(repo.join("results/local")).unwrap();
    fs::create_dir_all(repo.join("lean")).unwrap();
    fs::write(
        repo.join("lean/lean-toolchain"),
        "leanprover/lean4:v4.35.0\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/lg_codes.csv"),
        "lg_code,level,full_name,name,parent_code,parent_name,status,source_file\n\
6110000,광역,서울특별시,본청,6110000,서울특별시,현행,a.xml\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/chains.csv"),
        "chain_id,domain,law_name,law_id,ef_yd,law_kind,article,upper_article_id,upper_node_id,node_note,wording,class,range_op,range_lo,range_hi,range_unit,range_text,local_kind,linked_count,linked_lg_estimate,source_path,source_sha256\n",
    )
    .unwrap();
    fs::write(
        repo.join("domains/housing/bundle.json"),
        r#"{"schema":"law-atlas-pro.bundle.v1","domain":"housing","laws":[{"node_id":"KR:act:001814:20260828","law_name":"주차장법","kind":"법률","law_id":"001814","ef_yd":"20260828","articles_live":30,"byeolpyo_live":0}]}"#,
    )
    .unwrap();

    let mut bounds_lines = String::new();
    for i in 0..55 {
        let cid = format!("001814_c{i:02}");
        bounds_lines.push_str(&format!(
            "{{\"chain_id\":\"{cid}\",\"hi_den\":1,\"hi_num\":4,\"key\":\"k{i}\",\"op\":\"le\",\"quote\":\"주차요금 4배 이내\",\"quote_sha256\":\"1111111111111111111111111111111111111111111111111111111111111111\",\"source_sha256\":\"2222222222222222222222222222222222222222222222222222222222222222\",\"unit\":\"ratio\",\"upper_node_id\":\"KR:act:001814:20260828#9-3\"}}\n"
        ));
    }
    fs::write(repo.join("results/local/l5_bounds.jsonl"), bounds_lines).unwrap();

    let mut values_lines = String::new();
    for i in 0..65 {
        let lg = format!("{:07}", 3010001 + i);
        let oid = 2000000 + i;
        values_lines.push_str(&format!(
            "{{\"chain_id\":\"001814_c00\",\"den\":1,\"key\":\"k0\",\"lg_code\":\"{lg}\",\"num\":3,\"ordin_doc_id\":\"KR:ordin:{lg}:{oid}:20260101\",\"ordin_seq\":\"{oid}\",\"quote\":\"3배\",\"quote_sha256\":\"3333333333333333333333333333333333333333333333333333333333333333\",\"read_by\":\"machine\",\"site\":\"KR:ordin:{lg}:{oid}:20260101#1-0\",\"unit\":\"ratio\",\"upper_node_id\":\"KR:act:001814:20260828#9-3\"}}\n"
        ));
    }
    for i in 0..5 {
        let lg = format!("{:07}", 6990001 + i);
        let oid = 2100000 + i;
        values_lines.push_str(&format!(
            "{{\"chain_id\":\"001814_c00\",\"den\":1,\"key\":\"k0\",\"lg_code\":\"{lg}\",\"num\":9,\"ordin_doc_id\":\"KR:ordin:{lg}:{oid}:20260101\",\"ordin_seq\":\"{oid}\",\"quote\":\"9배\",\"quote_sha256\":\"4444444444444444444444444444444444444444444444444444444444444444\",\"read_by\":\"machine\",\"site\":\"KR:ordin:{lg}:{oid}:20260101#1-0\",\"unit\":\"ratio\",\"upper_node_id\":\"KR:act:001814:20260828#9-3\"}}\n"
        ));
    }
    for i in 0..10 {
        let lg = format!("{:07}", 3020001 + i);
        let oid = 2200000 + i;
        values_lines.push_str(&format!(
            "{{\"chain_id\":\"001814_c01\",\"den\":1,\"key\":\"k1\",\"lg_code\":\"{lg}\",\"num\":2,\"ordin_doc_id\":\"KR:ordin:{lg}:{oid}:20260101\",\"ordin_seq\":\"{oid}\",\"quote\":\"2배\",\"quote_sha256\":\"5555555555555555555555555555555555555555555555555555555555555555\",\"read_by\":\"machine\",\"site\":\"KR:ordin:{lg}:{oid}:20260101#1-0\",\"unit\":\"ratio\",\"upper_node_id\":\"KR:act:001814:20260828#9-3\"}}\n"
        ));
    }
    for i in 0..52 {
        let lg = format!("{:07}", 6980001 + i);
        let oid = 2300000 + i;
        values_lines.push_str(&format!(
            "{{\"chain_id\":\"001814_c01\",\"den\":1,\"key\":\"k1\",\"lg_code\":\"{lg}\",\"num\":8,\"ordin_doc_id\":\"KR:ordin:{lg}:{oid}:20260101\",\"ordin_seq\":\"{oid}\",\"quote\":\"8배\",\"quote_sha256\":\"6666666666666666666666666666666666666666666666666666666666666666\",\"read_by\":\"machine\",\"site\":\"KR:ordin:{lg}:{oid}:20260101#1-0\",\"unit\":\"ratio\",\"upper_node_id\":\"KR:act:001814:20260828#9-3\"}}\n"
        ));
    }
    fs::write(repo.join("results/local/l5_values.jsonl"), values_lines).unwrap();

    let out = temp_test_dir("w3_ad04_out");
    build_site(&repo, &out).expect("build_site W3-AD-04 fixture");
    check_site(&repo, &out).expect("check_site W3-AD-04 fixture");

    let index_html = fs::read_to_string(out.join("index.html")).unwrap();
    for i in 0..55 {
        let opt = format!("<option value=\"001814_c{i:02}\"");
        assert!(
            index_html.contains(&opt),
            "missing chain option {opt} in #chain-select"
        );
    }
    assert!(index_html.contains("표시 24 / 전체 70건 · 범위 밖 우선"));
    assert!(index_html.contains("data-dots-total=\"70\""));
    assert!(index_html.contains("data-dots-shown=\"24\""));

    let map_json = json::parse(&fs::read_to_string(out.join("data/map.json")).unwrap()).unwrap();
    let c00 = map_json
        .get("chains")
        .and_then(|c| c.get("001814_c00"))
        .expect("chain c00");
    assert_eq!(c00.get_u64("dots_total"), Some(70));
    assert_eq!(c00.get_u64("dots_shown"), Some(48));
    let c00_dots = c00.get("dots").and_then(Json::as_arr).unwrap();
    assert_eq!(c00_dots.len(), 48);
    assert!(c00_dots[..5]
        .iter()
        .all(|d| d.get_bool("in_range") == Some(false)));
    assert!(c00_dots[5..]
        .iter()
        .all(|d| d.get_bool("in_range") == Some(true)));

    let c01 = map_json
        .get("chains")
        .and_then(|c| c.get("001814_c01"))
        .expect("chain c01");
    assert_eq!(c01.get_u64("dots_total"), Some(62));
    assert_eq!(c01.get_u64("dots_shown"), Some(52));
    let c01_dots = c01.get("dots").and_then(Json::as_arr).unwrap();
    assert_eq!(c01_dots.len(), 52);
    assert!(c01_dots
        .iter()
        .all(|d| d.get_bool("in_range") == Some(false)));

    let _ = fs::remove_dir_all(&repo);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn w3_f1_korean_branch_article_paragraph_item_formatting() {
    assert_eq!(format_path_korean("43_2"), "제43조의2");
    assert_eq!(format_path_korean("84_3-1"), "제84조의3제1항");
    assert_eq!(format_path_korean("3_5"), "제3조의5");
    assert_eq!(format_path_korean("55_2"), "제55조의2");
    assert_eq!(format_path_korean("10-2_3-4_5"), "제10조제2항의3제4호의5");
    assert_eq!(format_path_korean("19_13-0-2_2"), "제19조의13제2호의2");
    assert_eq!(format_path_korean("10-2-3"), "제10조제2항제3호");
    assert_eq!(format_path_korean("byeolpyo-1_2"), "별표 1의2");
    assert_eq!(format_path_korean(""), "법령 전체");
}

#[test]
fn w4_n7_real_disk_sha256_verification_and_tamper_rejection() {
    let repo = temp_test_dir("w4_n7_repo");
    fs::create_dir_all(repo.join("spec")).unwrap();
    fs::create_dir_all(repo.join("domains/envfood/sources")).unwrap();
    fs::create_dir_all(repo.join("results/envfood")).unwrap();
    fs::create_dir_all(repo.join("results/local")).unwrap();
    fs::create_dir_all(repo.join("lean")).unwrap();

    fs::write(
        repo.join("lean/lean-toolchain"),
        "leanprover/lean4:v4.35.0\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/lg_codes.csv"),
        "lg_code,level,full_name,name,parent_code,parent_name,status,source_file\n\
6110000,광역,서울특별시,본청,6110000,서울특별시,현행,a.xml\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/chains.csv"),
        "chain_id,domain,law_name,law_id,ef_yd,law_kind,article,upper_article_id,upper_node_id,node_note,wording,class,range_op,range_lo,range_hi,range_unit,range_text,local_kind,linked_count,linked_lg_estimate,source_path,source_sha256\n",
    )
    .unwrap();

    let excerpt_bytes = b"article 3: 5 workers threshold\n";
    let excerpt_sha = sha256::digest_hex(excerpt_bytes);
    let excerpt_path = repo.join("domains/envfood/sources/excerpt.txt");
    fs::write(&excerpt_path, excerpt_bytes).unwrap();

    fs::write(
        repo.join("domains/envfood/sources/manifest.json"),
        format!(
            "{{\"domain\":\"envfood\",\"files\":[{{\"path\":\"domains/envfood/sources/excerpt.txt\",\"sha256\":\"{excerpt_sha}\"}}]}}"
        ),
    )
    .unwrap();
    fs::write(
        repo.join("domains/envfood/bundle.json"),
        r#"{"schema":"law-atlas-pro.envfood.bundle.v1","domain":"envfood","statutes":[{"doc_id":"KR:act:013993:20260701","title":"중대재해 처벌 등에 관한 법률","kind":"act","law_id":"013993","ef_yd":"20260701","articles_live":16,"byeolpyo_count":0}]}"#,
    )
    .unwrap();
    fs::write(
        repo.join("domains/envfood/study.json"),
        format!(
            "{{\"schema\":\"law-atlas-pro.study.v1\",\"domain\":\"envfood\",\"exams\":[{{\"exam\":\"환경 시험\",\"subject\":\"법규\",\"issuer\":\"공단\",\"source\":{{\"url\":\"https://www.q-net.or.kr/cst006.do\",\"file\":\"domains/envfood/sources/excerpt.txt\",\"sha256\":\"{excerpt_sha}\"}},\"scope_items\":[{{\"label\":\"중대재해법\",\"limitation\":null,\"laws\":[{{\"law_name\":\"중대재해 처벌 등에 관한 법률\",\"node_ids\":[\"KR:act:013993:20260701\"]}}],\"quote\":\"중대재해\"}}]}}],\"concepts\":[],\"edges\":[]}}"
        ),
    )
    .unwrap();
    fs::write(
        repo.join("results/envfood/upper_numbers.jsonl"),
        format!(
            "{{\"node\":\"KR:act:013993:20260701#3\",\"law\":\"중대재해 처벌 등에 관한 법률\",\"what\":\"상시근로자\",\"cmp\":\"ge\",\"value\":5,\"unit\":\"명\",\"quote\":\"5명\",\"source\":\"domains/envfood/sources/excerpt.txt:1\",\"source_sha256\":\"{excerpt_sha}\",\"note\":\"\"}}\n"
        ),
    )
    .unwrap();
    let untracked_file = concat!("up", "stream/ordin_seq/999/body.html");
    fs::write(
        repo.join("results/local/candidates_verified.jsonl"),
        format!(
            "{{\"from_node_id\":\"KR:ordin:6110000:2000001:20260101#1-0\",\"ordin_title\":\"테스트 조례\",\"lg_name\":\"서울특별시\",\"ordin_ef_yd\":\"20260101\",\"resolve_reason\":\"moved\",\"target_label\":\"제1조\",\"kernel_verified\":false,\"human_verified\":false,\"evidence\":[{{\"role\":\"ordinance\",\"quote\":\"이동 조문\",\"sha256\":\"{}\",\"file\":\"{untracked_file}\"}}]}}\n",
            "a".repeat(64)
        ),
    )
    .unwrap();

    let out = temp_test_dir("w4_n7_out");
    build_site(&repo, &out).expect("clean-clone build without untracked raw dir passes");
    check_site(&repo, &out).expect("check_site passes when tracked disk SHAs match");

    let build_json =
        json::parse(&fs::read_to_string(out.join("data/build.json")).unwrap()).unwrap();
    let sv = build_json
        .get("sha_verification")
        .expect("sha_verification metadata");
    assert_eq!(sv.get_str("verified_scope"), Some("tracked_repo_files"));
    assert_eq!(
        sv.get_str("untracked_upstream_scope"),
        Some("source_manifest_at_extraction")
    );
    assert_eq!(sv.get_u64("tracked_source_refs_verified"), Some(3));
    assert!(sv.get_u64("untracked_upstream_refs_recorded").unwrap_or(0) >= 1);

    let cands_html = fs::read_to_string(out.join("candidates.html")).unwrap();
    assert!(cands_html.contains("수집 원본(ordin_seq/999/body.html)"));
    assert!(!cands_html.contains(concat!("up", "stream/")));

    fs::write(&excerpt_path, b"article 3: 6 workers threshold\n").unwrap();
    let tamper_check = check_site(&repo, &out);
    assert!(
        tamper_check.is_err(),
        "check_site MUST fail on 1-byte tracked source tamper"
    );
    assert!(tamper_check.unwrap_err().contains("STALE_SHA"));
    assert!(
        build_site(&repo, &out).is_err(),
        "build_site MUST also reject stale tracked source SHA"
    );

    fs::write(&excerpt_path, excerpt_bytes).unwrap();
    check_site(&repo, &out).expect("check_site passes again after restoring tracked source");

    let bundle_path = repo.join("domains/envfood/bundle.json");
    let orig_bundle = fs::read(&bundle_path).unwrap();
    let mut modified_bundle = orig_bundle.clone();
    modified_bundle.push(b'\n');
    fs::write(&bundle_path, &modified_bundle).unwrap();
    assert!(
        check_site(&repo, &out).is_err(),
        "check_site MUST fail on 1-byte build.json input tamper"
    );

    let _ = fs::remove_dir_all(&repo);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn w4_public_law_6_honest_stub_cards_no_fake_lean_or_100pct() {
    let repo = temp_test_dir("w4_publaw6_repo");
    fs::create_dir_all(repo.join("spec")).unwrap();
    fs::create_dir_all(repo.join("domains/building")).unwrap();
    fs::create_dir_all(repo.join("domains/housing")).unwrap();
    fs::create_dir_all(repo.join("lean")).unwrap();

    fs::write(
        repo.join("lean/lean-toolchain"),
        "leanprover/lean4:v4.35.0\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/lg_codes.csv"),
        "lg_code,level,full_name,name,parent_code,parent_name,status,source_file\n\
6110000,광역,서울특별시,본청,6110000,서울특별시,현행,a.xml\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/chains.csv"),
        "chain_id,domain,law_name,law_id,ef_yd,law_kind,article,upper_article_id,upper_node_id,node_note,wording,class,range_op,range_lo,range_hi,range_unit,range_text,local_kind,linked_count,linked_lg_estimate,source_path,source_sha256\n",
    )
    .unwrap();
    fs::write(
        repo.join("domains/building/bundle.json"),
        r#"{"schema":"law-atlas-pro.bundle.v1","domain":"building","laws":[{"node_id":"KR:act:001823:20261112","law_name":"건축법","kind":"법률","law_id":"001823","ef_yd":"20261112","articles_live":113,"byeolpyo_live":1},{"node_id":"KR:act:009318:20261112","law_name":"국토의 계획 및 이용에 관한 법률","kind":"법률","law_id":"009318","ef_yd":"20261112","articles_live":144,"byeolpyo_live":0}]}"#,
    )
    .unwrap();
    fs::write(
        repo.join("domains/housing/bundle.json"),
        r#"{"schema":"law-atlas-pro.bundle.v1","domain":"housing","laws":[{"node_id":"KR:act:009410:20270909","law_name":"도시 및 주거환경정비법","kind":"법률","law_id":"009410","ef_yd":"20270909","articles_live":141,"byeolpyo_live":0},{"node_id":"KR:act:001809:20270309","law_name":"주택법","kind":"법률","law_id":"001809","ef_yd":"20270309","articles_live":106,"byeolpyo_live":0}]}"#,
    )
    .unwrap();
    fs::write(
        repo.join("domains/housing/study.json"),
        r#"{"schema":"law-atlas-pro.study.v1","domain":"housing","exams":[{"exam":"공인중개사 자격시험 제1차·제2차 시험(「공인중개사법 시행령」 별표 1; 2026년도 제37회 한국산업인력공단 공고 제2026-117호)","subject":"부동산공법","issuer":"한국산업인력공단(Q-Net, 공고 제2026-117호)","source":{"url":"https://www.law.go.kr/LSW/lsInfoP.do?lsId=001654","file":"notice_broker.html","sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},"scope_items":[{"label":"제2차시험 — 부동산공법 중 부동산 중개에 관련되는 규정","limitation":"한정 있음: 부동산 중개에 관련되는 규정","laws":[{"law_name":"도시 및 주거환경정비법","node_ids":["KR:act:009410:20270909"]},{"law_name":"주택법","node_ids":["KR:act:001809:20270309"]},{"law_name":"국토의 계획 및 이용에 관한 법률","node_ids":[]},{"law_name":"건축법","node_ids":["KR:act:001823:20261112"]},{"law_name":"도시개발법","node_ids":[]},{"law_name":"농지법","node_ids":[]}],"quote":"부동산공법 6개 법률"}]}],"concepts":[],"edges":[]}"#,
    )
    .unwrap();

    let out = temp_test_dir("w4_publaw6_out");
    build_site(&repo, &out).expect("build public-law-6 fixture");
    check_site(&repo, &out).expect("check public-law-6 fixture");

    let build_json =
        json::parse(&fs::read_to_string(out.join("data/build.json")).unwrap()).unwrap();
    assert_eq!(
        build_json.get("counts").and_then(|c| c.get_u64("statutes")),
        Some(4),
        "stub cards must never inflate loaded statute counts"
    );

    let housing_html = fs::read_to_string(out.join("domains/housing/index.html")).unwrap();
    assert!(housing_html
        .contains("공인중개사 2차 부동산공법 6개 시험 법률 구성 (수록 4 · 아직 싣지 않은 법령 2)"));
    assert_eq!(
        housing_html
            .matches("data-public-law-status=\"loaded\"")
            .count(),
        4
    );
    assert_eq!(
        housing_html
            .matches("data-public-law-status=\"stub\"")
            .count(),
        2
    );
    assert!(housing_html.contains("도시개발법"));
    assert!(housing_html.contains("농지법"));
    assert!(housing_html.contains("아직 싣지 않은 법령"));
    assert!(housing_html.contains("한정 있음: 부동산 중개에 관련되는 규정"));
    assert!(housing_html.contains("한국산업인력공단(큐넷) 공고 제2026-117호"));
    assert!(housing_html
        .contains("https://www.q-net.or.kr/crf005.do?id=crf00503s01&amp;gSite=L&amp;jmCd=9630"));
    assert!(!housing_html.contains("100%"));

    let index_html = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(index_html.contains("도시개발법"));
    assert!(index_html.contains("농지법"));
    assert!(index_html.contains("아직 싣지 않은 법령"));
    assert!(index_html.contains("공고 제2026-117호"));

    let llms_txt = fs::read_to_string(out.join("llms.txt")).unwrap();
    assert!(llms_txt.contains("공인중개사 2차 부동산공법 6개 시험 법률 구성"));
    assert!(llms_txt.contains("아직 싣지 않은 법령 (2법): 도시개발법, 농지법"));
    assert!(llms_txt.contains("한정 있음: 부동산 중개에 관련되는 규정"));
    assert!(llms_txt.contains("공고 제2026-117호"));
    assert!(llms_txt.contains("https://www.q-net.or.kr/crf005.do?id=crf00503s01&gSite=L&jmCd=9630"));

    let _ = fs::remove_dir_all(&repo);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn w4_ad04_05_06_07_path_norm_source_ref_full_rows_and_honest_status() {
    assert_eq!(
        normalize_repo_rel_path("./domains/envfood/sources/excerpt.txt").unwrap(),
        Some("domains/envfood/sources/excerpt.txt".to_string())
    );
    assert!(normalize_repo_rel_path("domains/../domains/envfood/sources/excerpt.txt").is_err());
    assert!(normalize_repo_rel_path("/etc/passwd").is_err());
    assert!(normalize_repo_rel_path(concat!("C", ":/Windows/win.ini")).is_err());

    let repo = temp_test_dir("w4_ad04_07_repo");
    fs::create_dir_all(repo.join("spec")).unwrap();
    fs::create_dir_all(repo.join("domains/envfood/sources")).unwrap();
    fs::create_dir_all(repo.join("results/envfood")).unwrap();
    fs::create_dir_all(repo.join("lean")).unwrap();

    fs::write(
        repo.join("lean/lean-toolchain"),
        "leanprover/lean4:v4.35.0\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/lg_codes.csv"),
        "lg_code,level,full_name,name,parent_code,parent_name,status,source_file\n\
6110000,광역,서울특별시,본청,6110000,서울특별시,현행,a.xml\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/chains.csv"),
        "chain_id,domain,law_name,law_id,ef_yd,law_kind,article,upper_article_id,upper_node_id,node_note,wording,class,range_op,range_lo,range_hi,range_unit,range_text,local_kind,linked_count,linked_lg_estimate,source_path,source_sha256\n",
    )
    .unwrap();

    let excerpt_bytes = b"o3 alert threshold 120 ppb\n";
    let excerpt_sha = sha256::digest_hex(excerpt_bytes);
    fs::write(
        repo.join("domains/envfood/sources/excerpt.txt"),
        excerpt_bytes,
    )
    .unwrap();
    fs::write(
        repo.join("domains/envfood/bundle.json"),
        r#"{"schema":"law-atlas-pro.envfood.bundle.v1","domain":"envfood","statutes":[{"doc_id":"KR:act:001773:20260701","title":"대기환경보전법","kind":"act","law_id":"001773","ef_yd":"20260701","articles_live":95,"byeolpyo_count":0}]}"#,
    )
    .unwrap();

    let mut upper_lines = String::new();
    for i in 1..=45 {
        upper_lines.push_str(&format!(
            "{{\"node\":\"KR:act:001773:20260701#{i}\",\"law\":\"대기환경보전법\",\"what\":\"기준 항목 {i}\",\"cmp\":\"le\",\"value\":{i},\"unit\":\"배\",\"quote\":\"기준 {i}\",\"source\":\"domains/envfood/sources/excerpt.txt:1\",\"source_sha256\":\"{excerpt_sha}\",\"note\":\"EnvFood.Air.const_{i}\"}}\n"
        ));
    }
    let upper_path = repo.join("results/envfood/upper_numbers.jsonl");
    fs::write(&upper_path, &upper_lines).unwrap();

    let out = temp_test_dir("w4_ad04_07_out");
    build_site(&repo, &out).expect("build 45-row envfood upper_numbers");
    check_site(&repo, &out).expect("check 45-row envfood upper_numbers");

    let lean_html = fs::read_to_string(out.join("lean.html")).unwrap();
    let sec_start = lean_html
        .find("aria-labelledby=\"dt-envfood-upper-numbers\"")
        .expect("envfood upper_numbers section exists");
    let sec_rest = &lean_html[sec_start..];
    let sec_end = sec_rest.find("</section>").unwrap();
    let sec_html = &sec_rest[..sec_end];

    assert!(sec_html.contains("(45건)"));
    let body_start = sec_html.find("<tbody>").unwrap();
    let body_html = &sec_html[body_start..];
    assert_eq!(
        body_html.matches("<tr>").count(),
        45,
        "all 45/45 rows must render without .take(40) truncation"
    );
    assert!(body_html.contains("기준 항목 45"));
    assert!(body_html.contains("상위법 기준값"));
    assert!(body_html.contains("EnvFood.Air.const_45"));
    assert!(!body_html.contains("범위 안"));
    assert!(!body_html.contains("badge--lean"));

    let bad_zero_sha = "0".repeat(64);
    fs::write(
        &upper_path,
        format!(
            "{{\"node\":\"KR:act:001773:20260701#1\",\"law\":\"대기환경보전법\",\"what\":\"점검\",\"cmp\":\"le\",\"value\":1,\"unit\":\"배\",\"quote\":\"1\",\"source\":\"./domains/envfood/sources/excerpt.txt:1\",\"source_sha256\":\"{bad_zero_sha}\"}}\n"
        ),
    )
    .unwrap();
    assert!(
        verify_tracked_repo_shas(&repo).is_err(),
        "leading ./ bypass with bad SHA must FAIL"
    );

    fs::write(
        &upper_path,
        format!(
            "{{\"node\":\"KR:act:001773:20260701#1\",\"law\":\"대기환경보전법\",\"what\":\"점검\",\"cmp\":\"le\",\"value\":1,\"unit\":\"배\",\"quote\":\"1\",\"source\":\"domains/../domains/envfood/sources/excerpt.txt:1\",\"source_sha256\":\"{bad_zero_sha}\"}}\n"
        ),
    )
    .unwrap();
    assert!(
        verify_tracked_repo_shas(&repo).is_err(),
        "parent traversal .. with bad SHA must FAIL"
    );

    fs::write(
        &upper_path,
        format!(
            "{{\"node\":\"KR:act:001773:20260701#1\",\"law\":\"대기환경보전법\",\"what\":\"점검\",\"cmp\":\"le\",\"value\":1,\"unit\":\"배\",\"quote\":\"1\",\"source_ref\":\"domains/envfood/sources/excerpt.txt\",\"source_sha256\":\"{bad_zero_sha}\"}}\n"
        ),
    )
    .unwrap();
    assert!(
        verify_tracked_repo_shas(&repo).is_err(),
        "source_ref with bad SHA must FAIL"
    );

    fs::write(
        &upper_path,
        format!(
            "{{\"node\":\"KR:act:001773:20260701#1\",\"law\":\"대기환경보전법\",\"what\":\"점검\",\"cmp\":\"le\",\"value\":1,\"unit\":\"배\",\"quote\":\"1\",\"source_sha256\":\"{bad_zero_sha}\"}}\n"
        ),
    )
    .unwrap();
    assert!(
        verify_tracked_repo_shas(&repo).is_err(),
        "SHA-256 with empty/missing source path must FAIL"
    );

    let _ = fs::remove_dir_all(&repo);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn w4_f03_f04_f11_brokerage_honest_status_casefold_nested_and_fail_closed() {
    let repo = temp_test_dir("w4_f03_f04_repo");
    fs::create_dir_all(repo.join("spec")).unwrap();
    fs::create_dir_all(repo.join("domains/housing")).unwrap();
    fs::create_dir_all(repo.join("results/local")).unwrap();
    fs::create_dir_all(repo.join("results/taxcus/t2")).unwrap();
    fs::create_dir_all(repo.join("lean")).unwrap();

    fs::write(
        repo.join("lean/lean-toolchain"),
        "leanprover/lean4:v4.35.0\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/lg_codes.csv"),
        "lg_code,level,full_name,name,parent_code,parent_name,status,source_file\n\
6110000,광역,서울특별시,본청,6110000,서울특별시,현행,a.xml\n",
    )
    .unwrap();
    fs::write(
        repo.join("spec/chains.csv"),
        "chain_id,domain,law_name,law_id,ef_yd,law_kind,article,upper_article_id,upper_node_id,node_note,wording,class,range_op,range_lo,range_hi,range_unit,range_text,local_kind,linked_count,linked_lg_estimate,source_path,source_sha256\n",
    )
    .unwrap();
    fs::write(
        repo.join("domains/housing/bundle.json"),
        r#"{"schema":"law-atlas-pro.bundle.v1","domain":"housing","laws":[{"node_id":"KR:act:001809:20270309","law_name":"주택법","kind":"법률","law_id":"001809","ef_yd":"20270309","articles_live":106,"byeolpyo_live":0}]}"#,
    )
    .unwrap();
    fs::write(
        repo.join("results/local/brokerage_16sido_summary.json"),
        r#"[
            {"title":"서울특별시 주택 중개보수 등에 관한 조례","doc_id":"KR:ordin:6110000:2000188:20221230","mode":"hwp_table_parsed","cells":12,"hwp_sha256":"1111111111111111111111111111111111111111111111111111111111111111"},
            {"title":"세종특별자치시 주택의 중개보수 등에 관한 조례","doc_id":"KR:ordin:5690000:2118624:20230417","mode":"byeolpyo_deleted_incorporates_rule_by_ref","cells":0,"hwp_sha256":""}
        ]"#,
    )
    .unwrap();
    fs::write(
        repo.join("results/taxcus/t2/candidates.jsonl"),
        format!(
            "{{\"id\":\"TC-1\",\"file\":\"asof/국세기본법/법률.md\",\"source_ref\":\"{}/285905.html\",\"source_sha256\":\"{}\"}}\n",
            concat!("up", "stream/central_web"),
            "2".repeat(64)
        ),
    )
    .unwrap();

    let out = temp_test_dir("w4_f03_f04_out");
    build_site(&repo, &out).expect("build brokerage + nested taxcus t2 fixture");
    check_site(&repo, &out).expect("check passes on valid nested taxcus t2");

    let lean_html = fs::read_to_string(out.join("lean.html")).unwrap();
    let sec_start = lean_html
        .find("aria-labelledby=\"dt-brokerage-16sido-hwp\"")
        .expect("brokerage table rendered");
    let sec_rest = &lean_html[sec_start..];
    let sec_end = sec_rest.find("</section>").unwrap();
    let sec_html = &sec_rest[..sec_end];
    assert!(sec_html.contains("1개 HWP 추출 · 1개 상위 규칙 준용"));
    assert!(sec_html.contains("HWP 추출"));
    assert!(sec_html.contains("상위 규칙 준용"));
    assert!(!sec_html.contains("범위 안"));
    assert!(!sec_html.contains("badge--lean"));
    assert!(!sec_html.contains("C_007292_byl1_1_1_rate"));

    let nested_t2 = repo.join("results/taxcus/t2/candidates.jsonl");
    fs::write(
        &nested_t2,
        "{\"id\":\"TC-CASE\",\"source\":\"Spec/lg_codes.csv\",\"source_sha256\":\"deadbeef\"}\n",
    )
    .unwrap();
    assert!(
        verify_tracked_repo_shas(&repo).is_err(),
        "W4-F04: mixed-case tracked prefix Spec/ in nested results/taxcus/t2 must FAIL"
    );

    fs::write(
        &nested_t2,
        "{\"id\":\"TC-BADHEX\",\"file\":\"asof/국세기본법/법률.md\",\"source_sha256\":\"deadbeef\"}\n",
    )
    .unwrap();
    assert!(
        verify_tracked_repo_shas(&repo).is_err(),
        "W4-F04: non-64-hex SHA on untracked allowlisted ref must FAIL"
    );

    fs::write(&nested_t2, "{not valid jsonl\n").unwrap();
    assert!(
        verify_tracked_repo_shas(&repo).is_err(),
        "F-11: unparsable JSONL line must fail closed"
    );

    fs::write(&nested_t2, "").unwrap();
    fs::write(repo.join("domains/housing/study.json"), "{broken json").unwrap();
    assert!(
        verify_tracked_repo_shas(&repo).is_err(),
        "F-11: unparsable study.json must fail closed"
    );

    fs::write(
        repo.join("domains/housing/study.json"),
        format!(
            "{{\"schema\":\"law-atlas-pro.study.v1\",\"domain\":\"housing\",\"exams\":[{{\"exam\":\"test\",\"source\":{{\"url\":\"https://www.q-net.or.kr/a\",\"sha256\":\"{}\"}}}}]}}",
            "3".repeat(64)
        ),
    )
    .unwrap();
    assert!(
        verify_tracked_repo_shas(&repo).is_err(),
        "F-11: exam source with sha256 but empty file must fail closed"
    );

    assert!(
        verify_build_inputs_on_disk(
            &repo,
            &format!(
                "{{\"inputs\":[{{\"path\":\"spec/../spec/lg_codes.csv\",\"sha256\":\"{}\",\"bytes\":1}}]}}",
                "4".repeat(64)
            )
        )
        .is_err(),
        "F-11: build.json parent traversal input path must fail closed"
    );

    let _ = fs::remove_dir_all(&repo);
    let _ = fs::remove_dir_all(&out);
}
