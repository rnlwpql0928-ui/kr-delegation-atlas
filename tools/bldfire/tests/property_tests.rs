//! Generalized deterministic property tests (seeded generator + oracle, zero external crates)
//! and 3-arm `lauren-review` historical replay proof for fixed `bldfire` parser/FP classes.

use bfscan::cites::{parse_known, scan as scan_cites};
use bfscan::dates::scan_text as scan_dates;
use bfscan::items::{parse_items, Section};
use bfscan::json::parse_string_array;
use bfscan::names::{days_in_month, parse_tsv, scan_text as scan_names, valid_date};
use bfscan::organs::{parse_rules, scan_text as scan_organs};
use bfscan::scan::{scan_refs, RefKind};
use bfscan::text::split_lines;
use std::collections::HashSet;

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn gen_range(&mut self, upper: usize) -> usize {
        (self.next_u64() as usize) % upper
    }
    fn gen_bool(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }
}

#[test]
fn cites_coordinated_old_marker_and_retro_property() {
    let known = parse_known("건축법\n소방시설 설치 및 관리에 관한 법률\n물환경보전법\n");
    let connectors = [", ", "ㆍ", " 및 ", " 또는 ", "(법률 제6842호) 및 "];
    let unknown_pool = [
        "구국토이용관리법",
        "구도시계획법",
        "구수질환경보전법",
        "구공업배치법",
        "구특정건축물특별조치법",
    ];
    let mut rng = Rng::new(0x2026_1214_C17E);

    for trial in 0..200 {
        let is_retro = rng.gen_bool();
        let heading = if is_retro {
            "제3조(기존건축물에 대한 특례)"
        } else {
            "제10조(일반기준)"
        };
        let mut body = String::from(heading);
        body.push('\n');

        let mut expected_unknown = 0usize;
        let mut expected_unmarked = 0usize;

        // Clause 1: marked coordinated list (`종전의` or `법률 제N호`)
        let list_len = 1 + rng.gen_range(3);
        let prefix = if rng.gen_bool() {
            "종전의 "
        } else {
            "법률 제3259호 "
        };
        body.push_str(prefix);
        for k in 0..list_len {
            if k > 0 {
                body.push_str(connectors[rng.gen_range(connectors.len())]);
            }
            let name = unknown_pool[(trial + k) % unknown_pool.len()];
            body.push('「');
            body.push_str(name);
            body.push('」');
            expected_unknown += 1;
        }
        body.push_str("에 따른 시설.\n");

        // Clause 2: separate unmarked citation in the same article
        let inject_unmarked = rng.gen_bool();
        if inject_unmarked {
            let name = unknown_pool[(trial + 3) % unknown_pool.len()];
            body.push_str("제2항 「");
            body.push_str(name);
            body.push_str("」 제9조를 적용한다.\n");
            expected_unknown += 1;
            if !is_retro {
                expected_unmarked += 1;
            }
        }

        // Known statute noise must never count as unknown
        body.push_str("「건축법」 제1조.\n");

        let mut uniq = HashSet::new();
        let (_, counts) = scan_cites(&split_lines(&body), None, &known, None, false, &mut uniq);
        assert_eq!(
            counts.unknown_body, expected_unknown,
            "trial={trial} body={body}"
        );
        assert_eq!(
            counts.unknown_body_unmarked, expected_unmarked,
            "trial={trial} is_retro={is_retro} inject={inject_unmarked} body={body}"
        );
    }
}

#[test]
fn cites_property_shrunk_seed_catches_injected_defect() {
    // Positive control: shrunk minimal case proving unmarked defect after a marked list is caught.
    let known = parse_known("건축법\n");
    let text = "제10조(일반)\n종전의 「국토이용관리법」, 「도시계획법」에 따른다.\n다만 「수질환경보전법」 제2조를 적용한다.\n";
    let mut uniq = HashSet::new();
    let (rows, counts) = scan_cites(&split_lines(text), None, &known, None, false, &mut uniq);
    assert_eq!(counts.unknown_body, 3);
    assert_eq!(counts.unknown_body_unmarked, 1);
    assert!(rows.contains("\"name\":\"수질환경보전법\",\"status\":\"unknown\""));
}

#[test]
fn refs_branch_range_and_notes_disambiguation_property() {
    let mut rng = Rng::new(0x2026_1214_5EAF);

    for trial in 0..200 {
        let total = 5 + rng.gen_range(8); // 5..=12 main items
        let interior_base = 1 + rng.gen_range(total - 2); // 1..=total-2
        let has_trailing = rng.gen_bool();
        let trailing_base = total - 1; // range stops at trailing_base

        let mut lines = Vec::new();
        for n in 1..=total {
            if n == 3 {
                lines.push(format!("{n}. 바닥면적합계기준 적용 대상 시설 항목"));
            } else {
                lines.push(format!("{n}. 일반 시설 항목"));
            }
            if n == interior_base {
                lines.push(format!("{n}의2. 내부 가지번호 항목"));
            }
            if has_trailing && n == trailing_base && trailing_base != interior_base {
                lines.push(format!("{n}의2. 끝점 뒤 가지번호 항목"));
            }
        }
        lines.push("비고".to_string());
        lines.push("1. 제3호에서 \"바닥면적합계기준\"이란 실사용면적을 말한다.".to_string());
        lines.push("2. 연결통로 일반 기준".to_string());
        lines.push("3. 제2호에도 불구하고 방화셔터 설치 시 별개로 본다.".to_string());
        lines.push(format!(
            "4. 위 제1호부터 제{total}호까지의 시설과 위 제1호부터 제{trailing_base}호까지의 시설"
        ));

        let items = parse_items(&lines);
        let refs = scan_refs(&lines, &items);

        // Note 1: `"바닥면적합계기준"이란` appears only in Main 3 -> resolves to Main `3`
        let n1: Vec<_> = refs
            .iter()
            .filter(|r| items[r.item].path == "비고.1")
            .collect();
        assert_eq!(n1.len(), 1, "trial={trial}");
        assert_eq!(n1[0].target.as_deref(), Some("3"), "trial={trial}");
        assert_eq!(n1[0].flag, None, "trial={trial}");

        // Note 3: `제2호에도 불구하고` in 비고.3 -> resolves to `비고.2`
        let n3: Vec<_> = refs
            .iter()
            .filter(|r| items[r.item].path == "비고.3")
            .collect();
        assert_eq!(n3.len(), 1, "trial={trial}");
        assert_eq!(n3[0].target.as_deref(), Some("비고.2"), "trial={trial}");
        assert_eq!(n3[0].flag, None, "trial={trial}");

        // Note 4: Range 1..=total includes interior branch `{interior_base}의2` with zero skip flag
        let n4: Vec<_> = refs
            .iter()
            .filter(|r| items[r.item].path == "비고.4" && r.kind == RefKind::Range)
            .collect();
        assert_eq!(n4.len(), 2, "trial={trial}");
        let interior_label = format!("{interior_base}의2");
        assert!(
            n4[0].members.contains(&interior_label),
            "trial={trial} members={:?}",
            n4[0].members
        );
        assert!(n4[0].skipped.is_empty(), "trial={trial}");
        assert_eq!(n4[0].flag, None, "trial={trial}");

        // Range 1..=trailing_base flags `{trailing_base}의2` if and only if that trailing branch exists
        let trailing_exists = has_trailing || trailing_base == interior_base;
        if trailing_exists {
            let tlabel = format!("{trailing_base}의2");
            assert_eq!(n4[1].skipped, [tlabel], "trial={trial}");
            assert_eq!(n4[1].flag, Some("range_skips_branch"), "trial={trial}");
        } else {
            assert!(n4[1].skipped.is_empty(), "trial={trial}");
            assert_eq!(n4[1].flag, None, "trial={trial}");
        }
    }
}

#[test]
fn refs_property_shrunk_seed_catches_trailing_branch_and_dangling() {
    let lines = split_lines(
        "1. 가\n2. 나\n2의2. 다\n3. 제1호부터 제2호까지 및 제9호\n비고\n1. 첫째\n2. 제1호에 따른 것\n",
    );
    let items = parse_items(&lines);
    let refs = scan_refs(&lines, &items);
    assert!(refs
        .iter()
        .any(|r| r.flag == Some("range_skips_branch") && r.skipped == ["2의2"]));
    assert!(refs
        .iter()
        .any(|r| r.flag == Some("dangling") && r.target.as_deref() == Some("9")));
    assert!(refs
        .iter()
        .any(|r| items[r.item].section == Section::Notes && r.flag == Some("ambiguous_section")));
}

#[test]
fn organs_and_dates_3arm_property() {
    let rules = parse_rules(
        "sido_head\t20260701\t시·도지사\t특별시장;광역시장;특별자치시장;도지사;특별자치도지사\t통합특별시장\n",
    )
    .expect("valid rules");
    let qualifiers = [
        "전에",
        "이전에",
        "이후에",
        "당시",
        "공포",
        "시행",
        "개정",
        "제정",
    ];
    let mut rng = Rng::new(0x2026_1214_DA7E);

    // Entry-boundary calendar validation invariants
    assert!(valid_date("20240229")); // leap year
    assert!(!valid_date("20250229")); // non-leap year
    assert!(!valid_date("20260230"));
    assert!(!valid_date("20261301"));
    assert!(!valid_date("20260010"));

    for trial in 0..200 {
        let y = 2000 + rng.gen_range(35) as u32;
        let m = 1 + rng.gen_range(12) as u32;
        let max_d = days_in_month(y, m).expect("valid month");
        let d = 1 + rng.gen_range(max_d as usize) as u32;
        let date_key = format!("{y:04}{m:02}{d:02}");
        let as_of = "20250615";

        // Arm A/B: colon-terminated scheduled review date
        let sched = format!("2. 재검토 대상: {y}년 {m}월 {d}일");
        let out = scan_dates(&sched, as_of, None);
        if date_key.as_str() < as_of {
            assert!(
                out.contains("\"flag\":\"expired\""),
                "trial={trial} out={out}"
            );
        } else {
            assert!(
                out.contains("\"flag\":\"valid_then\""),
                "trial={trial} out={out}"
            );
        }

        // Arm C (near-miss FP rejection): historical qualifier or revision tag
        let q = qualifiers[rng.gen_range(qualifiers.len())];
        let near_miss =
            format!("기존 시설({y}년 {m}월 {d}일 {q} 설치된 것으로 한정) <개정 {y}년 {m}월 {d}일>");
        assert!(
            scan_dates(&near_miss, as_of, None).is_empty(),
            "trial={trial} near_miss={near_miss}"
        );

        // Organ 3-arm property across random as_of before/on/after 20260701
        let org_as_of = if rng.gen_bool() {
            "20260701"
        } else {
            "20260630"
        };
        let old_org = "특별시장ㆍ광역시장ㆍ특별자치시장ㆍ도지사 또는 특별자치도지사";
        let new_org = "특별시장ㆍ통합특별시장ㆍ광역시장ㆍ특별자치시장ㆍ도지사 또는 특별자치도지사";
        let partial_org = "특별시장ㆍ광역시장 또는 도지사";

        let o_old = scan_organs(old_org, &rules, org_as_of, None);
        if org_as_of >= "20260701" {
            assert!(o_old.contains("\"flag\":\"stale\""), "trial={trial}");
        } else {
            assert!(o_old.contains("\"flag\":\"valid_then\""), "trial={trial}");
        }
        assert!(scan_organs(new_org, &rules, org_as_of, None).is_empty());
        assert!(scan_organs(partial_org, &rules, org_as_of, None).is_empty());
    }
}

#[test]
fn lauren_review_f4_three_arm_replay() {
    let dir = env!("CARGO_MANIFEST_DIR");
    let renames =
        parse_tsv(&std::fs::read_to_string(format!("{dir}/testdata/renames.tsv")).unwrap())
            .unwrap();
    let known = parse_known(
        &std::fs::read_to_string(format!("{dir}/testdata/known_laws_20261211.txt")).unwrap(),
    );
    let rules =
        parse_rules(&std::fs::read_to_string(format!("{dir}/testdata/organ_rules.tsv")).unwrap())
            .unwrap();
    let asof_src = std::fs::read_to_string(format!("{dir}/testdata/f4/asof.tsv")).unwrap();

    let mut caught_old = 0usize;
    let mut cleared_new = 0usize;
    let mut total = 0usize;

    for line in split_lines(&asof_src) {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [id, day, prev] = cols.as_slice() else {
            panic!("bad asof row: {line}");
        };
        total += 1;

        let old_texts = parse_string_array(
            &std::fs::read_to_string(format!("{dir}/testdata/f4/{id}.old.json")).unwrap(),
        )
        .unwrap();
        let new_texts = parse_string_array(
            &std::fs::read_to_string(format!("{dir}/testdata/f4/{id}.new.json")).unwrap(),
        )
        .unwrap();

        let names_old = old_texts
            .iter()
            .enumerate()
            .map(|(i, t)| scan_names(t, &renames, day, Some(i)))
            .collect::<String>();
        let names_prev = old_texts
            .iter()
            .enumerate()
            .map(|(i, t)| scan_names(t, &renames, prev, Some(i)))
            .collect::<String>();
        let names_new = new_texts
            .iter()
            .enumerate()
            .map(|(i, t)| scan_names(t, &renames, day, Some(i)))
            .collect::<String>();

        let mut uo = HashSet::new();
        let mut un = HashSet::new();
        let cites_old_unk: usize = old_texts
            .iter()
            .map(|t| {
                scan_cites(&split_lines(t), None, &known, None, false, &mut uo)
                    .1
                    .unknown
            })
            .sum();
        let cites_new_unk: usize = new_texts
            .iter()
            .map(|t| {
                scan_cites(&split_lines(t), None, &known, None, false, &mut un)
                    .1
                    .unknown
            })
            .sum();

        let organs_old = old_texts
            .iter()
            .enumerate()
            .map(|(i, t)| scan_organs(t, &rules, day, Some(i)))
            .collect::<String>();
        let organs_prev = old_texts
            .iter()
            .enumerate()
            .map(|(i, t)| scan_organs(t, &rules, prev, Some(i)))
            .collect::<String>();
        let organs_new = new_texts
            .iter()
            .enumerate()
            .map(|(i, t)| scan_organs(t, &rules, day, Some(i)))
            .collect::<String>();

        let dates_old = old_texts
            .iter()
            .enumerate()
            .map(|(i, t)| scan_dates(t, day, Some(i)))
            .collect::<String>();
        let dates_new = new_texts
            .iter()
            .enumerate()
            .map(|(i, t)| scan_dates(t, day, Some(i)))
            .collect::<String>();

        let names_hit = names_old.contains("\"flag\":\"stale\"")
            && names_prev.contains("\"flag\":\"valid_then\"")
            && names_new.is_empty();
        let cites_hit = cites_old_unk > 0 && cites_new_unk == 0;
        let organs_hit = organs_old.contains("\"flag\":\"stale\"")
            && organs_prev.contains("\"flag\":\"valid_then\"")
            && organs_new.is_empty();
        let dates_hit = dates_old.contains("\"flag\":\"expired\"") && dates_new.is_empty();

        // Arm A: bad pre-amendment caught
        if names_hit || cites_hit || organs_hit || dates_hit {
            caught_old += 1;
        }
        // Arm B: amended control has zero hits across ALL four scanners
        if names_new.is_empty()
            && cites_new_unk == 0
            && organs_new.is_empty()
            && dates_new.is_empty()
        {
            cleared_new += 1;
        }
    }
    assert_eq!(total, 13);
    assert_eq!(
        caught_old, 13,
        "Arm A: all 13/13 pre-amendment defects must be caught"
    );
    assert_eq!(
        cleared_new, 13,
        "Arm B: all 13/13 amended controls must be clean"
    );

    // Arm C: near-miss FP controls rejected under identical scanners
    let r06_old = parse_string_array(
        &std::fs::read_to_string(format!("{dir}/testdata/f4/R06.old.json")).unwrap(),
    )
    .unwrap();
    assert!(scan_dates(&r06_old[0], "20240517", Some(0)).is_empty());

    let mut u_nm = HashSet::new();
    let (_, c_nm) = scan_cites(
        &split_lines("종전의 「화재예방, 소방시설 설치ㆍ유지 및 안전관리에 관한 법률」 제7조"),
        None,
        &known,
        None,
        false,
        &mut u_nm,
    );
    assert_eq!(c_nm.unknown_body_unmarked, 0);

    assert!(scan_organs("특별시장ㆍ광역시장 또는 도지사", &rules, "20260701", None).is_empty());
    assert!(scan_dates("기준 <개정 2022년 12월 1일>", "20261214", None).is_empty());
}
