use oshscan::detect::{
    agency_status, agency_tokens, gov_tokens, malformed_refs, number_words, stale_dates,
    strip_revision_tags,
};
use oshscan::html::{extract_byeolpyo_list, html_to_clean_lines, parse_html_doc};
use oshscan::id::{circled_para_num, format_node_id, is_valid_sha256, validate_node_id};
use oshscan::json;
use oshscan::sha256::sha256_hex;
use oshscan::{analyze, render_candidates_csv, render_candidates_jsonl, Corpus, GovDoc};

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
    let csv = render_candidates_csv(&report.candidates);
    assert!(!csv.contains('\r'));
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
