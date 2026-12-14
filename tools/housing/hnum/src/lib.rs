//! 주택 법령 본문(legalize-kr 마크다운)에서 수 문턱 묶음(A)과 위임 범위(B)를 기계로 뽑아
//! Lean 자료·정리와 JSONL을 만든다. 법적 결론이 아니라 원문 근거가 달린 불일치 후보만 낸다.

#![forbid(unsafe_code)]

pub mod bracket;
pub mod doc;
pub mod emit;
pub mod num;
pub mod range;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "쓰는 법: hnum --legalize <kr 폴더> --bundle <bundle_counts.json> --lean-out <Lean 출력 폴더> --out-dir <JSONL 출력 폴더>";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub legalize: PathBuf,
    pub bundle: PathBuf,
    pub lean_out: PathBuf,
    pub out_dir: PathBuf,
}

/// 명령줄 인자를 읽는다. 모르는 인자·빠진 값은 오류.
pub fn parse_args(args: &[String]) -> Result<Config, String> {
    let mut legalize = None;
    let mut bundle = None;
    let mut lean_out = None;
    let mut out_dir = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let slot: &mut Option<PathBuf> = match a.as_str() {
            "--legalize" => &mut legalize,
            "--bundle" => &mut bundle,
            "--lean-out" => &mut lean_out,
            "--out-dir" => &mut out_dir,
            other => return Err(format!("모르는 인자 `{other}`. {USAGE}")),
        };
        let v = it
            .next()
            .ok_or_else(|| format!("`{a}` 뒤에 값이 없다. {USAGE}"))?;
        *slot = Some(PathBuf::from(v));
    }
    let need = |v: Option<PathBuf>, k: &str| v.ok_or_else(|| format!("`{k}`가 없다. {USAGE}"));
    Ok(Config {
        legalize: need(legalize, "--legalize")?,
        bundle: need(bundle, "--bundle")?,
        lean_out: need(lean_out, "--lean-out")?,
        out_dir: need(out_dir, "--out-dir")?,
    })
}

/// bundle_counts.json의 한 기록: `폴더/파일`과 판 id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleEntry {
    pub rel: String,
    pub doc_id: String,
}

/// bundle_counts.json을 읽어 처리할 파일 목록을 만든다(기록 순서 그대로).
pub fn read_bundle(text: &str) -> Result<Vec<BundleEntry>, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("bundle JSON을 읽지 못했다: {e}"))?;
    let recs = v
        .get("records")
        .and_then(|r| r.as_array())
        .ok_or_else(|| "bundle에 `records` 배열이 없다".to_string())?;
    let mut out = Vec::new();
    for (i, r) in recs.iter().enumerate() {
        let field = |k: &str| {
            r.get(k)
                .and_then(|x| x.as_str())
                .map(str::to_string)
                .ok_or_else(|| format!("bundle records[{i}]에 `{k}`가 없다"))
        };
        let folder = field("folder")?;
        let file = field("file")?;
        let doc_id = field("id")?;
        if !doc::valid_doc_id(&doc_id) {
            return Err(format!(
                "bundle records[{i}]의 id `{doc_id}`가 규격(KR:act|decree|rule:6자리:8자리)과 다르다"
            ));
        }
        out.push(BundleEntry {
            rel: format!("{folder}/{file}"),
            doc_id,
        });
    }
    if out.is_empty() {
        return Err("bundle records가 비어 있다".to_string());
    }
    Ok(out)
}

/// 목록의 파일을 모두 읽는다. 하나라도 못 읽으면 그 파일 이름을 담은 오류로 끝낸다.
pub fn load_docs(root: &Path, entries: &[BundleEntry]) -> Result<Vec<doc::Doc>, String> {
    entries
        .iter()
        .map(|e| {
            let text = fs::read_to_string(root.join(&e.rel))
                .map_err(|err| format!("{}: 읽지 못했다({err})", e.rel))?;
            doc::parse_doc(&e.rel, &e.doc_id, &text)
        })
        .collect()
}

/// 임시 파일에 쓴 뒤 이름을 바꾼다.
fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("out");
    let tmp = path.with_file_name(format!("{name}.part"));
    fs::write(&tmp, content).map_err(|e| format!("{}: 쓰지 못했다({e})", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("{}: 이름을 바꾸지 못했다({e})", path.display()))
}

/// 전체 실행: 읽기 → 묶음·위임 찾기 → Lean·JSONL 쓰기. 돌려주는 글은 숫자 요약이다.
pub fn run(cfg: &Config) -> Result<String, String> {
    let btext = fs::read_to_string(&cfg.bundle)
        .map_err(|e| format!("{}: 읽지 못했다({e})", cfg.bundle.display()))?;
    let entries = read_bundle(&btext)?;
    let docs = load_docs(&cfg.legalize, &entries)?;
    let mut groups = Vec::new();
    for d in &docs {
        for g in bracket::find_groups(d) {
            let a = bracket::analyze(&g);
            groups.push((g, a));
        }
    }
    let ranges = range::find_ranges(&docs);
    let em = emit::emit_all(&groups, &ranges)?;
    for dir in [&cfg.lean_out, &cfg.out_dir] {
        fs::create_dir_all(dir)
            .map_err(|e| format!("{}: 폴더를 만들지 못했다({e})", dir.display()))?;
    }
    for (name, content) in &em.lean_files {
        write_atomic(&cfg.lean_out.join(name), content)?;
    }
    write_atomic(&cfg.out_dir.join("h1_groups.jsonl"), &em.groups_jsonl)?;
    write_atomic(
        &cfg.out_dir.join("h1_candidates.jsonl"),
        &em.candidates_jsonl,
    )?;
    let mut s = String::new();
    let _ = writeln!(s, "files={}", docs.len());
    let _ = writeln!(s, "groups={}", groups.len());
    for (k, v) in &em.counts.a_status {
        let _ = writeln!(s, "A.status.{k}={v}");
    }
    for (k, v) in &em.counts.a_unit {
        let _ = writeln!(s, "A.unit.{k}={v}");
    }
    let _ = writeln!(s, "ranges={}", ranges.len());
    for (k, v) in &em.counts.b_status {
        let _ = writeln!(s, "B.status.{k}={v}");
    }
    let _ = writeln!(s, "candidates={}", em.counts.candidates);
    let names: Vec<&str> = em.lean_files.iter().map(|(n, _)| n.as_str()).collect();
    let _ = writeln!(s, "lean_files={}", names.join(","));
    Ok(s)
}
