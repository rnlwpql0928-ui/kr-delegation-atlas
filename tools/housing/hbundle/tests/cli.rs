//! 폴더 단위 시험: 정상 묶음, 실패 경로(앞머리 없음·날짜 오류·빈 폴더·인자 없음).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use hbundle::{build_bundle, Error};

fn fixture_root(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("hbundle 시험-{name}"));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("kr")).unwrap();
    fs::create_dir_all(root.join("commits")).unwrap();
    root
}

fn law(title: &str, kind: &str, id: &str, prom: &str, eff: &str, body: &str) -> String {
    format!(
        "---\n제목: {title}\n법령MST: 1\n법령ID: '{id}'\n법령구분: {kind}\n공포일자: {prom}\n공포번호: '1'\n시행일자: {eff}\n첨부파일: []\n---\n\n# {title}\n\n{body}\n## 부칙\n\n부칙 <제1호,2020.1.1>\n"
    )
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn builds_bundle_from_fixture_via_binary() {
    let root = fixture_root("ok");
    let kr = root.join("kr");
    let commits = root.join("commits");
    put(
        &kr.join("주택법/법률.md"),
        &law(
            "주택법",
            "법률",
            "001809",
            "2026-09-08",
            "2027-03-09",
            "##### 제1조 (목적)\n\n이 법은 대통령령으로 정하는 바에 따른다.\n\n##### 제2조\n\n삭제 <2020.1.1>\n",
        ),
    );
    put(
        &kr.join("주택법/시행령.md"),
        &law(
            "주택법 시행령",
            "대통령령",
            "002118",
            "2026-11-24",
            "2026-11-24",
            "##### 제1조 (목적)\n\n이 영은 법 제1조에 따른다.\n",
        ),
    );
    put(
        &commits.join("주택법__시행령.json"),
        r#"[{"commit":{"message":"대통령령: 주택법 시행령 (일부개정)\n\n공포일자: 2026-11-24\n공포번호: 36860\n법령MST: 291993"}},{"commit":{"message":"대통령령: 주택법 시행령 (타법개정)\n\n공포일자: 2020-01-01\n공포번호: 1\n법령MST: 2"}},{"sha":"x"}]"#,
    );
    let out = root.join("out/bundle.json");
    let status = Command::new(env!("CARGO_BIN_EXE_hbundle"))
        .arg("--legalize")
        .arg(&kr)
        .arg("--commits")
        .arg(&commits)
        .arg("--since")
        .arg("20211211")
        .arg("--out")
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(v["file_count"], 2);
    let recs = v["records"].as_array().unwrap();
    let act = recs.iter().find(|r| r["file"] == "법률.md").unwrap();
    assert_eq!(act["id"], "KR:act:001809:20270309");
    assert_eq!(act["articles_total"], 2);
    assert_eq!(act["articles_deleted"], 1);
    assert_eq!(act["articles_live"], 1);
    assert_eq!(act["commits_file_found"], false);
    assert!(act["revisions_since"].is_null());
    assert_eq!(act["delegation_phrases"]["대통령령으로 정하"]["count"], 1);
    let dec = recs.iter().find(|r| r["file"] == "시행령.md").unwrap();
    assert_eq!(dec["id"], "KR:decree:002118:20261124");
    let rev = &dec["revisions_since"];
    assert_eq!(rev["total"], 1);
    assert_eq!(rev["own"], 1);
    assert_eq!(rev["commits_listed"], 3);
    assert_eq!(rev["commits_unparsed"], 1);
    assert_eq!(rev["commits_oldest_date"], "20200101");
    assert_eq!(rev["commits_maybe_truncated"], false);
    let chain = &v["delegation_chain"][0];
    assert_eq!(chain["folder"], "주택법");
    assert_eq!(chain["decree_cites_act"]["cited"][0], "제1조");
    assert!(chain["rule_cites_act"].is_null());
    // 입력 경로는 출력에 들어가지 않는다.
    let text = fs::read_to_string(&out).unwrap();
    assert!(!text.contains(root.to_string_lossy().as_ref()));
}

#[test]
fn missing_front_matter_is_error_with_file_name() {
    let root = fixture_root("nofm");
    put(
        &root.join("kr/주택법/법률.md"),
        "# 주택법\n\n##### 제1조 (목적)\n",
    );
    let err = build_bundle(&root.join("kr"), &root.join("commits"), "20211211").unwrap_err();
    assert!(matches!(err, Error::NoFrontMatter { ref file } if file == "주택법/법률.md"));
    let output = Command::new(env!("CARGO_BIN_EXE_hbundle"))
        .arg("--legalize")
        .arg(root.join("kr"))
        .arg("--commits")
        .arg(root.join("commits"))
        .arg("--since")
        .arg("20211211")
        .arg("--out")
        .arg(root.join("out.json"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("법률.md"));
    assert!(!root.join("out.json").exists());
}

#[test]
fn malformed_date_is_error() {
    let root = fixture_root("baddate");
    put(
        &root.join("kr/주택법/법률.md"),
        &law(
            "주택법",
            "법률",
            "001809",
            "2026-13-45",
            "2027-03-09",
            "##### 제1조 (목적)\n\n본문\n",
        ),
    );
    let err = build_bundle(&root.join("kr"), &root.join("commits"), "20211211").unwrap_err();
    assert!(
        matches!(err, Error::BadDate { ref file, ref value } if file == "주택법/법률.md" && value == "2026-13-45")
    );
    let since = build_bundle(&root.join("kr"), &root.join("commits"), "2021-1").unwrap_err();
    assert!(matches!(since, Error::BadDate { .. }));
}

#[test]
fn malformed_commit_list_is_error() {
    let root = fixture_root("badjson");
    put(
        &root.join("kr/주택법/법률.md"),
        &law(
            "주택법",
            "법률",
            "001809",
            "2026-09-08",
            "2027-03-09",
            "##### 제1조 (목적)\n\n본문\n",
        ),
    );
    put(
        &root.join("commits/주택법__법률.json"),
        "{\"not\":\"array\"}",
    );
    let err = build_bundle(&root.join("kr"), &root.join("commits"), "20211211").unwrap_err();
    assert!(matches!(err, Error::Json { ref file, .. } if file == "주택법__법률.json"));
}

#[test]
fn empty_dir_is_error() {
    let root = fixture_root("empty");
    let err = build_bundle(&root.join("kr"), &root.join("commits"), "20211211").unwrap_err();
    assert!(matches!(err, Error::EmptyDir { .. }));
    let missing = build_bundle(&root.join("없음"), &root.join("commits"), "20211211").unwrap_err();
    assert!(matches!(missing, Error::NotDir { .. }));
}

#[test]
fn no_args_is_usage_error() {
    let output = Command::new(env!("CARGO_BIN_EXE_hbundle"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("사용법"));
    let bad = Command::new(env!("CARGO_BIN_EXE_hbundle"))
        .args(["--legalize", "a", "--since"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}
