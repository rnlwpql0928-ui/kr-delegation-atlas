//! Round 2 plate layout tests: pure geometry and honest counts behind the
//! Swiss / S-1 SVG plates (lean.html, candidates.html, narrow mobile plates).

use sitegen::model::{CandidateRecord, LeanModuleInfo, Method};
use sitegen::plates::{
    bar_len, delegation_tiers_narrow_svg, hbar_panels_svg, honesty_counts, honesty_geometry,
    honesty_ledger_svg, lean_library_stats, DelegationTier, HBarPanel, HBarRow, PlateError,
    PlateWidth,
};

fn module(package: &str, theorems: usize, forbidden: usize) -> LeanModuleInfo {
    LeanModuleInfo {
        package: package.to_string(),
        domain: String::new(),
        rel_path: format!("lean/{package}/M.lean"),
        module_name: format!("{package}.M"),
        namespace: String::new(),
        source_nodes: Vec::new(),
        theorems: (0..theorems).map(|i| format!("t{i}")).collect(),
        defs_count: 0,
        examples_count: 0,
        forbidden_hits: forbidden,
    }
}

fn candidate(id: &str, method: Method, human: bool, model: bool) -> CandidateRecord {
    CandidateRecord {
        id: id.to_string(),
        domain: "housing".to_string(),
        stage: String::new(),
        kind: String::new(),
        status_label: String::new(),
        node_id: String::new(),
        target_node_id: None,
        law_name: String::new(),
        ef_yd: String::new(),
        statement: String::new(),
        quote: String::new(),
        secondary_quote: None,
        source_file: String::new(),
        source_sha256: String::new(),
        target_sha256: None,
        method,
        method_detail: String::new(),
        lean_refs: Vec::new(),
        human_checked: human,
        human_checked_count: usize::from(human),
        model_reviewed: model,
        sample30_verdict: None,
    }
}

#[test]
fn bar_len_is_zero_for_zero_full_at_max_and_visible_when_small() {
    assert_eq!(bar_len(0, 100, 200.0), 0.0);
    assert_eq!(bar_len(100, 100, 200.0), 200.0);
    assert_eq!(bar_len(50, 100, 200.0), 100.0);
    // A non-zero count must never vanish into a zero-width bar.
    assert!(bar_len(1, 10_000, 200.0) >= 2.0);
    // Over-max values clamp to the panel instead of spilling out.
    assert_eq!(bar_len(150, 100, 200.0), 200.0);
    // Degenerate max (all zero) draws nothing.
    assert_eq!(bar_len(0, 0, 200.0), 0.0);
}

#[test]
fn lean_library_stats_follow_canonical_seven_library_order() {
    let mods = vec![
        module("envfood", 3, 0),
        module("local", 5, 0),
        module("local", 2, 0),
        module("common", 4, 0),
        module("taxcus", 1, 0),
        module("zzz-new", 7, 1),
        module("osh", 2, 0),
        module("bldfire", 6, 0),
        module("housing", 9, 0),
    ];
    let stats = lean_library_stats(&mods);
    let names: Vec<&str> = stats.iter().map(|s| s.library.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "LawKr",
            "TaxCus",
            "BldFire",
            "Housing",
            "LawProLocal",
            "Osh",
            "EnvFood",
            "zzz-new"
        ]
    );
    let local = &stats[4];
    assert_eq!(local.package, "local");
    assert_eq!(local.modules, 2);
    assert_eq!(local.theorems, 7);
    assert_eq!(stats[7].forbidden, 1);
    // Libraries absent from the data are not invented.
    let only_one = lean_library_stats(&[module("osh", 1, 0)]);
    assert_eq!(only_one.len(), 1);
    assert_eq!(only_one[0].library, "Osh");
}

#[test]
fn hbar_panels_reject_ragged_rows_and_render_both_widths() {
    let panels = vec![
        HBarPanel {
            title: "MODULES · 모듈".to_string(),
            color: "#2F6A71",
        },
        HBarPanel {
            title: "THEOREMS · 정리".to_string(),
            color: "#1A3D6B",
        },
    ];
    let ragged = vec![HBarRow {
        label: "LawKr".to_string(),
        note: String::new(),
        values: vec![1],
    }];
    assert_eq!(
        hbar_panels_svg("t", "aria", &panels, &ragged, PlateWidth::Wide),
        Err(PlateError::RaggedRow {
            label: "LawKr".to_string(),
            expected: 2,
            found: 1
        })
    );
    assert_eq!(
        hbar_panels_svg("t", "aria", &[], &[], PlateWidth::Wide),
        Err(PlateError::NoPanels)
    );

    let rows = vec![
        HBarRow {
            label: "Lib<A>".to_string(),
            note: "pkg".to_string(),
            values: vec![3, 100],
        },
        HBarRow {
            label: "LibB".to_string(),
            note: String::new(),
            values: vec![0, 40],
        },
    ];
    let wide = hbar_panels_svg("t", "aria", &panels, &rows, PlateWidth::Wide).expect("wide");
    let narrow = hbar_panels_svg("t", "aria", &panels, &rows, PlateWidth::Narrow).expect("narrow");
    assert!(wide.contains("viewBox=\"0 0 1120 "));
    assert!(narrow.contains("viewBox=\"0 0 360 "));
    assert!(wide.contains("s1-svg--wide"));
    assert!(narrow.contains("s1-svg--narrow"));
    for svg in [&wide, &narrow] {
        assert_eq!(svg.matches("<svg").count(), 1);
        assert_eq!(svg.matches("</svg>").count(), 1);
        assert!(svg.contains("Lib&lt;A&gt;"), "labels must be escaped");
        assert!(!svg.contains("Lib<A>"));
        assert!(svg.contains("MODULES · 모듈"));
        assert!(svg.contains(">100<"), "max value label present");
    }
}

#[test]
fn honesty_counts_keep_human_and_model_separate() {
    let cands = vec![
        candidate("a", Method::Proof, false, true),
        candidate("b", Method::Machine, false, false),
        candidate("c", Method::Machine, false, true),
        candidate("d", Method::ModelRead, false, false),
    ];
    let c = honesty_counts(&cands);
    assert_eq!(c.total, 4);
    assert_eq!(c.human, 0);
    assert_eq!(c.model, 2);
    assert_eq!((c.proof, c.machine, c.read), (1, 2, 1));
}

#[test]
fn honesty_geometry_is_proportional_and_zero_stays_zero() {
    let cands: Vec<CandidateRecord> = (0..1369)
        .map(|i| candidate(&format!("c{i}"), Method::Machine, false, i < 106))
        .collect();
    let counts = honesty_counts(&cands);
    let g = honesty_geometry(&counts, 1000.0);
    assert_eq!(g.human_w, 0.0);
    let expected = 1000.0 * 106.0 / 1369.0;
    assert!((g.model_w - expected).abs() < 1e-9);
    assert_eq!(g.total_w, 1000.0);
    assert!((g.machine_w - 1000.0).abs() < 1e-9);
    assert_eq!(g.proof_w, 0.0);

    let svg = honesty_ledger_svg(&counts, PlateWidth::Wide);
    assert!(svg.contains("1,369"));
    assert!(svg.contains(">106<"));
    assert!(svg.contains("human_checked"));
    let narrow = honesty_ledger_svg(&counts, PlateWidth::Narrow);
    // Each variant owns its own stipple pattern id so a hidden twin can't break it.
    assert!(svg.contains("id=\"cand-stipple-wide\""));
    assert!(narrow.contains("id=\"cand-stipple-narrow\""));
    assert!(!narrow.contains("cand-stipple-wide"));

    let empty = honesty_geometry(&honesty_counts(&[]), 1000.0);
    assert_eq!(empty.model_w, 0.0);
    assert_eq!(empty.total_w, 0.0);
}

#[test]
fn delegation_narrow_plate_stacks_every_tier() {
    let tiers = vec![
        DelegationTier {
            pill: "01 · ACT · 법률".to_string(),
            metric: "165개 중앙 법령".to_string(),
            desc: "세무 & 관세".to_string(),
        },
        DelegationTier {
            pill: "02 · DECREE".to_string(),
            metric: "514개".to_string(),
            desc: "범위".to_string(),
        },
    ];
    let svg = delegation_tiers_narrow_svg(&tiers);
    assert!(svg.contains("viewBox=\"0 0 360 "));
    assert!(svg.contains("s1-svg--narrow"));
    assert!(svg.contains("01 · ACT · 법률"));
    assert!(svg.contains("02 · DECREE"));
    assert!(svg.contains("세무 &amp; 관세"));
    assert_eq!(svg.matches("<svg").count(), 1);
}
