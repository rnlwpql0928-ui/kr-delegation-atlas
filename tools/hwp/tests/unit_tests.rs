//! Unit tests for HWP5 control decoding, Korean numeric parsing, ID boundary checks, and deleted tables.

use lawpro_hwp::hwp5::decode_para_text;
use lawpro_hwp::ids::{validate_doc_id, validate_node_id, validate_path};
use lawpro_hwp::model::{CellStatus, HwpFormat, ManifestEntry, RawCell, RawDocument, RawTable};
use lawpro_hwp::table::{normalize_document, sha256_hex};

#[test]
fn hwp5_para_text_skips_extended_and_inline_controls_cleanly() {
    let mut payload = Vec::new();
    // '매' (0xB9E4), inline tab control 9 + 14 ignored bytes, '매' (0xB9E4), extended ctrl 11 + 14 ignored bytes, '원' (0xC6D0)
    payload.extend_from_slice(&0xB9E4u16.to_le_bytes());
    payload.extend_from_slice(&9u16.to_le_bytes());
    payload.extend_from_slice(&[0xAAu8; 14]);
    payload.extend_from_slice(&0xB9E4u16.to_le_bytes());
    payload.extend_from_slice(&11u16.to_le_bytes());
    payload.extend_from_slice(&[0xBBu8; 14]);
    payload.extend_from_slice(&0xC6D0u16.to_le_bytes());
    assert_eq!(decode_para_text(&payload), "매 매원");
}

#[test]
fn deleted_byeolpyo_emits_explicit_review_not_empty_pass() {
    let raw = RawDocument {
        format: HwpFormat::Hwp5,
        paragraphs: vec!["[별표 1] <삭제 2023. 4. 17.>".into()],
        tables: Vec::new(),
    };
    let bytes = b"synthetic-sejong-deleted";
    let entry = ManifestEntry {
        doc_id: "KR:ordin:5690000:2118624:20230417".into(),
        annex_path: "byeolpyo-1".into(),
        title: "세종특별자치시 주택의 중개보수 등에 관한 조례 별표 1".into(),
        domain: "municipal_brokerage".into(),
        source_path: "upstream/ordin_byl/1802169/byl1_152267095.hwp".into(),
        expected_sha256: Some(sha256_hex(bytes)),
    };
    let (cells, sum) = normalize_document(&entry, bytes, &raw).expect("normalize deleted");
    assert_eq!(cells.len(), 1);
    assert_eq!(sum.review_count, 1);
    assert_eq!(sum.parsed_count, 0);
    assert_eq!(cells[0].status, CellStatus::Review);
    assert_eq!(
        cells[0].status_reason.as_deref(),
        Some("deleted_byeolpyo_no_table")
    );
    assert!(!cells[0].human_checked);
    assert!(!cells[0].model_reviewed);
}

#[test]
fn merged_data_cell_and_nested_table_flagged_for_review() {
    let raw = RawDocument {
        format: HwpFormat::Hwpx,
        paragraphs: Vec::new(),
        tables: vec![RawTable {
            table_idx: 0,
            nrows: 3,
            ncols: 3,
            cells: vec![
                RawCell {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "구분".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 0,
                    col: 1,
                    row_span: 1,
                    col_span: 2,
                    text: "요금".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 1,
                    col: 0,
                    row_span: 2,
                    col_span: 1,
                    text: "1급지".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 1,
                    col: 1,
                    row_span: 1,
                    col_span: 2,
                    text: "500원".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 2,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "복합표".into(),
                    has_nested_table: true,
                },
                RawCell {
                    row: 2,
                    col: 2,
                    row_span: 1,
                    col_span: 1,
                    text: "200㎏".into(),
                    has_nested_table: false,
                },
            ],
        }],
    };
    let bytes = b"synthetic-merged";
    let entry = ManifestEntry {
        doc_id: "KR:decree:009707:20260701".into(),
        annex_path: "byeolpyo-1".into(),
        title: "위험물 별표 1 테스트".into(),
        domain: "ministerial_danger_qty".into(),
        source_path: "synthetic/merged.hwpx".into(),
        expected_sha256: None,
    };
    let (cells, sum) = normalize_document(&entry, bytes, &raw).expect("normalize merged");
    assert_eq!(sum.merged_header_count, 2);
    assert_eq!(sum.review_count, 2);
    assert_eq!(sum.unparsed_count, 0);
    let qty = cells
        .iter()
        .find(|c| c.row == 2 && c.col == 2)
        .expect("qty cell");
    let pv = qty.parsed_value.as_ref().expect("200kg parsed");
    assert_eq!((pv.num, pv.den, pv.unit.as_str()), (200, 1, "kg"));
}

#[test]
fn overlapping_grid_cells_fail_closed_to_unparsed() {
    let raw = RawDocument {
        format: HwpFormat::Hwp5,
        paragraphs: Vec::new(),
        tables: vec![RawTable {
            table_idx: 0,
            nrows: 2,
            ncols: 2,
            cells: vec![
                RawCell {
                    row: 0,
                    col: 0,
                    row_span: 2,
                    col_span: 1,
                    text: "A".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 1,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "OVERLAP".into(),
                    has_nested_table: false,
                },
            ],
        }],
    };
    let entry = ManifestEntry {
        doc_id: "KR:rule:007292:20260828".into(),
        annex_path: "byeolpyo-1".into(),
        title: "겹침 대조".into(),
        domain: "ministerial_brokerage".into(),
        source_path: "synthetic/overlap.hwp".into(),
        expected_sha256: None,
    };
    let (cells, sum) = normalize_document(&entry, b"x", &raw).expect("norm");
    assert_eq!(sum.unparsed_count, 1);
    let bad = cells.iter().find(|c| c.raw_text == "OVERLAP").expect("bad");
    assert_eq!(bad.status, CellStatus::Unparsed);
    assert_eq!(bad.status_reason.as_deref(), Some("cell_grid_overlap"));
}

#[test]
fn spec_id_validation_covers_all_kinds_and_rejects_malformed() {
    assert!(validate_doc_id("KR:act:001814:20260828").is_ok());
    assert!(validate_doc_id("KR:decree:009707:20260701").is_ok());
    assert!(validate_doc_id("KR:rule:007364:20261208").is_ok());
    assert!(validate_doc_id("KR:admrule:2002630:20260701").is_ok());
    assert!(validate_doc_id("KR:ordin:3040000:2145180:20260227").is_ok());
    assert!(validate_doc_id("KR:ordin:0000000:2145180:20260227").is_err());
    assert!(validate_doc_id("KR:act:00181:20260828").is_err());
    assert!(validate_path("byeolpyo-1").is_ok());
    assert!(validate_path("byeolpyo-1_2/2.1.3").is_ok());
    assert!(validate_path("seosik-4").is_ok());
    assert!(validate_path("buchik-1579-1-2").is_ok());
    assert!(validate_path("reason").is_ok());
    assert!(validate_path("byeolpyo-1/row_2_col_3").is_err());
    assert!(validate_node_id("KR:ordin:6110000:2000188:20221230#byeolpyo-1").is_ok());
    assert!(validate_node_id("KR:ordin:6110000:2000188:20221230#1-2-3-4-5").is_err());
}

#[test]
fn seoul_lease_parenthetical_and_multi_byeolpyo_doc_id_regression() {
    use lawpro_hwp::lean_gen::generate_hwp_tables_lean;
    use lawpro_hwp::model::{ParsedValue, TableCellRecord};

    let make_rec = |doc: &str,
                    node: &str,
                    dom: &str,
                    r: u16,
                    c: u16,
                    hrow: &str,
                    txt: &str,
                    pv: Option<ParsedValue>| TableCellRecord {
        doc_id: doc.into(),
        node_id: node.into(),
        title: "t".into(),
        domain: dom.into(),
        source_path: "p".into(),
        source_sha256: "a".repeat(64),
        format: HwpFormat::Hwp5,
        table_idx: 0,
        nrows: 10,
        ncols: 4,
        row: r,
        col: c,
        row_span: 1,
        col_span: 1,
        header_col: "상한요율".into(),
        header_row: hrow.into(),
        merged_from: None,
        raw_text: txt.into(),
        quote_sha256: "b".repeat(64),
        parsed_value: pv,
        status: CellStatus::Parsed,
        status_reason: None,
        human_checked: false,
        model_reviewed: false,
    };

    let recs = vec![
        // Ministerial byeolpyo-1 row 3 + byeolpyo-2 row 3 sharing the SAME doc_id
        make_rec(
            "KR:rule:007292:20260828",
            "KR:rule:007292:20260828#byeolpyo-1",
            "ministerial_brokerage",
            3,
            1,
            "매매ㆍ교환",
            "5천만원 미만",
            None,
        ),
        make_rec(
            "KR:rule:007292:20260828",
            "KR:rule:007292:20260828#byeolpyo-1",
            "ministerial_brokerage",
            3,
            2,
            "매매ㆍ교환",
            "1천분의 6",
            Some(ParsedValue {
                num: 6,
                den: 1000,
                unit: "ratio".into(),
                kind: "korean_fraction".into(),
            }),
        ),
        make_rec(
            "KR:rule:007292:20260828",
            "KR:rule:007292:20260828#byeolpyo-2",
            "ministerial_officetel",
            3,
            1,
            "2. 임대차 등",
            "1천분의 4",
            Some(ParsedValue {
                num: 4,
                den: 1000,
                unit: "ratio".into(),
                kind: "korean_fraction".into(),
            }),
        ),
        // Seoul ordinance lease row mentioning "(매매ㆍ교환 이외의 거래)" MUST classify txKind = 2
        make_rec(
            "KR:ordin:6110000:2000188:20221230",
            "KR:ordin:6110000:2000188:20221230#byeolpyo-1",
            "municipal_brokerage",
            7,
            1,
            "임대차 등 (매매ㆍ교환 이외의 거래)",
            "5천만원 미만",
            None,
        ),
        make_rec(
            "KR:ordin:6110000:2000188:20221230",
            "KR:ordin:6110000:2000188:20221230#byeolpyo-1",
            "municipal_brokerage",
            7,
            2,
            "임대차 등 (매매ㆍ교환 이외의 거래)",
            "1천분의 5",
            Some(ParsedValue {
                num: 5,
                den: 1000,
                unit: "ratio".into(),
                kind: "korean_fraction".into(),
            }),
        ),
    ];

    let lean = generate_hwp_tables_lean(&recs).expect("lean generated");
    assert!(lean.contains("ministerial_brokerage_cells=1"));
    assert!(lean.contains("txKind := 2, tier := 1, isCap := false, row := 7"));
}

#[test]
fn banner_unit_won_parses_bare_parking_fee_numbers() {
    let raw = RawDocument {
        format: HwpFormat::Hwp5,
        paragraphs: Vec::new(),
        tables: vec![RawTable {
            table_idx: 0,
            nrows: 3,
            ncols: 3,
            cells: vec![
                RawCell {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 3,
                    text: "공영주차장 주차요금표 (단위 : 원-1구획당)".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 1,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "구분".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 1,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "5분당".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 1,
                    col: 2,
                    row_span: 1,
                    col_span: 1,
                    text: "월정기권".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 2,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "1급지".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 2,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "500".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 2,
                    col: 2,
                    row_span: 1,
                    col_span: 1,
                    text: "250,000".into(),
                    has_nested_table: false,
                },
            ],
        }],
    };
    let entry = ManifestEntry {
        doc_id: "KR:ordin:6110000:2000351:20261001".into(),
        annex_path: "byeolpyo-1".into(),
        title: "서울 주차요금표".into(),
        domain: "municipal_parking_fee".into(),
        source_path: "synthetic/parking.hwp".into(),
        expected_sha256: None,
    };
    let (cells, sum) = normalize_document(&entry, b"p", &raw).expect("norm");
    assert_eq!(sum.numeric_values_count, 2);
    assert_eq!(sum.review_count, 0);
    let c1 = cells.iter().find(|c| c.row == 2 && c.col == 1).expect("c1");
    assert_eq!(c1.parsed_value.as_ref().map(|v| v.num), Some(500));
    let c2 = cells.iter().find(|c| c.row == 2 && c.col == 2).expect("c2");
    assert_eq!(c2.parsed_value.as_ref().map(|v| v.num), Some(250_000));
}

#[test]
fn w2_ad_01_korean_fraction_full_denominator_not_suffix_truncated() {
    let raw = RawDocument {
        format: HwpFormat::Hwp5,
        paragraphs: Vec::new(),
        tables: vec![RawTable {
            table_idx: 0,
            nrows: 5,
            ncols: 2,
            cells: vec![
                RawCell {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "구분".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 0,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "상한요율".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 1,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "A".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 1,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "2100분의 1".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 2,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "B".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 2,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "1,000분의 1".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 3,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "C".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 3,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "1천분의 1".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 4,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "D".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 4,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "21,000분의 3".into(),
                    has_nested_table: false,
                },
            ],
        }],
    };
    let entry = ManifestEntry {
        doc_id: "KR:rule:007292:20260828".into(),
        annex_path: "byeolpyo-1".into(),
        title: "분모 대조".into(),
        domain: "ministerial_brokerage".into(),
        source_path: "synthetic/frac.hwp".into(),
        expected_sha256: None,
    };
    let (cells, _) = normalize_document(&entry, b"f", &raw).expect("norm");
    let get = |r: u16| {
        cells
            .iter()
            .find(|c| c.row == r && c.col == 1)
            .and_then(|c| c.parsed_value.as_ref())
            .map(|v| (v.num, v.den))
    };
    assert_eq!(get(1), Some((1, 2100)));
    assert_eq!(get(2), Some((1, 1000)));
    assert_eq!(get(3), Some((1, 1000)));
    assert_eq!(get(4), Some((3, 21000)));
}

#[test]
fn w2_ad_02_banner_currency_scale_multiplies_or_reviews() {
    let run_case = |banner: &str, cell_txt: &str| {
        let raw = RawDocument {
            format: HwpFormat::Hwp5,
            paragraphs: Vec::new(),
            tables: vec![RawTable {
                table_idx: 0,
                nrows: 3,
                ncols: 2,
                cells: vec![
                    RawCell {
                        row: 0,
                        col: 0,
                        row_span: 1,
                        col_span: 2,
                        text: banner.into(),
                        has_nested_table: false,
                    },
                    RawCell {
                        row: 1,
                        col: 0,
                        row_span: 1,
                        col_span: 1,
                        text: "구분".into(),
                        has_nested_table: false,
                    },
                    RawCell {
                        row: 1,
                        col: 1,
                        row_span: 1,
                        col_span: 1,
                        text: "요금".into(),
                        has_nested_table: false,
                    },
                    RawCell {
                        row: 2,
                        col: 0,
                        row_span: 1,
                        col_span: 1,
                        text: "1급지".into(),
                        has_nested_table: false,
                    },
                    RawCell {
                        row: 2,
                        col: 1,
                        row_span: 1,
                        col_span: 1,
                        text: cell_txt.into(),
                        has_nested_table: false,
                    },
                ],
            }],
        };
        let entry = ManifestEntry {
            doc_id: "KR:ordin:6110000:2000351:20261001".into(),
            annex_path: "byeolpyo-1".into(),
            title: "배너 단위".into(),
            domain: "municipal_parking_fee".into(),
            source_path: "synthetic/unit.hwp".into(),
            expected_sha256: None,
        };
        let (cells, _) = normalize_document(&entry, b"u", &raw).expect("norm");
        cells
            .into_iter()
            .find(|c| c.row == 2 && c.col == 1)
            .expect("data cell")
    };

    let c_thousand = run_case("요금표 (단위 : 천원)", "500");
    assert_eq!(c_thousand.status, CellStatus::Parsed);
    assert_eq!(
        c_thousand.parsed_value.as_ref().map(|v| v.num),
        Some(500_000)
    );

    let c_man = run_case("요금표 (단위: 만원)", "500");
    assert_eq!(c_man.status, CellStatus::Parsed);
    assert_eq!(c_man.parsed_value.as_ref().map(|v| v.num), Some(5_000_000));

    let c_million = run_case("과태료 (단위 : 백만원)", "3");
    assert_eq!(c_million.status, CellStatus::Parsed);
    assert_eq!(
        c_million.parsed_value.as_ref().map(|v| v.num),
        Some(3_000_000)
    );

    let c_weird = run_case("요금표 (단위 : 500원)", "2");
    assert_eq!(c_weird.status, CellStatus::Review);
    assert_eq!(
        c_weird.status_reason.as_deref(),
        Some("unrecognized_table_unit_scale")
    );
    assert!(c_weird.parsed_value.is_none());
}

#[test]
fn w2_ad_03_compound_korean_currency_parsed_or_flagged_review() {
    let raw = RawDocument {
        format: HwpFormat::Hwp5,
        paragraphs: Vec::new(),
        tables: vec![RawTable {
            table_idx: 0,
            nrows: 4,
            ncols: 2,
            cells: vec![
                RawCell {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "구분".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 0,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "요금".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 1,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "A".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 1,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "1만5천원".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 2,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "B".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 2,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "1천500만원".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 3,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "C".into(),
                    has_nested_table: false,
                },
                RawCell {
                    row: 3,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "1만2만원".into(),
                    has_nested_table: false,
                },
            ],
        }],
    };
    let entry = ManifestEntry {
        doc_id: "KR:ordin:3040000:2145180:20260227".into(),
        annex_path: "byeolpyo-2".into(),
        title: "복합 통화".into(),
        domain: "municipal_parking_fee".into(),
        source_path: "synthetic/krw.hwp".into(),
        expected_sha256: None,
    };
    let (cells, _) = normalize_document(&entry, b"k", &raw).expect("norm");
    let c1 = cells.iter().find(|c| c.row == 1 && c.col == 1).expect("c1");
    assert_eq!(c1.status, CellStatus::Parsed);
    assert_eq!(
        c1.parsed_value.as_ref().map(|v| (v.num, v.den)),
        Some((15_000, 1))
    );
    let c2 = cells.iter().find(|c| c.row == 2 && c.col == 1).expect("c2");
    assert_eq!(c2.status, CellStatus::Parsed);
    assert_eq!(
        c2.parsed_value.as_ref().map(|v| (v.num, v.den)),
        Some((15_000_000, 1))
    );
    let c3 = cells.iter().find(|c| c.row == 3 && c.col == 1).expect("c3");
    assert_eq!(c3.status, CellStatus::Review);
    assert_eq!(
        c3.status_reason.as_deref(),
        Some("ambiguous_currency_expression")
    );
    assert!(c3.parsed_value.is_none());
}

#[test]
fn w2_ad_04_brokerage_numeric_tier_and_fail_closed_and_hwpx_missing_cell_addr() {
    use lawpro_hwp::hwpx::parse_hwpx;
    use lawpro_hwp::lean_gen::generate_hwp_tables_lean;
    use lawpro_hwp::model::{ParsedValue, TableCellRecord};
    use std::io::Write;

    let make_rec = |doc: &str,
                    node: &str,
                    dom: &str,
                    r: u16,
                    c: u16,
                    hrow: &str,
                    txt: &str,
                    pv: Option<ParsedValue>| TableCellRecord {
        doc_id: doc.into(),
        node_id: node.into(),
        title: "t".into(),
        domain: dom.into(),
        source_path: "p".into(),
        source_sha256: "a".repeat(64),
        format: HwpFormat::Hwp5,
        table_idx: 0,
        nrows: 4,
        ncols: 4,
        row: r,
        col: c,
        row_span: 1,
        col_span: 1,
        header_col: "상한요율".into(),
        header_row: hrow.into(),
        merged_from: None,
        raw_text: txt.into(),
        quote_sha256: "b".repeat(64),
        parsed_value: pv,
        status: CellStatus::Parsed,
        status_reason: None,
        human_checked: false,
        model_reviewed: false,
    };

    // Numeric comma tier "50,000,000원 미만" normalizes cleanly to tier 1
    let good = vec![
        make_rec(
            "KR:rule:007292:20260828",
            "KR:rule:007292:20260828#byeolpyo-1",
            "ministerial_brokerage",
            1,
            1,
            "매매ㆍ교환",
            "50,000,000원 미만",
            None,
        ),
        make_rec(
            "KR:rule:007292:20260828",
            "KR:rule:007292:20260828#byeolpyo-1",
            "ministerial_brokerage",
            1,
            2,
            "매매ㆍ교환",
            "1천분의 6",
            Some(ParsedValue {
                num: 6,
                den: 1000,
                unit: "ratio".into(),
                kind: "korean_fraction".into(),
            }),
        ),
        make_rec(
            "KR:ordin:6110000:2000188:20221230",
            "KR:ordin:6110000:2000188:20221230#byeolpyo-1",
            "municipal_brokerage",
            1,
            1,
            "매매ㆍ교환",
            "50,000,000원 미만",
            None,
        ),
        make_rec(
            "KR:ordin:6110000:2000188:20221230",
            "KR:ordin:6110000:2000188:20221230#byeolpyo-1",
            "municipal_brokerage",
            1,
            2,
            "매매ㆍ교환",
            "1천분의 6",
            Some(ParsedValue {
                num: 6,
                den: 1000,
                unit: "ratio".into(),
                kind: "korean_fraction".into(),
            }),
        ),
    ];
    let lean = generate_hwp_tables_lean(&good).expect("numeric comma tier supported");
    assert!(lean.contains("ministerial_brokerage_cells=1 municipal_brokerage_cells=1"));

    // Unrecognized tier fails closed (never silently dropped)
    let mut bad = good;
    bad.push(make_rec(
        "KR:ordin:6110000:2000188:20221230",
        "KR:ordin:6110000:2000188:20221230#byeolpyo-1",
        "municipal_brokerage",
        2,
        1,
        "매매ㆍ교환",
        "미지원 구간",
        None,
    ));
    bad.push(make_rec(
        "KR:ordin:6110000:2000188:20221230",
        "KR:ordin:6110000:2000188:20221230#byeolpyo-1",
        "municipal_brokerage",
        2,
        2,
        "매매ㆍ교환",
        "1천분의 9",
        Some(ParsedValue {
            num: 9,
            den: 1000,
            unit: "ratio".into(),
            kind: "korean_fraction".into(),
        }),
    ));
    let err =
        generate_hwp_tables_lean(&bad).expect_err("must fail closed on dropped brokerage cell");
    assert!(err.contains("unclassified parsed brokerage cell"));

    // HWPX <tc> missing <cellAddr> must fail closed (never silently dropped)
    let xml = b"<?xml version=\"1.0\"?><hs:sec xmlns:hs=\"h\" xmlns:hp=\"p\"><hp:tbl rowCnt=\"1\" colCnt=\"1\"><hp:tr><hp:tc><hp:subList><hp:p><hp:run><hp:t>missing addr</hp:t></hp:run></hp:p></hp:subList></hp:tc></hp:tr></hp:tbl></hs:sec>";
    let mut zip = Vec::new();
    let name = b"Contents/section0.xml";
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in xml {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    crc = !crc;
    let lfh_off = zip.len() as u32;
    zip.write_all(&0x0403_4B50u32.to_le_bytes()).ok();
    zip.write_all(&20u16.to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();
    zip.write_all(&0u32.to_le_bytes()).ok();
    zip.write_all(&crc.to_le_bytes()).ok();
    zip.write_all(&(xml.len() as u32).to_le_bytes()).ok();
    zip.write_all(&(xml.len() as u32).to_le_bytes()).ok();
    zip.write_all(&(name.len() as u16).to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();
    zip.write_all(name).ok();
    zip.write_all(xml).ok();
    let cd_off = zip.len() as u32;
    zip.write_all(&0x0201_4B50u32.to_le_bytes()).ok();
    zip.write_all(&20u16.to_le_bytes()).ok();
    zip.write_all(&20u16.to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();
    zip.write_all(&0u32.to_le_bytes()).ok();
    zip.write_all(&crc.to_le_bytes()).ok();
    zip.write_all(&(xml.len() as u32).to_le_bytes()).ok();
    zip.write_all(&(xml.len() as u32).to_le_bytes()).ok();
    zip.write_all(&(name.len() as u16).to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();
    zip.write_all(&0u32.to_le_bytes()).ok();
    zip.write_all(&lfh_off.to_le_bytes()).ok();
    zip.write_all(name).ok();
    let cd_size = (zip.len() as u32) - cd_off;
    zip.write_all(&0x0605_4B50u32.to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();
    zip.write_all(&1u16.to_le_bytes()).ok();
    zip.write_all(&1u16.to_le_bytes()).ok();
    zip.write_all(&cd_size.to_le_bytes()).ok();
    zip.write_all(&cd_off.to_le_bytes()).ok();
    zip.write_all(&0u16.to_le_bytes()).ok();

    let hwpx_err = parse_hwpx(&zip).expect_err("missing cellAddr must error");
    assert!(hwpx_err.contains("missing required cellAddr"));
}
