use bfscan::cites::{html_parts, norm, parse_known, scan, strip_html, Counts};
use bfscan::text::split_lines;
use std::collections::HashSet;

fn known() -> HashSet<String> {
    parse_known("# 시험용\n건축법\n소방시설 설치 및 관리에 관한 법률\n화재예방, 소방시설 설치·유지 및 안전관리에 관한 법률\n")
}

fn run(text: &str, all: bool) -> (String, Counts, HashSet<String>) {
    let mut u = HashSet::new();
    let (rows, n) = scan(&split_lines(text), None, &known(), None, all, &mut u);
    (rows, n, u)
}

#[test]
fn known_names_are_silent_unknown_names_are_reported() {
    let (rows, n, u) = run(
        "제1조(목적) 이 영은 「건축법」에서 위임된 사항을 정한다.\n제2조(정의) 「문화재보호법」에 따른 지정문화재\n",
        false,
    );
    assert_eq!(
        n,
        Counts {
            spans: 2,
            skipped: 0,
            known: 1,
            unknown: 1,
            unknown_body: 1,
            unknown_body_unmarked: 1
        }
    );
    assert_eq!(u.len(), 1);
    assert_eq!(
        rows,
        "{\"line\":2,\"article\":\"제2조\",\"name\":\"문화재보호법\",\"status\":\"unknown\"}\n"
    );
}

#[test]
fn middle_dot_and_spacing_variants_match() {
    // U+318D in the text, U+00B7 in the list; spacing differs too.
    let (rows, n, _) = run(
        "「화재예방, 소방시설 설치ㆍ유지 및 안전관리에 관한  법률」",
        false,
    );
    assert_eq!(n.known, 1);
    assert!(rows.is_empty());
    assert_eq!(norm("설치ㆍ유지"), norm("설치·유지"));
}

#[test]
fn non_statute_spans_are_skipped_and_all_lists_known() {
    let (rows, n, _) = run("「주택」 및 「건축법」, 「화재안전기준」", true);
    assert_eq!(n.spans, 3);
    assert_eq!(n.skipped, 2);
    assert_eq!(n.known, 1);
    assert!(rows.contains("\"status\":\"known\""));
}

#[test]
fn wrapped_name_reports_first_line_and_article_with_branch_number() {
    let (rows, _, _) = run(
        "제27조의2(공개 공지) 「매장문화재 보호 및\n 조사에 관한 법률」 제14조",
        false,
    );
    assert!(rows.contains("\"line\":1"));
    assert!(rows.contains("\"article\":\"제27조의2\""));
    assert!(rows.contains("매장문화재보호및조사에관한법률"));
}

#[test]
fn unclosed_or_overlong_span_is_not_a_citation() {
    let long = "가".repeat(80);
    let (_, n, _) = run(&format!("「{long}법」 그리고 「건축법"), false);
    assert_eq!(n.spans, 0);
}

#[test]
fn html_is_stripped_per_line_and_script_is_ignored() {
    let page = "<html><script>var s = \"「가짜법」\";\n</script>\n<p><label> 제1조(목적) </label> 이 영은 <a onclick=\"x('1')\">「건축법」</a>에서&nbsp;위임된\n<a>「없는법률」</a></p>\n";
    let lines = strip_html(page);
    assert_eq!(lines.len(), 4);
    let mut u = HashSet::new();
    let (rows, n) = scan(&lines, None, &known(), None, false, &mut u);
    assert_eq!(n.spans, 2);
    assert_eq!(n.known, 1);
    assert_eq!(
        rows,
        "{\"line\":4,\"article\":\"제1조\",\"name\":\"없는법률\",\"status\":\"unknown\"}\n"
    );
}

#[test]
fn page_parts_split_body_from_supplementary_provisions() {
    let page = "<!-- 조문정보 -->\n<p>제2조(정의) 「없는법」</p>\n<!-- 조문정보 -->\n<!-- 부칙 영역 끝 -->\n<p>제1조(시행일) 「없는법」</p>\n<!-- 부칙 영역 끝 -->\n<!-- 별표 서식 시작 -->\n<p>「없는법」</p>\n";
    let parts = html_parts(page);
    assert_eq!(
        parts,
        [
            "머리",
            "본문",
            "본문",
            "부칙",
            "부칙",
            "부칙",
            "부칙",
            "별표서식"
        ]
    );
    let mut u = HashSet::new();
    let (rows, n) = scan(
        &strip_html(page),
        Some(&parts),
        &known(),
        None,
        false,
        &mut u,
    );
    assert_eq!(n.unknown, 3);
    assert_eq!(n.unknown_body, 1);
    assert!(rows.starts_with("{\"line\":2,\"part\":\"본문\",\"article\":\"제2조\""));
    assert!(rows.contains("{\"line\":5,\"part\":\"부칙\",\"article\":\"제1조\""));
    assert_eq!(u.len(), 1);
}

#[test]
fn former_and_numbered_citations_carry_an_old_marker() {
    let (rows, n, _) = run(
        "종전의 「도시계획법」 및 법률 제3259호 「없는 특별조치법」, 제3조 「다른없는법」",
        false,
    );
    assert_eq!(n.unknown_body, 3);
    assert_eq!(n.unknown_body_unmarked, 1);
    let lines: Vec<&str> = rows.lines().collect();
    assert!(lines[0].ends_with(",\"old_marker\":\"종전의\",\"status\":\"unknown\"}"));
    assert!(lines[1].contains("\"old_marker\":\"법령번호\""));
    assert!(!lines[2].contains("old_marker"));
}

#[test]
fn coordinated_former_list_propagates_old_marker() {
    let (rows, n, _) = run(
        "부칙 제19조에 따라 종전의 「국토이용관리법」, 「도시계획법」 또는 「건축법」의 규정을 적용받는 공장",
        false,
    );
    assert_eq!(n.unknown_body, 2);
    assert_eq!(n.unknown_body_unmarked, 0);
    let lines: Vec<&str> = rows.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("\"old_marker\":\"종전의\""));
    assert!(lines[1].contains("\"old_marker\":\"종전의\""));
}

#[test]
fn retrospective_existing_building_article_carries_old_marker() {
    let (rows, n, _) = run(
        "제3조(기존건축물에 대한 특례)\n3. 「공유토지분할에 관한 특례법」에 의하여 분할된 경우\n제4조(일반) 「수질환경보전법」\n",
        false,
    );
    assert_eq!(n.unknown_body, 2);
    assert_eq!(n.unknown_body_unmarked, 1);
    let lines: Vec<&str> = rows.lines().collect();
    assert!(lines[0].contains("\"old_marker\":\"기존특례\""));
    assert!(!lines[1].contains("old_marker"));
}
