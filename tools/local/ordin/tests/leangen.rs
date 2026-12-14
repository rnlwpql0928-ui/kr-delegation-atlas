//! `lean-gen` 전 과정: index → parse(--as-of 20261211) → central → lean-gen.
//! 실제 자료: 본보기 조례 둘(광진 2112919·광명 2187433)과 주차장법·시행령·시행규칙 웹 본문(upstream/central_web 사본).
//! 지어낸 자료: 「주차장법」 제999조(없는 조)를 인용하는 시험 조례 하나 — 실제 자료 셈과 섞지 않는다.
use lawpro_ordin::{read_jsonl, sha256};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const BIN: &str = env!("CARGO_BIN_EXE_lawpro-ordin");
const BANNED: [&str; 5] = ["sorry", "admit", "axiom", "unsafe", "native_decide"];

fn fx(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn tmp(tag: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lean-gen 시험 {tag}"));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).expect("tmp");
    p
}

fn run(args: &[&OsStr]) -> (bool, String, String) {
    let o = Command::new(BIN).args(args).output().expect("spawn");
    (
        o.status.success(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

fn ok(args: &[&OsStr]) -> String {
    let (s, out, err) = run(args);
    assert!(s, "{out}\n{err}");
    out
}

fn os(s: &str) -> &OsStr {
    OsStr::new(s)
}

/// 주차장법 셋: (HTML 사본, 이름, 종류, 법령ID, 시행일)
const CENTRAL: [(&str, &str, &str, &str, &str); 3] = [
    (
        "central_283743_20260828.html",
        "주차장법",
        "act",
        "001814",
        "20260828",
    ),
    (
        "central_288729_20260828.html",
        "주차장법 시행령",
        "decree",
        "004946",
        "20260828",
    ),
    (
        "central_288421_20260727.html",
        "주차장법 시행규칙",
        "rule",
        "008238",
        "20260727",
    ),
];

/// upstream(ordin_seq/<seq>/body.html) → index → parse → central 셋. 돌려줌: (data, central-data)
fn pipeline(root: &Path, bodies: &[(&str, String)]) -> (PathBuf, PathBuf) {
    let up = root.join("upstream");
    for (seq, html) in bodies {
        let d = up.join("ordin_seq").join(seq);
        fs::create_dir_all(&d).expect("dir");
        fs::write(d.join("body.html"), html).expect("body");
    }
    let index = root.join("ordin_index.jsonl");
    ok(&[
        os("index"),
        os("--upstream"),
        up.as_os_str(),
        os("--lg-codes"),
        fx("lg_codes.csv").as_os_str(),
        os("--out"),
        index.as_os_str(),
    ]);
    let mut map = String::new();
    for (file, name, kind, id, ef) in CENTRAL {
        let row = serde_json::json!({"law_name":name,"law_id":id,"kind":kind,"ef_yd":ef,
            "html_path":fx(file).to_string_lossy()});
        map.push_str(&format!("{row}\n"));
    }
    let map_path = root.join("central_map.jsonl");
    fs::write(&map_path, map).expect("map");
    let data = root.join("data");
    let s = ok(&[
        os("parse"),
        os("--upstream"),
        up.as_os_str(),
        os("--index"),
        index.as_os_str(),
        os("--out"),
        data.as_os_str(),
        os("--central"),
        map_path.as_os_str(),
        os("--as-of"),
        os("20261211"),
    ]);
    assert!(
        s.contains(&format!("parsed={} skipped=0 errors=0", bodies.len())),
        "{s}"
    );
    let central = root.join("central");
    for (file, _, kind, id, ef) in CENTRAL {
        let out = central.join(format!("{kind}_{id}_{ef}"));
        ok(&[
            os("central"),
            os("--html"),
            fx(file).as_os_str(),
            os("--kind"),
            os(kind),
            os("--law-id"),
            os(id),
            os("--ef-yd"),
            os(ef),
            os("--out"),
            out.as_os_str(),
        ]);
    }
    (data, central)
}

fn lean_gen(data: &Path, central: &Path, out: &Path, root: &Path, extra: &[&OsStr]) -> String {
    let mut args = vec![
        os("lean-gen"),
        os("--data"),
        data.as_os_str(),
        os("--central-data"),
        central.as_os_str(),
        os("--out"),
        out.as_os_str(),
        os("--root"),
        root.as_os_str(),
    ];
    args.extend_from_slice(extra);
    ok(&args)
}

/// 폴더 아래 모든 파일 → (상대 경로, SHA-256)
fn sha_tree(dir: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, d: &Path, acc: &mut BTreeMap<String, String>) {
        for e in fs::read_dir(d).expect("read_dir") {
            let p = e.expect("entry").path();
            if p.is_dir() {
                walk(base, &p, acc);
            } else {
                let rel = p
                    .strip_prefix(base)
                    .expect("rel")
                    .to_string_lossy()
                    .replace('\\', "/");
                acc.insert(rel, sha256(&fs::read(&p).expect("read")));
            }
        }
    }
    let mut acc = BTreeMap::new();
    walk(dir, dir, &mut acc);
    acc
}

fn lean_files(dir: &Path) -> Vec<(String, String)> {
    sha_tree(dir)
        .into_keys()
        .filter(|k| k.ends_with(".lean"))
        .map(|k| {
            let t = fs::read_to_string(dir.join(&k)).expect("lean");
            (k, t)
        })
        .collect()
}

fn summary(out: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(out.join("summary.json")).expect("summary"))
        .expect("json")
}

/// 실제 두 조례: basis 수 = 풀린 중앙 인용 수, faults 수 = 기계로 확정되는 못 풀린 중앙 인용 수.
/// 두 번 생성해 바이트가 같고, 금지 낱말이 없고, 남은 옛 생성 파일만 지운다.
#[test]
fn real_data_lean_gen_counts_and_determinism() {
    let root = tmp("real");
    let bodies = [
        (
            "2112919",
            fs::read_to_string(fx("ordin_2112919.html")).expect("gj"),
        ),
        (
            "2187433",
            fs::read_to_string(fx("ordin_2187433.html")).expect("gm"),
        ),
    ];
    let (data, central) = pipeline(&root, &bodies);
    let (out1, root1) = (
        root.join("run1").join("Gen"),
        root.join("run1").join("LawProLocal.lean"),
    );
    let (out2, root2) = (
        root.join("run2").join("Gen"),
        root.join("run2").join("LawProLocal.lean"),
    );
    let s1 = lean_gen(&data, &central, &out1, &root1, &[]);
    let s2 = lean_gen(&data, &central, &out2, &root2, &[]);
    assert!(
        s1.contains("lean-gen: files=") && s1.contains("ordinances=2"),
        "{s1}"
    );
    assert_eq!(s1, s2);
    assert_eq!(sha_tree(&root.join("run1")), sha_tree(&root.join("run2")));
    eprintln!("{s1}");

    let sum = summary(&out1);
    for o in sum["ordinances"].as_array().expect("ordinances") {
        let doc = o["doc_id"].as_str().expect("doc");
        let rel = match doc {
            d if d.contains(":2145180:") => "3040000/2145180/2112919_20260227",
            d if d.contains(":2158445:") => "3900000/2158445/2187433_20261116",
            d => panic!("모르는 조례 {d}"),
        };
        let edges = read_jsonl(&data.join("ordin").join(rel).join("edges.jsonl")).expect("edges");
        let central_edges: Vec<&Value> = edges
            .iter()
            .filter(|e| e["kind"] == "ordinance_basis")
            .collect();
        let resolved = central_edges
            .iter()
            .filter(|e| e["resolved"] == true)
            .count();
        let mech = central_edges
            .iter()
            .filter(|e| {
                matches!(
                    e["resolve_reason"].as_str(),
                    Some("no_article" | "no_subpath" | "deleted")
                ) && e["to"].as_str().is_some_and(|t| {
                    t.starts_with("KR:act:")
                        || t.starts_with("KR:decree:")
                        || t.starts_with("KR:rule:")
                })
            })
            .count();
        assert!(resolved > 0, "{doc}");
        assert_eq!(o["basis"], resolved, "{doc}");
        assert_eq!(o["faults"], mech, "{doc}");
    }
    let files = lean_files(&out1);
    let gj = &files
        .iter()
        .find(|(k, _)| k == "Ordin/O_3040000_2145180.lean")
        .expect("gj module")
        .1;
    // 광진 「법 제12조제6항」: 주차장법 2026-08-28 판 제12조제6항은 삭제 표시
    assert!(gj.contains(".refToInactive"), "{gj}");
    assert!(gj.contains(".inactive KR.Act_001814.s_12 \"6\""), "{gj}");
    assert!(gj.contains(
        "@source ordin lg=3040000 ordin_id=2145180 ordin_seq=2112919 ef_yd=20260227 article="
    ));
    assert!(
        files
            .iter()
            .any(|(k, t)| k.starts_with("Central/Act_001814")
                && t.contains("@source law_id=001814 mst=283743 ef_yd=20260828 article=12 "))
    );
    for (k, t) in &files {
        for w in BANNED {
            assert!(!t.contains(w), "{k}: {w}");
        }
    }
    let root_text = fs::read_to_string(&root1).expect("root");
    let lines: Vec<&str> = root_text.lines().collect();
    assert_eq!(lines[0], "import LawProLocal.Range");
    let mut sorted = lines[1..].to_vec();
    sorted.sort_unstable();
    assert_eq!(sorted, lines[1..].to_vec());
    assert!(lines.contains(&"import LawProLocal.Gen.Support"));
    assert!(lines.contains(&"import LawProLocal.Gen.Ordin.O_3900000_2158445"));
    assert_eq!(lines.len(), 1 + files.len());

    // 옛 생성 파일(머리에 표지)은 지우고, 손으로 쓴 파일은 남긴다
    let stale = out1.join("Ordin").join("O_old.lean");
    fs::write(&stale, format!("/-\n{}\n-/\n", lawpro_ordin::lean::MARKER)).expect("stale");
    let hand = out1.join("Ordin").join("Hand.lean");
    fs::write(&hand, "-- 손으로 쓴 파일\n").expect("hand");
    lean_gen(&data, &central, &out1, &root1, &[]);
    assert!(!stale.exists());
    assert!(hand.exists());
}

/// 지어낸 조례: 「주차장법」 제999조(없는 조)는 faults에 noArticle로 들어가고 basis에는 없다. 제1조는 basis.
/// 같은 실행에서 범위 모듈(--values·--chains)도 만든다.
#[test]
fn missing_article_999_is_a_fault_not_basis() {
    let root = tmp("999");
    let body = format!(
        r#"<html><body><input type="hidden" id="ordinNm" name="ordinNm" value="시험 주차장 조례" />
<input type="hidden" id="ordinSeq" name="ordinSeq" value="9100009" /><input type="hidden" id="ordinId" name="ordinId" value="9999990" />
<input type="hidden" id="ancYd" name="ancYd" value="20250101" /><input type="hidden" id="ancNo" name="ancNo" value="7" />
<div class="cont_top"><h2>시험 주차장 조례</h2><div class="subtit1">[시행 2025. 1. 1.] [서울특별시광진구조례 제7호, 2025. 1. 1., 일부개정]</div></div>
<div class="cont_subtit"><p>서울특별시 광진구(시험과), 02-000-0000</p></div>
<div class="pgroup">{}</div></body></html>"#,
        concat!(
            r#"<div class="lawcon"><p class="pty1_p2"> <input name="joNoList" type="checkbox" value="1:0" /> <span class="bl"><label>제1조(근거)</label></span> ① 「주차장법」 제999조에 따른 사항을 정한다. </p>"#,
            r#"<p class="pty1_de2_1">② 「주차장법」 제1조에 따른 사항을 정한다. </p></div>"#
        )
    );
    let (data, central) = pipeline(&root, &[("9100009", body)]);
    let chains = root.join("chains.csv");
    fs::write(
        &chains,
        "chain_id,upper_article_id,upper_node_id,range_op,range_lo,range_hi,range_unit,range_text\n\
         T_1,KR:act:001814:20260828#1,,scope,,1/2,ratio,\"2분의 1의 범위에서, 시험\"\n",
    )
    .expect("chains");
    let values = root.join("values.jsonl");
    fs::write(
        &values,
        "{\"chain_id\":\"T_1\",\"site\":\"KR:ordin:3040000:9999990:20250101#1-1\",\"num\":1,\"den\":2,\"quote\":\"2분의 1\",\"read_by\":\"machine\"}\n\
         {\"chain_id\":\"T_1\",\"site\":\"KR:ordin:3040000:9999990:20250101#1-2\",\"num\":3,\"den\":4,\"quote\":\"4분의 3\",\"read_by\":\"model\"}\n",
    )
    .expect("values");
    let out = root.join("Gen");
    let root_file = root.join("LawProLocal.lean");
    let s = lean_gen(
        &data,
        &central,
        &out,
        &root_file,
        &[
            os("--values"),
            values.as_os_str(),
            os("--chains"),
            chains.as_os_str(),
        ],
    );
    assert!(s.contains("ordinances=1") && s.contains("ranges=1"), "{s}");
    let sum = summary(&out);
    let o = &sum["ordinances"][0];
    assert_eq!(
        (o["basis"].as_u64(), o["faults"].as_u64()),
        (Some(1), Some(1)),
        "{s}"
    );
    let m = fs::read_to_string(out.join("Ordin").join("O_3040000_9999990.lean")).expect("module");
    assert!(m.contains(".danglingRef"), "{m}");
    assert!(m.contains(".noArticle KR.Act_001814.law \"999\""), "{m}");
    let basis = m
        .split("noncomputable def basis_")
        .nth(1)
        .expect("basis part");
    let basis = basis.split("theorem").next().expect("basis items");
    assert!(basis.contains("KR.Act_001814.s_1,"), "{basis}");
    assert!(!basis.contains("999"), "{basis}");
    assert!(!m.contains("s_999"));
    let c = fs::read_to_string(out.join("Central").join("Act_001814.lean")).expect("central");
    assert!(c.contains("noncomputable def s_1 : LawKr.Sec"));
    assert!(!c.contains("\"999\""));
    let r = fs::read_to_string(out.join("Range").join("C_T_1.lean")).expect("range");
    assert!(
        r.contains("def inside : List LawPro.LocalValue := [v_3040000_9999990]"),
        "{r}"
    );
    assert!(
        r.contains("def outside : List LawPro.LocalValue := [v_3040000_9999990_2]"),
        "{r}"
    );
    let root_text = fs::read_to_string(&root_file).expect("root");
    assert!(root_text.contains("import LawProLocal.Gen.Range.C_T_1\n"));
}

#[test]
fn lean_gen_failure_paths() {
    let root = tmp("fail");
    let empty = root.join("empty");
    fs::create_dir_all(empty.join("ordin")).expect("dir");
    let out = root.join("Gen");
    let base = |extra: &[&OsStr], central: &Path| {
        let mut args = vec![
            os("lean-gen"),
            os("--data"),
            empty.as_os_str(),
            os("--central-data"),
            central.as_os_str(),
            os("--out"),
            out.as_os_str(),
        ];
        args.extend_from_slice(extra);
        run(&args)
    };
    // 중앙 노드 폴더 없음
    let (good, _, err) = base(&[], &root.join("없는 폴더"));
    assert!(!good && err.contains("--central-data"), "{err}");
    // 자치법규 판 없음
    let (good, _, err) = base(&[], &root);
    assert!(!good && err.contains("자치법규 판이 하나도 없다"), "{err}");
    // --values만 줌
    let (good, _, err) = base(&[os("--values"), os("v.jsonl")], &root);
    assert!(!good && err.contains("--chains"), "{err}");
    // 모듈 이름 꼴이 아님
    let (good, _, err) = base(&[os("--module-prefix"), os("1bad.X")], &root);
    assert!(!good && err.contains("--module-prefix"), "{err}");
    assert!(!out.exists());
}
