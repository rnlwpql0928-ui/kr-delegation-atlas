use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bfscan"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .expect("binary runs")
}

#[test]
fn missing_file_exits_2() {
    let o = run(&["items", "testdata/no_such_file.txt"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty());
    assert!(String::from_utf8_lossy(&o.stderr).contains("cannot read"));
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(run(&[]).status.code(), Some(2));
    assert_eq!(run(&["frobnicate"]).status.code(), Some(2));
    assert_eq!(run(&["items"]).status.code(), Some(2));
    assert_eq!(
        run(&["quotes", "testdata/lean/Install.lean"]).status.code(),
        Some(2)
    );
    assert_eq!(
        run(&[
            "names",
            "testdata/fire_decree_bp7.txt",
            "--renames",
            "testdata/renames.tsv",
            "--as-of",
            "2026"
        ])
        .status
        .code(),
        Some(2)
    );
}

#[test]
fn items_on_real_text_exits_0() {
    let o = run(&["items", "testdata/fire_decree_bp7.txt"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8(o.stdout).expect("utf8");
    assert!(out.lines().all(|l| l.starts_with("{\"path\":")));
    assert!(out.contains("\"path\":\"비고.2\""));
}

#[test]
fn names_text_json_reports_item_index() {
    let o = run(&[
        "names",
        "--text-json",
        "testdata/fixtures/names_items.json",
        "--renames",
        "testdata/renames.tsv",
        "--as-of",
        "20240101",
    ]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8(o.stdout).expect("utf8");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("{\"item\":0,") && lines[0].contains("\"flag\":\"valid_then\""));
    assert!(
        lines[1].starts_with("{\"item\":2,")
            && lines[1].contains("매장문화재 보호 및 조사에 관한 법률")
    );
}

#[test]
fn cites_cli_reports_unknown_with_item_and_summary() {
    let o = run(&[
        "cites",
        "--text-json",
        "testdata/fixtures/cites_items.json",
        "--known",
        "testdata/fixtures/cites_known.txt",
    ]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout);
    let rows: Vec<&str> = out.lines().collect();
    assert_eq!(rows.len(), 2);
    assert!(rows[0].starts_with("{\"item\":1,\"line\":1,"));
    assert!(rows[0].contains("\"status\":\"unknown\""));
    assert!(rows[1].contains("\"summary\":true"));
    assert!(rows[1].contains("\"unknown\":1"));
    // The summary adds up every per-text count, including the unmarked body count.
    assert!(rows[1].contains("\"unknown_body\":1,\"unknown_body_unmarked\":1,"));
}

#[test]
fn cites_cli_usage_errors_exit_2() {
    assert_eq!(
        run(&["cites", "testdata/fire_decree_bp7.txt"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        run(&[
            "cites",
            "testdata/fire_decree_bp7.txt",
            "--html",
            "x.html",
            "--known",
            "testdata/fixtures/cites_known.txt"
        ])
        .status
        .code(),
        Some(2)
    );
}

#[test]
fn organs_and_dates_cli_catch_r12_and_r13() {
    let o12 = run(&[
        "organs",
        "--text-json",
        "testdata/f4/R12.old.json",
        "--rules",
        "testdata/organ_rules.tsv",
        "--as-of",
        "20260701",
    ]);
    assert_eq!(o12.status.code(), Some(0));
    let out12 = String::from_utf8_lossy(&o12.stdout);
    assert!(out12.contains("\"flag\":\"stale\"") && out12.contains("통합특별시장"));

    let o12_new = run(&[
        "organs",
        "--text-json",
        "testdata/f4/R12.new.json",
        "--rules",
        "testdata/organ_rules.tsv",
        "--as-of",
        "20260701",
    ]);
    assert_eq!(o12_new.status.code(), Some(0));
    assert!(o12_new.stdout.is_empty());

    let o13 = run(&[
        "dates",
        "--text-json",
        "testdata/f4/R13.old.json",
        "--as-of",
        "20230307",
    ]);
    assert_eq!(o13.status.code(), Some(0));
    let out13 = String::from_utf8_lossy(&o13.stdout);
    assert!(out13.contains("\"date\":\"20221201\"") && out13.contains("\"flag\":\"expired\""));

    let o13_new = run(&[
        "dates",
        "--text-json",
        "testdata/f4/R13.new.json",
        "--as-of",
        "20230307",
    ]);
    assert_eq!(o13_new.status.code(), Some(0));
    assert!(o13_new.stdout.is_empty());
}
