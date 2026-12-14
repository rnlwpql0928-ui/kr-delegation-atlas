use bfscan::items::{parse_items, Item, Section};
use bfscan::names::{parse_tsv, scan_text};
use bfscan::quotes::{check, AnnexDoc};
use bfscan::scan::{parse_numeral, scan_refs, scan_ths, Cmp, RefKind, RefOut};
use bfscan::text::split_lines;

fn load(name: &str) -> Vec<String> {
    let p = format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR"));
    split_lines(&std::fs::read_to_string(p).expect("testdata readable"))
}

fn numbered(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .filter(|i| i.ord.is_some())
        .map(|i| i.path.clone())
        .collect()
}

fn level1(items: &[Item], section: Section) -> Vec<String> {
    items
        .iter()
        .filter(|i| i.level == 1 && i.section == section)
        .map(|i| i.path.clone())
        .collect()
}

fn item<'a>(items: &'a [Item], path: &str) -> &'a Item {
    items.iter().find(|i| i.path == path).expect("item exists")
}

fn refs_in<'a>(items: &[Item], refs: &'a [RefOut], path: &str) -> Vec<&'a RefOut> {
    refs.iter().filter(|r| items[r.item].path == path).collect()
}

#[test]
fn korean_numerals() {
    let cases = [
        ("3천", "3000"),
        ("1천5백", "1500"),
        ("2천5백", "2500"),
        ("9천", "9000"),
        ("1만", "10000"),
        ("1,000", "1000"),
        ("1.8", "1.8"),
        ("300", "300"),
        ("1천만", "10000000"),
    ];
    for (input, want) in cases {
        assert_eq!(parse_numeral(input).as_deref(), Some(want), "{input}");
    }
    assert_eq!(parse_numeral("1, 2"), None);
    assert_eq!(parse_numeral("1,0000"), None);
    assert_eq!(parse_numeral("천"), None);
}

#[test]
fn wrapped_continuation_does_not_open_items() {
    let src = "1. 소화설비\n 가. 소화기구는 다음과 같다. 다만,\n   1)에 해당하지 않는 것은 제외한다\n   1) 연면적 33㎡ 이상인 것. 다만, 일부는\n   나.\n   2) 1)에 해당하지 않는 시설로서\n    3)에 해당하지 않는 것\n 나. 옥내소화전\n";
    let lines = split_lines(src);
    let items = parse_items(&lines);
    assert_eq!(
        numbered(&items),
        ["1", "1.가", "1.가.1)", "1.가.2)", "1.나"]
    );
    let ga = item(&items, "1.가");
    assert_eq!((ga.line_start, ga.line_end), (2, 3));
    let one = item(&items, "1.가.1)");
    assert_eq!((one.line_start, one.line_end), (4, 5));
    let two = item(&items, "1.가.2)");
    assert_eq!((two.line_start, two.line_end), (6, 7));
    assert_eq!(two.cell.as_deref(), Some("1.1.2"));

    let refs = scan_refs(&lines, &items);
    let r = refs_in(&items, &refs, "1.가.2)");
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].target.as_deref(), Some("1.가.1)"));
    assert!(r[0].resolved);
    assert_eq!(r[1].target.as_deref(), Some("1.가.3)"));
    assert_eq!(r[1].flag, Some("dangling"));
}

#[test]
fn branch_items_follow_their_base() {
    let lines = split_lines("1. 가\n2. 나\n2의2. 다\n2의4. 라\n3. 마\n");
    let items = parse_items(&lines);
    assert_eq!(level1(&items, Section::Main), ["1", "2", "2의2", "3"]);
    let cells: Vec<_> = items.iter().filter_map(|i| i.cell.clone()).collect();
    assert_eq!(cells, ["1", "2", "2_2", "3"]);
}

#[test]
fn interior_branch_included_and_trailing_branch_flagged() {
    let src = "1. 가\n2. 나\n2의2. 다\n3. 라\n4. 제1호부터 제3호까지의 시설, 제1호부터 제2호까지의 시설 및 제9호에 따른 시설\n";
    let lines = split_lines(src);
    let items = parse_items(&lines);
    let refs = scan_refs(&lines, &items);
    let r = refs_in(&items, &refs, "4");
    assert_eq!(r.len(), 3);
    assert_eq!(r[0].kind, RefKind::Range);
    assert_eq!(r[0].from.as_deref(), Some("1"));
    assert_eq!(r[0].to.as_deref(), Some("3"));
    assert_eq!(r[0].members, ["1", "2", "2의2", "3"]);
    assert!(r[0].skipped.is_empty());
    assert_eq!(r[0].flag, None);
    assert!(r[0].resolved);

    assert_eq!(r[1].kind, RefKind::Range);
    assert_eq!(r[1].from.as_deref(), Some("1"));
    assert_eq!(r[1].to.as_deref(), Some("2"));
    assert_eq!(r[1].members, ["1", "2"]);
    assert_eq!(r[1].skipped, ["2의2"]);
    assert_eq!(r[1].flag, Some("range_skips_branch"));
    assert!(r[1].resolved);

    assert_eq!(r[2].kind, RefKind::Internal);
    assert_eq!(r[2].flag, Some("dangling"));
}

#[test]
fn real_bp1_and_bp2_note_refs_resolve_without_false_flags() {
    let bp1_lines = load("bld_decree_bp1.txt");
    let bp1_items = parse_items(&bp1_lines);
    let bp1_refs = scan_refs(&bp1_lines, &bp1_items);
    let bp1_flagged: Vec<_> = bp1_refs.iter().filter(|r| r.flag.is_some()).collect();
    assert!(
        bp1_flagged.is_empty(),
        "unexpected bp1 flags: {bp1_flagged:?}"
    );

    let bp2_lines = load("fire_decree_bp2.txt");
    let bp2_items = parse_items(&bp2_lines);
    let bp2_refs = scan_refs(&bp2_lines, &bp2_items);
    let bp2_note_flagged: Vec<_> = bp2_refs
        .iter()
        .filter(|r| bp2_items[r.item].section == Section::Notes && r.flag.is_some())
        .collect();
    assert!(
        bp2_note_flagged.is_empty(),
        "unexpected bp2 note flags: {bp2_note_flagged:?}"
    );
    // Main-body 30.가 (`제1호부터 제27호까지`) sits directly before trailing branch `27의2`.
    let bp2_main_flagged: Vec<_> = bp2_refs
        .iter()
        .filter(|r| bp2_items[r.item].section == Section::Main && r.flag.is_some())
        .collect();
    assert_eq!(bp2_main_flagged.len(), 1);
    assert_eq!(bp2_main_flagged[0].skipped, ["27의2"]);
}

#[test]
fn bare_ho_in_notes_with_both_targets_is_ambiguous() {
    let src = "1. 가\n2. 나\n비고\n1. 첫째\n2. 제1호에 따른 것과 비고 제1호에 따른 것\n";
    let lines = split_lines(src);
    let items = parse_items(&lines);
    let refs = scan_refs(&lines, &items);
    let r = refs_in(&items, &refs, "비고.2");
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].flag, Some("ambiguous_section"));
    assert!(!r[0].resolved);
    assert_eq!(r[1].target.as_deref(), Some("비고.1"));
    assert!(r[1].resolved);
}

#[test]
fn bp4_top_level_and_notes() {
    let items = parse_items(&load("fire_decree_bp4.txt"));
    assert_eq!(level1(&items, Section::Main), ["1", "2", "3", "4", "5"]);
    assert_eq!(
        level1(&items, Section::Notes),
        ["비고.1", "비고.2", "비고.3"]
    );
    assert!(items
        .iter()
        .filter(|i| i.section == Section::Notes)
        .all(|i| i.cell.is_none()));
}

#[test]
fn bp2_level1_includes_27_2() {
    let items = parse_items(&load("fire_decree_bp2.txt"));
    let mut want: Vec<String> = (1..=27).map(|n| n.to_string()).collect();
    want.push("27의2".to_string());
    want.extend((28..=30).map(|n| n.to_string()));
    assert_eq!(level1(&items, Section::Main), want);
    assert_eq!(item(&items, "27의2").cell.as_deref(), Some("27_2"));
}

#[test]
fn bp1_level1_includes_23_2() {
    let items = parse_items(&load("bld_decree_bp1.txt"));
    let mut want: Vec<String> = (1..=23).map(|n| n.to_string()).collect();
    want.push("23의2".to_string());
    want.extend((24..=29).map(|n| n.to_string()));
    assert_eq!(level1(&items, Section::Main), want);
}

#[test]
fn every_nonblank_line_belongs_to_exactly_one_item() {
    for f in [
        "bld_decree_bp1.txt",
        "fire_decree_bp2.txt",
        "fire_decree_bp4.txt",
        "fire_decree_bp5.txt",
        "fire_decree_bp7.txt",
    ] {
        let lines = load(f);
        let items = parse_items(&lines);
        let mut owner = vec![0usize; lines.len() + 1];
        for it in items.iter().filter(|i| !i.is_empty()) {
            for o in owner.iter_mut().take(it.line_end + 1).skip(it.line_start) {
                *o += 1;
            }
        }
        for (i, l) in lines.iter().enumerate() {
            let want = usize::from(!l.trim().is_empty());
            if want == 1 {
                assert_eq!(owner[i + 1], 1, "{f}:{}", i + 1);
            } else {
                assert!(owner[i + 1] <= 1, "{f}:{}", i + 1);
            }
        }
    }
}

#[test]
fn bp4_threshold_1500_ge() {
    let lines = load("fire_decree_bp4.txt");
    let items = parse_items(&lines);
    let ths = scan_ths(&lines, &items);
    assert!(ths.iter().any(|t| items[t.item].path == "1.다.2)가)"
        && t.value == "1500"
        && t.unit == "㎡"
        && t.cmp == Some(Cmp::Ge)));
    // wrapped unit: 1천 배 이상 → 1000 배 ge inside 1.라.9)가)
    assert!(ths.iter().any(|t| items[t.item].path == "1.라.9)가)"
        && t.value == "1000"
        && t.unit == "배"
        && t.cmp == Some(Cmp::Ge)));
}

#[test]
fn bp4_ranges_inside_1_ra_1_na() {
    let lines = load("fire_decree_bp4.txt");
    let items = parse_items(&lines);
    let refs = scan_refs(&lines, &items);
    let r: Vec<_> = refs_in(&items, &refs, "1.라.1)나)")
        .into_iter()
        .filter(|r| r.kind == RefKind::Range)
        .collect();
    assert_eq!(r.len(), 2);
    assert_eq!(
        r[0].members,
        ["1.라.2)", "1.라.3)", "1.라.4)", "1.라.5)", "1.라.6)"]
    );
    assert_eq!(
        r[1].members,
        ["1.라.9)", "1.라.10)", "1.라.11)", "1.라.12)"]
    );
    assert!(r.iter().all(|x| x.resolved && x.flag.is_none()));
}

#[test]
fn bp4_composite_ref_resolves_through_referenced_parent() {
    let lines = load("fire_decree_bp4.txt");
    let items = parse_items(&lines);
    let refs = scan_refs(&lines, &items);
    let r = refs_in(&items, &refs, "1.라.10)마)");
    assert!(r
        .iter()
        .any(|x| x.target.as_deref() == Some("1.라.9)가)") && x.resolved));
}

#[test]
fn bp4_notes_1_annex_ref_is_external() {
    let lines = load("fire_decree_bp4.txt");
    let items = parse_items(&lines);
    let refs = scan_refs(&lines, &items);
    let r = refs_in(&items, &refs, "비고.1");
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].kind, RefKind::External);
    assert_eq!(r[0].raw, "별표2제1호부터제27호까지");
    assert!(!r[0].resolved);
    assert!(r[0].members.is_empty());
}

const QDOC: &str = "1. 공연장\n 가. 같은 건축물에 해당 용도로 쓰는 바닥면적의 합계가 500㎡ 미\n   만인 것\n 나. 그 밖의 것\n";

#[test]
fn quotes_fragments_pass_and_fail() {
    let docs = vec![AnnexDoc::new("별표9", QDOC)];
    let lean = "def a : R := ⟨\"별표9 1.가\", X, A .lt 500, \"같은 건축물에 … 바닥면적의 합계가 500㎡ 미만인 것\"⟩\n\
                def b : R := ⟨\"별표9 1.나\", X, A .ge 300, \"없는 글귀\"⟩\n\
                def c : R := ⟨\"별표9 1.나\", X, .not (A .lt 500), \"그 밖의 것\"⟩\n\
                def d : R := ⟨\"별표9 1.가\", X, .tt, \"공연장\"⟩\n\
                -- ⟨\"별표9 9.가\", only in a comment⟩\n";
    let (out, c) = check(lean, &docs);
    assert_eq!((c.tuples, c.quote_ok, c.quote_fail, c.errors), (4, 3, 1, 0));
    assert_eq!(
        (
            c.numbers_found,
            c.numbers_inherited,
            c.numbers_missing,
            c.numbers_derived
        ),
        (1, 0, 1, 1)
    );
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 5);
    assert!(lines[0].contains("\"quote_ok\":true") && lines[0].contains("\"status\":\"found\""));
    assert!(lines[1].contains("\"missing_fragments\":[\"없는글귀\"]"));
    assert!(lines[1].contains("\"status\":\"missing\""));
    assert!(lines[2].contains("\"status\":\"derived\""));
    assert!(lines[3].contains("\"matched_in\":[\"1\"]"));
    assert!(lines[4].starts_with("{\"summary\":true"));
}

#[test]
fn malformed_lean_tuple_is_an_error_line() {
    let docs = vec![AnnexDoc::new("별표9", QDOC)];
    let lean = "def a := ⟨\"별표9 1.가\", X, A .lt 500, \"바닥면적\"\n\
                def b := ⟨\"별표9 1.나\", X, .tt, \"그 밖의 것\"⟩\n\
                def z := ⟨\"별표9 1.가\", X, A .lt 5, \"끝나지 않는";
    let (out, c) = check(lean, &docs);
    assert_eq!(c.errors, 2);
    assert_eq!(c.tuples, 1);
    let errs: Vec<&str> = out
        .lines()
        .filter(|l| l.contains("\"error\":\"unclosed_tuple\""))
        .collect();
    assert_eq!(errs.len(), 2);
    assert!(errs[0].contains("\"file_line\":1"));
}

#[test]
fn names_stale_valid_then_and_dot_variants() {
    let tsv = std::fs::read_to_string(format!(
        "{}/testdata/renames.tsv",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("renames.tsv readable");
    let renames = parse_tsv(&tsv).expect("valid tsv");
    assert_eq!(renames.len(), 3);
    let text = "가. 「화재예방, 소방시설 설치\u{00B7}유지 및 안전관리에 관한 법률」에 따른\n\
                나. 「화재예방, 소방시설 설치\u{318D}유지 및 안전관리에\n 관한 법률」\n\
                다. 「문화재보호법」 제2조\n";
    let out = scan_text(text, &renames, "20230101", None);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].contains("\"line\":1") && lines[0].contains("\"flag\":\"stale\""));
    assert!(lines[1].contains("\"line\":2") && lines[1].contains("\"flag\":\"stale\""));
    assert!(lines[2].contains("\"line\":4") && lines[2].contains("\"flag\":\"valid_then\""));
    assert!(lines[2].contains("\"new_names\":[\"문화유산의 보존 및 활용에 관한 법률\",\"자연유산의 보존 및 활용에 관한 법률\"]"));
    assert!(parse_tsv("only one column\n").is_err());
}

#[test]
fn quotes_inherits_parent_header_threshold() {
    let doc = "1. 바닥면적의 합계가 600㎡ 이상인 시설\n 가. 정신의료기관\n";
    let docs = vec![AnnexDoc::new("별표9", doc)];
    let lean = "def a : R := ⟨\"별표9 1.가\", X, A .ge 600, \"정신의료기관\"⟩\n";
    let (out, c) = check(lean, &docs);
    assert_eq!(
        (c.numbers_found, c.numbers_inherited, c.numbers_missing),
        (0, 1, 0)
    );
    assert!(out.contains("\"status\":\"inherited\""));
    assert!(out.contains("\"in_ancestor\":\"1\""));
}

#[test]
fn organs_catches_r12_missing_term_and_clears_on_amended() {
    let tsv = std::fs::read_to_string(format!(
        "{}/testdata/organ_rules.tsv",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("organ_rules.tsv readable");
    let rules = bfscan::organs::parse_rules(&tsv).expect("valid organ rules");
    let old = "3. 그 밖에 소방기술과 관련하여 특별시장ㆍ광역시장ㆍ특별자치시장ㆍ도지사 또는 특별자치도지사(이하 “시ㆍ도지사”라 한다)";
    let new = "3. 그 밖에 소방기술과 관련하여 특별시장ㆍ통합특별시장ㆍ광역시장ㆍ특별자치시장ㆍ도지사 또는 특별자치도지사(이하 “시ㆍ도지사”라 한다)";
    let at_fix = bfscan::organs::scan_text(old, &rules, "20260701", None);
    let before = bfscan::organs::scan_text(old, &rules, "20260630", None);
    let fixed = bfscan::organs::scan_text(new, &rules, "20260701", None);
    assert!(at_fix.contains("\"flag\":\"stale\"") && at_fix.contains("통합특별시장"));
    assert!(before.contains("\"flag\":\"valid_then\""));
    assert!(fixed.is_empty());
    assert!(bfscan::organs::parse_rules("bad\trow\n").is_err());
}

#[test]
fn dates_catches_r13_expired_date_and_skips_historical_qualifiers() {
    let old = "2. 제8조에 따른 내진설계기준에 맞게 설치해야 하는 소방시설: 2022년 12월 1일";
    let at_fix = bfscan::dates::scan_text(old, "20230307", None);
    let before = bfscan::dates::scan_text(old, "20221130", None);
    let fixed = bfscan::dates::scan_text("", "20230307", None);
    assert!(at_fix.contains("\"date\":\"20221201\"") && at_fix.contains("\"flag\":\"expired\""));
    assert!(before.contains("\"flag\":\"valid_then\""));
    assert!(fixed.is_empty());

    // Historical grandfathered date (`전에`) and revision tags must NOT be flagged.
    let hist = "가축사육시설(2015년 4월 27일 전에 건축되거나 설치된 가축사육시설로 한정한다) <개정 2022년 12월 1일>";
    assert!(bfscan::dates::scan_text(hist, "20261213", None).is_empty());
}
