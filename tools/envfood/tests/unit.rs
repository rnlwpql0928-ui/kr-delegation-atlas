use efscan::detect::{
    agency_status, agency_tokens, bare_former_agencies, gov_old_tokens, gov_tokens, malformed_refs,
    number_words, stale_dates, strip_revision_tags,
};
use efscan::html::{
    extract_byeolpyo_list, html_to_clean_lines, parse_html_doc, parse_html_doc_with_family,
};
use efscan::id::{circled_para_num, format_node_id, is_valid_sha256, validate_node_id};
use efscan::json;
use efscan::sha256::sha256_hex;
use efscan::{analyze, render_candidates_csv, render_candidates_jsonl, Corpus, GovDoc};

#[test]
fn sha256_nist_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"),
        "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
    );
    assert!(is_valid_sha256(&sha256_hex(b"abc")));
    assert!(!is_valid_sha256("ABC"));
    assert!(!is_valid_sha256(&"a".repeat(63)));
}

#[test]
fn spec_id_boundary_enforcement() {
    assert!(validate_node_id("KR:act:001766:20261208").is_ok());
    assert!(validate_node_id("KR:act:001766:20261208#15-1-2").is_ok());
    assert!(validate_node_id("KR:rule:007364:20261208#byeolpyo-4/1.2").is_ok());
    assert!(validate_node_id("KR:decree:003786:20261208#16_2-1-3-1").is_ok());
    assert!(validate_node_id("KR:admrule:2002630:20260701#1-0").is_ok());
    assert!(validate_node_id("KR:ordin:3040000:2145180:20260227#1-0").is_ok());
    assert!(validate_node_id("KR:act:001766:20261208#buchik-21895-1-1").is_ok());
    assert!(validate_node_id("KR:act:001766:20261208#reason").is_ok());

    assert!(validate_node_id("KR:act:000000:20261208#1").is_err());
    assert!(validate_node_id("KR:ordin:0000000:2145180:20260227#1").is_err());
    assert!(validate_node_id("KR:act:001766:20261208#111-1-1-3-1").is_err());
    assert!(validate_node_id("KR:act:001766:20261208#1-1-1-가").is_err());
    assert!(validate_node_id("KR:act:001766:20261399#1").is_err());

    let mok_id = format_node_id(
        "KR:rule:007364:20261208",
        (26, 0),
        Some(3),
        Some((1, 0)),
        Some('다'),
    )
    .expect("valid mok id");
    assert_eq!(mok_id, "KR:rule:007364:20261208#26-3-1-3");
}

#[test]
fn circled_numerals_cover_1_to_50() {
    let all = "①②③④⑤⑥⑦⑧⑨⑩⑪⑫⑬⑭⑮⑯⑰⑱⑲⑳㉑㉒㉓㉔㉕㉖㉗㉘㉙㉚㉛㉜㉝㉞㉟㊱㊲㊳㊴㊵㊶㊷㊸㊹㊺㊻㊼㊽㊾㊿";
    let nums: Vec<u32> = all
        .chars()
        .map(|c| circled_para_num(c).expect("circled"))
        .collect();
    let expected: Vec<u32> = (1..=50).collect();
    assert_eq!(nums, expected);
    assert_eq!(circled_para_num('1'), None);
}

#[test]
fn html_strips_unclosed_img_without_swallowing_prose() {
    let raw = "<p class=\"pty1_p4\">제1조(목적) ① 본문 <img src=\"a.png\" alt=\"x\"\n제2조(정의) ① 살아남아야 하는 조문</p>";
    let lines = html_to_clean_lines(raw);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("제2조(정의)") && l.contains("살아남아야")),
        "unclosed <img swallowed subsequent prose: {lines:?}"
    );
}

#[test]
fn html_splits_buchik_and_detects_real_defects() {
    let act_html = r#"
<div class="lawcon">
<p class="pty1_p4">제1조(목적) ① 이 법은 제2조제1항 및 제99조에 따른다.</p>
<p class="pty1_de2_1">② 제3조에 따른 기준을 적용한다.</p>
<p class="pty1_de2_1">③ 2024년 12월 31일까지 노동부장관에게 보고하여야 한다. &lt;개정 2020. 1. 1.&gt;</p>
<p class="pty1_de2_1">④ 2분의 1(40퍼센트)을 초과할 수 없다.</p>
<p class="pty1_de2_1">⑤ 2028년 12월 31일까지 고용노동부장관에게 제출한다.</p>
<p class="pty1_de2_1">⑥ 2020년 1월 1일 당시 노동부령 제123호에 따른다.</p>
<p class="pty1_p4">제2조(정의) ① 본문이다.</p>
<p class="pty1_p4">제3조 삭제 &lt;2021. 1. 1.&gt;</p>
</div>
<div id="arDivArea">
<p class="pty1_p4">제1조(시행일) 이 법은 공포한 날부터 시행한다.</p>
<p class="pty1_p4">제99조(경과조치) 부칙 조문은 본칙 제99조를 가리지 않는다.</p>
</div>
"#;

    let doc = parse_html_doc(
        "osh_act.html",
        "KR:act:001766:20261208",
        "act",
        "001766",
        "285379",
        "20261208",
        "산업안전보건법",
        act_html.as_bytes(),
    )
    .expect("parse act");

    assert!(!doc.articles.contains_key(&(99, 0)));
    assert!(doc.articles.get(&(3, 0)).is_some_and(|a| a.deleted));

    let gov = GovDoc {
        ef_yd: "20261002".to_string(),
        body: "고용노동부장관 행정안전부장관".to_string(),
        buchik: "종전의 노동부장관은 고용노동부장관으로 본다.".to_string(),
    };

    let report = analyze(
        &Corpus {
            docs: vec![doc],
            gov,
        },
        20261214,
        false,
    )
    .expect("analyze");
    let kinds: Vec<&str> = report.candidates.iter().map(|c| c.kind.as_str()).collect();
    assert!(
        kinds.contains(&"missing_target"),
        "missing_target not found: {kinds:?}"
    );
    assert!(
        kinds.contains(&"deleted_target"),
        "deleted_target not found: {kinds:?}"
    );
    assert!(
        kinds.contains(&"stale_date"),
        "stale_date not found: {kinds:?}"
    );
    assert!(
        kinds.contains(&"stale_agency"),
        "stale_agency not found: {kinds:?}"
    );
    assert!(
        kinds.contains(&"number_words"),
        "number_words not found: {kinds:?}"
    );

    assert!(report
        .candidates
        .iter()
        .all(|c| !c.human_checked && !c.model_reviewed));
    assert!(report
        .candidates
        .iter()
        .all(|c| is_valid_sha256(&c.source_sha256)));
    assert!(report
        .candidates
        .iter()
        .all(|c| validate_node_id(&c.node_id).is_ok()));

    let jsonl = render_candidates_jsonl(&report.candidates).expect("jsonl");
    assert!(!jsonl.contains('\r'));
    for ln in jsonl.lines() {
        let v = json::parse(ln).expect("cand json");
        let ev = v.get("evidence").and_then(|x| x.as_str()).expect("ev");
        let qs = v.get("quote_sha256").and_then(|x| x.as_str()).expect("qs");
        assert_eq!(qs, sha256_hex(ev.as_bytes()));
        assert!(
            v.get("target_node_id").is_some(),
            "missing uniform target_node_id key: {ln}"
        );
    }
    let long_clause = format!(
        "① {}끝까지 보존되어야 한다.",
        "가나다라마바사아자차".repeat(30)
    );
    assert_eq!(efscan::evidence_slice(&long_clause, 120), long_clause);
    let csv = render_candidates_csv(&report.candidates);
    assert!(!csv.contains('\r'));
    assert!(csv.starts_with("id,kind,family,node_id,file,line,source_sha256,quote_sha256,"));
    assert_eq!(csv.lines().count(), report.candidates.len() + 1);
}

#[test]
fn agency_and_date_and_number_word_edge_cases() {
    let now = gov_tokens("고용노동부장관 산업통상부장관");
    let old = gov_tokens("노동부장관 산업통상자원부장관");
    assert_eq!(agency_status("고용노동부", &now, &old), "current");
    assert_eq!(agency_status("노동부", &now, &old), "former");
    assert_eq!(agency_status("지방고용노동청", &now, &old), "excluded");

    let toks = agency_tokens("노동부령 제10호와 지방고용노동청장 및 노동부장관");
    let names: Vec<&str> = toks.iter().map(|(_, s)| s.as_str()).collect();
    assert!(names.contains(&"노동부"));
    assert_eq!(names.iter().filter(|&&n| n == "노동부").count(), 1);

    assert_eq!(
        stale_dates("2025년 6월 30일까지 신고한다.", 20261214).len(),
        1
    );
    assert_eq!(
        stale_dates("2027년 6월 30일까지 신고한다.", 20261214).len(),
        0
    );
    assert_eq!(stale_dates("2020년 1월 1일 당시 기준", 20261214).len(), 0);

    assert_eq!(number_words("100분의 50(50퍼센트)").len(), 0);
    assert_eq!(number_words("2분의 1(60퍼센트)").len(), 1);
    assert_eq!(number_words("1년(12개월)").len(), 0);
    assert_eq!(number_words("1년(10개월)").len(), 1);
}

#[test]
fn number_words_rejects_zero_denominator() {
    let before = number_words("0분의 1(100퍼센트)");
    assert_eq!(before.len(), 1, "expected zero-denom defect: {before:?}");
    assert!(before[0].1.contains("분모가 0"));
    assert!(!before[0].1.contains("inf") && !before[0].1.contains("NaN"));

    let after = number_words("100퍼센트(0분의 1)");
    assert_eq!(after.len(), 1, "expected zero-denom defect: {after:?}");
    assert!(after[0].1.contains("분모가 0"));
    assert!(!after[0].1.contains("inf") && !after[0].1.contains("NaN"));

    let z0 = number_words("0분의 0(0퍼센트)");
    assert_eq!(z0.len(), 1);
    assert!(z0[0].1.contains("분모가 0") && !z0[0].1.contains("NaN"));

    let z1 = number_words("0퍼센트(0분의 0)");
    assert_eq!(z1.len(), 1);
    assert!(z1[0].1.contains("분모가 0") && !z1[0].1.contains("NaN"));

    assert!(number_words("2분의 1(50퍼센트)").is_empty());
    assert!(number_words("50퍼센트(2분의 1)").is_empty());
}

#[test]
fn json_roundtrip_unicode() {
    let raw = r#"{"laws":[{"key":"act","title":"산업안전보건법","ok":true,"n":42}]}"#;
    let v = json::parse(raw).expect("parse");
    let laws = v.get("laws").and_then(|x| x.as_arr()).expect("arr");
    assert_eq!(laws.len(), 1);
    assert_eq!(
        laws[0].get("title").and_then(|x| x.as_str()),
        Some("산업안전보건법")
    );
}

#[test]
fn fp_regression_amendment_law_move_tags_and_malformed_refs() {
    let stripped = strip_revision_tags("[제610조에서 이동 <2012. 3. 5.>]");
    assert!(stripped.trim().is_empty(), "move tag leaked: {stripped}");
    let stripped2 = strip_revision_tags("[제336조에서 이동, 종전 제333조는 삭제 <2023. 11. 14.>]");
    assert!(
        stripped2.trim().is_empty(),
        "move tag 2 leaked: {stripped2}"
    );

    let bad_e = malformed_refs("② 법 제98조제1항에2호에 따른 성능검사 교육");
    assert_eq!(bad_e.len(), 1);
    assert!(bad_e[0].1.contains("제1항에2호"));

    let bad_ui = malformed_refs("① 법 제90조3제1항에 따른 식품안전관리 업무 평가");
    assert_eq!(bad_ui.len(), 1);
    assert!(bad_ui[0].1.contains("제90조3제1항"));

    let ok_ui = malformed_refs("① 법 제90조의3제1항에 따른 식품안전관리 업무 평가");
    assert!(ok_ui.is_empty());

    let bad_kkaji = malformed_refs("안전보건규칙 제21조, 제22조까지, 제33조에서 정한 기준");
    assert_eq!(bad_kkaji.len(), 1);
    assert!(bad_kkaji[0].1.contains("제21조, 제22조까지"));

    let ok_range = malformed_refs("제20조부터 제22조까지, 제33조");
    assert!(ok_range.is_empty());

    let html = r#"
<div class="lawcon">
<p class="pty1_p4">제1조(목적) ① 법률 제11882호 산업안전보건법 일부개정법률 제10조제2항의 개정규정에 따른다.</p>
<p class="pty1_p4">제2조(범위) ① 제1조부터 제5조까지를 적용한다.</p>
<p class="pty1_p4">제3조</p>
<p class="pty1_de2">[종전 제3조는 제4조로 이동 &lt;2023. 11. 14.&gt;]</p>
<p class="pty1_p4">제4조(이동조) ① 내용이다.</p>
<p class="pty1_de2">[제3조에서 이동 &lt;2023. 11. 14.&gt;]</p>
<p class="pty1_p4">제5조(끝) ① 끝이다.</p>
</div>
"#;
    let doc = parse_html_doc(
        "fp_reg.html",
        "KR:rule:007363:20260302",
        "rule",
        "007363",
        "273603",
        "20260302",
        "산업안전보건기준에 관한 규칙",
        html.as_bytes(),
    )
    .expect("parse");
    assert!(doc.articles.get(&(3, 0)).is_some_and(|a| a.deleted));

    let rep = analyze(
        &Corpus {
            docs: vec![doc],
            gov: GovDoc {
                ef_yd: "20261002".to_string(),
                body: "기후에너지환경부장관".to_string(),
                buchik: "환경부장관".to_string(),
            },
        },
        20261214,
        false,
    )
    .expect("analyze");
    assert!(
        rep.candidates.is_empty(),
        "unexpected FP on amendment law / moved article: {:?}",
        rep.candidates
    );
}

#[test]
fn extract_byeolpyo_utf8_char_boundary_no_panic() {
    let r1 = format!("[별표 1]{}", "가".repeat(400));
    let e1 = extract_byeolpyo_list(&r1);
    assert!(e1.is_empty());

    let r2 = format!("[별표 1]a{}", "가".repeat(300));
    let e2 = extract_byeolpyo_list(&r2);
    assert!(e2.is_empty());

    let r3 = format!(
        "[별표 2]{}</a><a href=\"?bylSeq=777888\">다운</a>",
        "가".repeat(90)
    );
    let e3 = extract_byeolpyo_list(&r3);
    assert_eq!(e3.len(), 1);
    assert_eq!(e3[0].num, "2");
    assert_eq!(e3[0].byl_seq, "777888");
    assert_eq!(e3[0].title, "가".repeat(90));

    let r4 = format!("[별표 3]{}bylSeq=123456", "가".repeat(70));
    let e4 = extract_byeolpyo_list(&r4);
    assert_eq!(e4.len(), 1);
    assert_eq!(e4[0].byl_seq, "123456");

    let r5 = format!("[별표 미닫힘{}", "가".repeat(100));
    assert!(extract_byeolpyo_list(&r5).is_empty());
}

#[test]
fn multi_family_isolation_prevents_cross_family_abbrev_leak() {
    let air_act_html = r#"<div class="lawcon">
<p class="pty1_p4">제1조(목적) ① 대기오염 방지.</p>
<p class="pty1_p4">제10조(위임) ① 필요한 사항은 기후에너지환경부령으로 정한다.</p>
</div>"#;
    let air_rul_html = r#"<div class="lawcon">
<p class="pty1_p4">제1조(시행) ① 법 제10조에 따른 기준이다.</p>
</div>"#;
    let food_act_html = r#"<div class="lawcon">
<p class="pty1_p4">제1조(목적) ① 식품위생 기준.</p>
<p class="pty1_p4">제20조(위임) ① 필요한 사항은 총리령으로 정한다.</p>
</div>"#;
    let food_rul_html = r#"<div class="lawcon">
<p class="pty1_p4">제1조(시행) ① 법 제10조에 따른 기준이다.</p>
</div>"#;
    let docs = vec![
        parse_html_doc_with_family(
            "air_act.html",
            "KR:act:001773:20261210",
            "act",
            "001773",
            "286741",
            "20261210",
            "대기환경보전법",
            "대기환경보전법",
            "기후에너지환경부령",
            air_act_html.as_bytes(),
        )
        .expect("air_act"),
        parse_html_doc_with_family(
            "air_rul.html",
            "KR:rule:007038:20261210",
            "rule",
            "007038",
            "292735",
            "20261210",
            "대기환경보전법 시행규칙",
            "대기환경보전법",
            "기후에너지환경부령",
            air_rul_html.as_bytes(),
        )
        .expect("air_rul"),
        parse_html_doc_with_family(
            "food_act.html",
            "KR:act:001805:20261008",
            "act",
            "001805",
            "285339",
            "20261008",
            "식품위생법",
            "식품위생법",
            "총리령",
            food_act_html.as_bytes(),
        )
        .expect("food_act"),
        parse_html_doc_with_family(
            "food_rul.html",
            "KR:rule:007634:20260901",
            "rule",
            "007634",
            "289161",
            "20260901",
            "식품위생법 시행규칙",
            "식품위생법",
            "총리령",
            food_rul_html.as_bytes(),
        )
        .expect("food_rul"),
    ];
    let rep = analyze(
        &Corpus {
            docs,
            gov: GovDoc {
                ef_yd: "20261002".to_string(),
                body: "기후에너지환경부장관".to_string(),
                buchik: "환경부장관".to_string(),
            },
        },
        20261214,
        true,
    )
    .expect("analyze");
    assert!(
        rep.candidates.iter().any(|c| c.kind == "missing_target"
            && c.family == "식품위생법"
            && c.target.contains("식품위생법")
            && c.target.contains("제10조")),
        "food rule citing missing 법 제10조 leaked into air act: {:?}",
        rep.candidates
    );
    assert!(
        rep.candidates
            .iter()
            .any(|c| c.kind == "orphan_delegation" && c.family == "식품위생법"),
        "food act orphan 총리령 delegation not detected: {:?}",
        rep.candidates
    );
    assert!(
        !rep.candidates.iter().any(|c| c.family == "대기환경보전법"),
        "unexpected candidate on clean air family: {:?}",
        rep.candidates
    );
}

#[test]
fn bare_former_agency_list_and_quotes() {
    let now = gov_tokens("기후에너지환경부장관 보건복지부장관 질병관리청장");
    let old = gov_tokens("환경부장관 기획재정부장관 산업통상자원부장관");
    let hits = bare_former_agencies(
        "교육부, 보건복지부, 환경부 및 질병관리청 등 중앙행정기관의 장",
        &now,
        &old,
    );
    assert_eq!(hits.len(), 1, "hits={hits:?}");
    assert_eq!(hits[0].1, "환경부");

    let clean = bare_former_agencies(
        "교육부, 보건복지부, 기후에너지환경부 및 질병관리청 등 중앙행정기관의 장",
        &now,
        &old,
    );
    assert!(clean.is_empty(), "clean={clean:?}");

    let quoted = bare_former_agencies("“환경부”를 “기후에너지환경부”로 한다.", &now, &old);
    assert!(quoted.is_empty(), "quoted={quoted:?}");

    let suffix_dup = bare_former_agencies("환경부장관 및 환경부령으로 정한다.", &now, &old);
    assert!(suffix_dup.is_empty(), "suffix_dup={suffix_dup:?}");

    let gov_now_fire = gov_tokens("행정안전부장관 소속으로 소방청을 둔다.");
    let gov_old_clean = gov_old_tokens("환경부장관 기후에너지환경부령 임산부 도로관리청");
    assert!(gov_now_fire.contains("소방청"));
    assert!(gov_old_clean.contains("환경부"));
    assert!(gov_old_clean.contains("기후에너지환경부"));
    assert!(!gov_old_clean.contains("임산부"));
    assert!(!gov_old_clean.contains("도로관리청"));
    assert_eq!(agency_status("한강유역환경청", &now, &old), "excluded");
    assert_eq!(agency_status("대기환경연구부", &now, &old), "excluded");
    assert_eq!(agency_status("도로관리청", &now, &old), "excluded");

    assert!(stale_dates(
        "2009년 7월 1일부터 2012년 6월 30일까지의 기간 중 교육을 받아야 하는 사람",
        20261214
    )
    .is_empty());
    assert!(stale_dates(
        "2018년 4월 1일부터 2019년 6월 30일까지에 해당하는 경우에는",
        20261214
    )
    .is_empty());
}

#[test]
fn fp_regression_parenthetical_same_para_and_coord_abbrev() {
    let act_html = r#"
<div class="lawcon">
<p class="pty1_p4">제4조(금지) ① 금지한다.</p>
<p class="pty1_p4">제5조(금지2) ① 금지한다.</p>
<p class="pty1_p4">제6조(금지3) ① 금지한다.</p>
<p class="pty1_p4">제8조(금지4) ① 금지한다.</p>
<p class="pty1_p4">제37조(영업허가) ① 허가받는다.</p>
<p class="pty1_p4">제41조(교육) ① 받는다.</p>
<p class="pty1_p4">제60조의5(지정) ① 지정한다.</p>
<p class="pty1_p4">제60조의6(취소) ① 취소한다.</p>
<p class="pty1_p4">제88조(준용) ③ 준용한다.</p>
</div>
"#;
    let dec_html = r#"
<div class="lawcon">
<p class="pty1_p4">제21조(업종) 다음 각 호와 같다.</p>
<p class="pty1_de2">1. 제조업</p>
<p class="pty1_de2">5. 판매업</p>
<p class="pty1_p4">제37조 삭제 &lt;2010. 1. 1.&gt;</p>
<p class="pty1_p4">제63조(포상) ① 법 제4조부터 제6조(법 제88조에서 준용하는 경우를 포함한다)까지, 제8조(법 제88조에서 준용하는 경우를 포함한다) 또는 제37조제1항을 위반한 자를 신고한 경우</p>
</div>
"#;
    let rule_html = r#"
<div class="lawcon">
<p class="pty1_p4">제14조(결격) ① 「형법」 제347조, 제347조의2, 제356조 또는 제357조(제347조 및 제356조의 경우 가중처벌 포함)에 해당하는 죄</p>
<p class="pty1_p4">제51조의2(신고) ⑤ 법 제41조제1항에 따라 제4항제1호에 해당하는 경우에는 30일 이내에, 같은 항 제2호 또는 제3호에 해당하는 경우에는 변경 전에 제출한다.</p>
<p class="pty1_p4">제52조(교육) ① 법 제41조제1항(제88조제3항에 따라 준용되는 경우를 포함한다)에 따른다.</p>
<p class="pty1_p4">제82조의12(공고) ⑥ 법 제60조의5제1항에 따라 대행기관을 지정하거나 제60조의6에 따라 취소한 경우 공고한다.</p>
<p class="pty1_p4">제98조(보관) ① 영 제21조제1호의 제조업자 및 제21조제5호의 판매업자가 보관하지 않은 경우</p>
</div>
"#;
    let docs = vec![
        parse_html_doc_with_family(
            "act.html",
            "KR:act:001805:20261008",
            "act",
            "001805",
            "285339",
            "20261008",
            "식품위생법",
            "식품위생법",
            "총리령",
            act_html.as_bytes(),
        )
        .expect("act"),
        parse_html_doc_with_family(
            "dec.html",
            "KR:decree:004097:20260818",
            "decree",
            "004097",
            "288767",
            "20260818",
            "식품위생법 시행령",
            "식품위생법",
            "총리령",
            dec_html.as_bytes(),
        )
        .expect("dec"),
        parse_html_doc_with_family(
            "rule.html",
            "KR:rule:007634:20260901",
            "rule",
            "007634",
            "289161",
            "20260901",
            "식품위생법 시행규칙",
            "식품위생법",
            "총리령",
            rule_html.as_bytes(),
        )
        .expect("rule"),
    ];
    let rep = analyze(
        &Corpus {
            docs,
            gov: GovDoc {
                ef_yd: "20261002".to_string(),
                body: String::new(),
                buchik: String::new(),
            },
        },
        20261214,
        false,
    )
    .expect("analyze");
    assert!(
        rep.candidates.is_empty(),
        "expected 0 FPs on parenthetical/same-para/coord cases, got: {:?}",
        rep.candidates
    );
}

#[test]
fn orphan_delegation_title_containment_clears_substantive_rule() {
    let dec_html = r#"
<div class="lawcon">
<p class="pty1_p4">제1조의7(통합관리센터의 지정 절차) ② 지정받으려는 기관은 기후에너지환경부령으로 정하는 지정신청서를 제출하여야 한다.</p>
<p class="pty1_p4">제1조의8(통합관리센터의 지정 취소 기준 등) 세부기준은 별표와 같다.</p>
</div>
"#;
    let rule_html = r#"
<div class="lawcon">
<p class="pty1_p4">제12조의4(국가 대기질통합관리센터의 지정 절차) ① 영 제1조의8제2항에서 지정신청서란 별지 제1호서식을 말한다.</p>
</div>
"#;
    let docs = vec![
        parse_html_doc_with_family(
            "dec.html",
            "KR:decree:003302:20261210",
            "decree",
            "003302",
            "291815",
            "20261210",
            "대기환경보전법 시행령",
            "대기환경보전법",
            "기후에너지환경부령",
            dec_html.as_bytes(),
        )
        .expect("dec"),
        parse_html_doc_with_family(
            "rule.html",
            "KR:rule:007038:20261210",
            "rule",
            "007038",
            "292735",
            "20261210",
            "대기환경보전법 시행규칙",
            "대기환경보전법",
            "기후에너지환경부령",
            rule_html.as_bytes(),
        )
        .expect("rule"),
    ];
    let rep = analyze(
        &Corpus {
            docs,
            gov: GovDoc {
                ef_yd: "20261002".to_string(),
                body: "기후에너지환경부장관".to_string(),
                buchik: String::new(),
            },
        },
        20261214,
        true,
    )
    .expect("analyze");
    assert!(
        rep.candidates.iter().any(|c| c.kind == "missing_target"),
        "must still catch shifted target 영 제1조의8제2항"
    );
    assert!(
        !rep.candidates.iter().any(|c| c.kind == "orphan_delegation"),
        "title-contained implementation must not double-emit orphan_delegation: {:?}",
        rep.candidates
    );
}
