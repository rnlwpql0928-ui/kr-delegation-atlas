//! hnum 시험: 수 읽기, 비교말, 묶음, 빈틈·겹침·누적, Lean 거울, 위임 범위, 실패 경로, 끝에서 끝.

use std::path::PathBuf;

use hnum::bracket::{analyze, analyze_rows, find_groups, hits, tiles_from, Cond, Origin, Status};
use hnum::doc::parse_doc;
use hnum::num::{parse_lead, parse_number, Bound, Cmp, Dec, Lead};
use hnum::range::{cites, delegations, find_ranges, RStatus};

fn num(s: &str) -> (Dec, String) {
    let (d, r) = parse_number(s).expect(s);
    (d, r.to_string())
}

fn b(v: u64, unit: &'static str, cmp: Cmp, word: &'static str) -> Bound {
    Bound {
        value: Dec::int(v),
        unit,
        cmp,
        word,
    }
}

fn c(v: &[(Cmp, u64)]) -> Cond {
    v.to_vec()
}

#[test]
fn korean_numbers() {
    assert_eq!(num("5천만원"), (Dec::int(50_000_000), "원".to_string()));
    assert_eq!(num("1억3천만원").0, Dec::int(130_000_000));
    assert_eq!(num("5천500만원").0, Dec::int(55_000_000));
    assert_eq!(num("1천500만원").0, Dec::int(15_000_000));
    assert_eq!(num("1,000세대"), (Dec::int(1000), "세대".to_string()));
    assert_eq!(
        num("2.5제곱미터"),
        (Dec { m: 25, d: 1 }, "제곱미터".to_string())
    );
    assert_eq!(num("330만제곱미터").0, Dec::int(3_300_000));
    assert_eq!(num("2천세대").0, Dec::int(2000));
    assert_eq!(num("12억원").0, Dec::int(1_200_000_000));
    assert_eq!(num("8천만원").0, Dec::int(80_000_000));
    assert!(parse_number("억원").is_none());
    assert_eq!(Dec { m: 25, d: 1 }.show(), "2.5");
}

#[test]
fn eight_thousand_man_to_1_3_eok() {
    assert_eq!(
        parse_lead("8천만원 초과 1억3천만원 이하"),
        Lead::Cond(vec![
            b(80_000_000, "원", Cmp::Gt, "초과"),
            b(130_000_000, "원", Cmp::Le, "이하")
        ])
    );
}

#[test]
fn comparators() {
    for (w, k) in [
        ("이상", Cmp::Ge),
        ("초과", Cmp::Gt),
        ("이하", Cmp::Le),
        ("미만", Cmp::Lt),
        ("이내", Cmp::Le),
    ] {
        let text = format!("300세대 {w}의 공동주택");
        assert_eq!(
            parse_lead(&text),
            Lead::Cond(vec![b(300, "세대", k, w)]),
            "{text}"
        );
    }
    let two = Lead::Cond(vec![
        b(1, "년", Cmp::Ge, "이상"),
        b(2, "년", Cmp::Lt, "미만"),
    ]);
    assert_eq!(parse_lead("1년 이상～2년 미만"), two);
    assert_eq!(parse_lead("1년 이상~2년 미만"), two);
    assert_eq!(parse_lead("1년 이상 2년 미만"), two);
    assert_eq!(
        parse_lead("5천만원 이상 2억원 미만"),
        Lead::Cond(vec![
            b(50_000_000, "원", Cmp::Ge, "이상"),
            b(200_000_000, "원", Cmp::Lt, "미만")
        ])
    );
    assert_eq!(parse_lead("300세대인 경우"), Lead::No);
    assert_eq!(parse_lead("6 이상"), Lead::No);
    assert_eq!(parse_lead("수도권: 40퍼센트"), Lead::No);
    assert!(matches!(
        parse_lead("1년 이상 2층 이하"),
        Lead::Bad { unit: "년", .. }
    ));
    assert!(matches!(
        parse_lead("1년 이상 2년인 경우"),
        Lead::Bad { .. }
    ));
    assert!(matches!(parse_lead("1년 이상～기타"), Lead::Bad { .. }));
}

#[test]
fn mirror_matches_repo_theorems() {
    use Cmp::*;
    // Brokerage/Fee.lean saleTable, Construction/Community.lean areaRows·facility.
    let sale = [
        c(&[(Lt, 50_000_000)]),
        c(&[(Ge, 50_000_000), (Lt, 200_000_000)]),
        c(&[(Ge, 200_000_000), (Lt, 900_000_000)]),
        c(&[(Ge, 900_000_000), (Lt, 1_200_000_000)]),
        c(&[(Ge, 1_200_000_000), (Lt, 1_500_000_000)]),
        c(&[(Ge, 1_500_000_000)]),
    ];
    assert!(tiles_from(0, &sale));
    let area = [c(&[(Ge, 100), (Lt, 1000)]), c(&[(Ge, 1000)])];
    assert!(tiles_from(100, &area));
    assert!(!tiles_from(0, &area));
    let fac = [c(&[(Ge, 150)]), c(&[(Ge, 300)]), c(&[(Ge, 500)])];
    assert_eq!(hits(&fac, 400), 2);
    let desc = [c(&[(Ge, 500)]), c(&[(Lt, 500)])];
    assert!(!tiles_from(0, &desc), "chainFrom은 순서를 본다");
}

#[test]
fn statuses() {
    use Cmp::*;
    let a = analyze_rows(vec![c(&[(Ge, 500)]), c(&[(Lt, 500)])], 0);
    assert_eq!(a.status, Status::Tiles);
    assert_eq!(a.order, vec![1, 0]);
    assert_eq!((a.sentinel, a.s), (None, 0));
    let a = analyze_rows(
        vec![
            c(&[(Le, 40)]),
            c(&[(Gt, 40), (Le, 60)]),
            c(&[(Gt, 60), (Le, 85)]),
        ],
        0,
    );
    assert_eq!(a.status, Status::Tiles);
    assert_eq!(a.sentinel, Some(86));
    assert!(tiles_from(0, &a.rows));
    let a = analyze_rows(
        vec![c(&[(Le, 6)]), c(&[(Gt, 6), (Le, 12)]), c(&[(Gt, 12)])],
        0,
    );
    assert_eq!(a.status, Status::Tiles);
    let a = analyze_rows(vec![c(&[(Lt, 100)]), c(&[(Ge, 200)])], 0);
    assert_eq!(a.status, Status::Gap(100));
    assert_eq!(hits(&a.rows, 100), 0);
    let a = analyze_rows(vec![c(&[(Le, 100)]), c(&[(Ge, 100)])], 0);
    assert_eq!(a.status, Status::Overlap(100, 2));
    assert!(a.status.is_candidate());
    let a = analyze_rows(vec![c(&[(Ge, 150)]), c(&[(Ge, 300)]), c(&[(Ge, 500)])], 0);
    assert_eq!(a.status, Status::Cumulative(300, 2));
    assert!(!a.status.is_candidate());
    assert_eq!(a.s, 150);
    let a = analyze_rows(
        vec![
            c(&[(Ge, 0), (Lt, 100)]),
            c(&[(Ge, 300), (Lt, 100)]),
            c(&[(Ge, 100)]),
        ],
        0,
    );
    assert_eq!(a.status, Status::NotTiles);
    let a = analyze_rows(vec![c(&[(Ge, 100), (Lt, 1000)]), c(&[(Ge, 1000)])], 0);
    assert_eq!((a.status, a.s), (Status::Tiles, 100));
}

const DOC: &str = "---\n제목: 시험법 시행령\n법령ID: '000001'\n---\n# 시험법 시행령\n\n##### 제1조 (시험)\n\n**①** 다음 각 호와 같다.\n\n  1\\. 500세대 이상인 공동주택: 5명\n  2\\. 500세대 미만인 공동주택: 3명\n\n**②** 다음 각 호와 같다.\n\n  1\\. 40제곱미터 이하\n    가\\. 수도권: 40퍼센트\n    나\\. 그 밖: 30퍼센트\n  2\\. 40제곱미터 초과 60제곱미터 이하\n  3\\. 기타 주택\n  4\\. 1년 이상\n  5\\. 2년 이상\n  6\\. 3층 이상\n\n##### 제2조의3 (표)\n\n│300세대 미만 │6 이상 │\n├─────┼────┤\n│300세대 이상 500세대 미만│8 이상│\n│500세대 이상 │12 이상│\n\n##### 제3조 (소수)\n\n**①** 다음과 같다.\n\n  1\\. 2.5미터 미만\n  2\\. 2.5미터 이상 3미터 미만\n  3\\. 3미터 이상\n\n## 부칙\n\n  1\\. 100세대 이상\n  2\\. 200세대 이상\n";

#[test]
fn grouping() {
    let d = parse_doc("시험법/시행령.md", "KR:decree:000001:20260101", DOC).unwrap();
    let g = find_groups(&d);
    assert_eq!(g.len(), 5, "{g:#?}");
    assert_eq!(
        (g[0].unit, g[0].rows.len(), g[0].origin),
        ("세대", 2, Origin::Item1)
    );
    assert_eq!(g[0].node_id, "KR:decree:000001:20260101#1-1");
    assert_eq!((g[1].unit, g[1].rows.len()), ("제곱미터", 2));
    assert_eq!(g[1].node_id, "KR:decree:000001:20260101#1-2");
    assert_eq!((g[2].unit, g[2].rows.len()), ("년", 2));
    assert_eq!(
        (g[3].unit, g[3].rows.len(), g[3].origin),
        ("세대", 3, Origin::Table(0))
    );
    assert_eq!(g[3].node_id, "KR:decree:000001:20260101#2_3");
    assert_eq!(analyze(&g[0]).status, Status::Tiles);
    assert_eq!(analyze(&g[1]).sentinel, Some(61));
    assert_eq!(analyze(&g[2]).status, Status::Cumulative(2, 2));
    assert_eq!(analyze(&g[3]).status, Status::Tiles);
    let dec = analyze(&g[4]);
    assert_eq!((dec.scale_exp, dec.status.clone()), (1, Status::Tiles));
    assert_eq!(dec.rows[1], vec![(Cmp::Ge, 25), (Cmp::Lt, 30)]);
    let buchik = DOC.lines().position(|l| l.starts_with("## 부칙")).unwrap() + 1;
    assert!(
        g.iter().all(|x| x.rows.iter().all(|r| r.line < buchik)),
        "부칙은 뺀다"
    );
}

#[test]
fn citation_match() {
    assert!(cites("법 제5조제2항에서", "법", "가법", "5", 2));
    assert!(cites("「가법」 제5조에 따라", "법", "가법", "5", 2));
    assert!(!cites("법 제5조의2에 따른", "법", "가법", "5", 0));
    assert!(!cites("법 제55조에 따른", "법", "가법", "5", 0));
    assert!(!cites("같은 법 제5조에 따른", "법", "가법", "5", 0));
    assert!(!cites("법 제5조제3항에 따른", "법", "가법", "5", 2));
    assert!(!cites("방법 제5조", "법", "가법", "5", 0));
    assert!(cites("법 제5조의2제1항", "법", "가법", "5_2", 1));
}

#[test]
fn delegation_sentences() {
    let d = delegations("기간을 10년의 범위에서 국토교통부령으로 정하는 기간으로 한다");
    assert_eq!(d.len(), 1);
    assert!(d[0].strict);
    assert_eq!(
        (d[0].delegate, d[0].noun.as_deref(), d[0].value),
        ("국토교통부령", Some("기간"), Dec::int(10))
    );
    let d = delegations("10퍼센트 이하의 범위에서 증축하는 등 국토교통부령으로 정하는 경우");
    assert_eq!(d.len(), 1);
    assert!(!d[0].strict);
    assert!(delegations("2019년 10월 22일에 시행한다").is_empty());
    let d = delegations("5년 이내의 범위에서 대통령령으로 정하는 바에 따른다");
    assert_eq!(d[0].noun, None);
}

const ACT: &str = "---\n제목: 가법\n---\n##### 제5조 (기간)\n\n**①** 생략한다.\n\n**②** 거주 의무 기간은 5년 이내의 범위에서 대통령령으로 정하는 기간으로 한다.\n\n**③** 점용 기간은 50년 이내의 범위에서 점용허가를 할 수 있으며, 대통령령으로 정하는 바에 따른다.\n";

fn decree(v: u32) -> String {
    format!("---\n제목: 가법 시행령\n---\n##### 제3조 (거주 기간)\n\n**①** 법 제5조제2항에서 \"대통령령으로 정하는 기간\"이란 {v}년을 말한다.\n\n**②** 법 제5조제2항에 따른 기간 중 7년이 지난 경우는 따로 본다.\n\n##### 제4조 (다른 것)\n\n**①** 법 제5조의2에 따른 기간은 9년으로 한다.\n")
}

#[test]
fn delegation_ranges() {
    let act = parse_doc("가법/법률.md", "KR:act:000001:20260101", ACT).unwrap();
    let dec = parse_doc("가법/시행령.md", "KR:decree:000002:20260101", &decree(3)).unwrap();
    let r = find_ranges(&[act.clone(), dec]);
    let within: Vec<_> = r.iter().filter(|x| x.status == RStatus::Within).collect();
    assert_eq!(within.len(), 1, "{r:#?}");
    assert_eq!((within[0].value_scaled, within[0].cap_scaled), (Some(3), 5));
    assert_eq!(within[0].cap_ev.node_id, "KR:act:000001:20260101#5-2");
    assert_eq!(r.iter().filter(|x| x.status == RStatus::Unclear).count(), 1);
    assert_eq!(
        r.iter()
            .filter(|x| x.status == RStatus::UnclearSentence)
            .count(),
        1
    );
    assert!(
        r.iter().all(|x| x.value_scaled != Some(9)),
        "다른 조(제5조의2)는 보지 않는다"
    );
    let dec6 = parse_doc("가법/시행령.md", "KR:decree:000002:20260101", &decree(6)).unwrap();
    let r = find_ranges(&[act, dec6]);
    assert_eq!(r.iter().filter(|x| x.status == RStatus::Exceeds).count(), 1);
}

fn tmp(tag: &str) -> PathBuf {
    let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("hnum_{tag}"));
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn missing_file_error_names_it() {
    let root = tmp("missing");
    let bundle = root.join("bundle.json");
    std::fs::write(
        &bundle,
        r#"{"records":[{"id":"KR:act:000001:20260101","folder":"없는법","file":"법률.md"}]}"#,
    )
    .unwrap();
    let cfg = hnum::Config {
        legalize: root.join("kr"),
        bundle,
        lean_out: root.join("lean"),
        out_dir: root.join("out"),
    };
    let e = hnum::run(&cfg).unwrap_err();
    assert!(e.contains("없는법/법률.md"), "{e}");
}

#[test]
fn bad_inputs() {
    assert!(hnum::read_bundle("{").is_err());
    assert!(hnum::read_bundle(r#"{"records":[]}"#).is_err());
    let e = hnum::read_bundle(r#"{"records":[{"id":"bad","folder":"a","file":"b"}]}"#).unwrap_err();
    assert!(e.contains("id"), "{e}");
    let e = parse_doc("가법/법률.md", "KR:act:000001:20260101", "앞머리 없음\n").unwrap_err();
    assert!(e.contains("가법/법률.md"), "{e}");
    let e = parse_doc(
        "가법/법률.md",
        "KR:act:000001:20260101",
        "---\n제목: 가법\n",
    )
    .unwrap_err();
    assert!(e.contains("가법/법률.md"), "{e}");
    assert!(hnum::parse_args(&["--legalize".to_string()]).is_err());
    assert!(hnum::parse_args(&["--bogus".to_string(), "x".to_string()]).is_err());
    assert!(hnum::parse_args(&["--legalize".to_string(), "a".to_string()]).is_err());
}

#[test]
fn end_to_end_writes_lean_and_jsonl() {
    let root = tmp("e2e 한글 경로");
    let kr = root.join("kr");
    std::fs::create_dir_all(kr.join("시험법")).unwrap();
    std::fs::create_dir_all(kr.join("갭법")).unwrap();
    std::fs::write(kr.join("시험법").join("시행령.md"), DOC).unwrap();
    std::fs::write(
        kr.join("갭법").join("시행령.md"),
        "---\n제목: 갭법 시행령\n---\n##### 제7조 (갭)\n\n**①** 다음과 같다.\n\n  1\\. 100세대 미만\n  2\\. 200세대 이상\n",
    )
    .unwrap();
    let bundle = root.join("bundle.json");
    std::fs::write(&bundle, r#"{"records":[{"id":"KR:decree:000001:20260101","folder":"시험법","file":"시행령.md"},{"id":"KR:decree:000003:20260101","folder":"갭법","file":"시행령.md"}]}"#).unwrap();
    let cfg = hnum::Config {
        legalize: kr,
        bundle,
        lean_out: root.join("lean"),
        out_dir: root.join("out"),
    };
    let summary = hnum::run(&cfg).unwrap();
    assert!(summary.contains("groups=6"), "{summary}");
    let lean = std::fs::read_to_string(root.join("lean").join("Brackets.lean")).unwrap();
    assert!(lean.starts_with("import Housing.Core.Bracket\n"));
    assert!(lean.contains("namespace Housing.Gen"));
    assert!(lean.contains("theorem g_1_tiles : Cond.tilesFrom 0 g_1 = true := by decide"));
    assert!(lean.contains("theorem g_6_gap : Cond.hits g_6 100 = 0 := by decide"));
    assert!(lean.contains("@source file=시험법/시행령.md line="));
    for bad in ["sorry", "admit", "axiom", "unsafe", "native_decide"] {
        assert!(!lean.contains(bad), "{bad}");
    }
    assert!(!lean.contains('\r'));
    assert!(root.join("lean").join("Ranges.lean").exists());
    let cands = std::fs::read_to_string(root.join("out").join("h1_candidates.jsonl")).unwrap();
    let lines: Vec<serde_json::Value> = cands
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 1, "{cands}");
    assert_eq!(lines[0]["status"], "gap");
    assert_eq!(lines[0]["at"], 100);
    assert_eq!(lines[0]["method"], "기계 검사");
    assert_eq!(lines[0]["human_checked"], false);
    let groups = std::fs::read_to_string(root.join("out").join("h1_groups.jsonl")).unwrap();
    assert_eq!(groups.lines().count(), 6);
}

#[test]
fn box_table_continuation_lines_merge() {
    let t = "---\n제목: 표법 규칙\n---\n##### 제12조 (표)\n\n**①** 표와 같다.\n\n┌──────┬────┐\n│2만제곱미터미만 │8 이상 │\n├──────┼────┤\n│2만제곱미터이상 │12 이상 │\n│4만제곱미터미만 │ │\n├──────┼────┤\n│4만제곱미터이상 │15 이상 │\n└──────┴────┘\n\n**②** 다음 줄.\n";
    let d = parse_doc("표법/규칙.md", "KR:rule:000009:20260101", t).unwrap();
    let g = find_groups(&d);
    assert_eq!(g.len(), 1, "{g:#?}");
    assert_eq!(g[0].rows.len(), 3);
    assert_eq!(g[0].rows[1].cell, "2만제곱미터이상 4만제곱미터미만");
    assert_eq!(g[0].rows[1].raw.lines().count(), 2);
    assert_eq!(analyze(&g[0]).status, Status::Tiles);
}
