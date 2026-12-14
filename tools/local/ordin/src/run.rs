//! 명령 넷의 파일 읽기·쓰기. 판단은 index·ordin·cite·resolve의 순수 함수에 맡긴다.
use crate::central::parse_central;
use crate::cite::{extract, find_alias_defs, is_ordinance_name};
use crate::html::scan;
use crate::index::{header_row, read_lg_codes, supersede};
use crate::ordin::parse_ordin;
use crate::resolve::{Central, MapRow, Own, build_edges, law_name, node_states, pick};
use crate::{Result, atomic_write, digits, read_jsonl, sha256, sv, write_json, write_jsonl};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub const BLOCK_RULE: &str = "concat_no_separator: 조 블록 글 = 조·항·호·목 노드 글을 문서 순서대로 구분 글자 없이 이은 글(spec/record.md §7). 주석 줄([제목개정 …]·〔본조신설 …〕)은 notes";

fn errors_path(out: &Path) -> PathBuf {
    let stem = out
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "ordin_index".to_owned());
    out.with_file_name(format!("{stem}_errors.jsonl"))
}

fn index_one(
    dir: &Path,
    name: &str,
    lg: &[crate::index::LgRow],
) -> std::result::Result<Value, String> {
    if !digits(name) {
        return Err("bad_dir_name".to_owned());
    }
    let bytes = fs::read(dir.join("body.html")).map_err(|e| format!("read_failed: {e}"))?;
    if bytes.is_empty() {
        return Err("empty_file".to_owned());
    }
    let text = String::from_utf8(bytes.clone()).map_err(|_| "not_utf8".to_owned())?;
    let doc = scan(&text).map_err(|e| format!("html_error: {e}"))?;
    header_row(&doc, name, &bytes, lg)
}

/// 명령 1. 돌려줌: (색인 줄 수, 오류 줄 수).
pub fn cmd_index(upstream: &Path, lg_csv: &Path, out: &Path) -> Result<(usize, usize)> {
    let lg = read_lg_codes(&fs::read_to_string(lg_csv)?)?;
    let root = upstream.join("ordin_seq");
    let mut dirs: Vec<(String, PathBuf)> = Vec::new();
    for e in fs::read_dir(&root).map_err(|e| format!("{}: {e}", root.display()))? {
        let e = e?;
        if e.file_type()?.is_dir() {
            dirs.push((e.file_name().to_string_lossy().into_owned(), e.path()));
        }
    }
    dirs.sort();
    let mut rows = Vec::new();
    let mut errors = Vec::new();
    for (name, dir) in &dirs {
        match index_one(dir, name, &lg) {
            Ok(row) => rows.push(row),
            Err(reason) => errors.push(json!({"ordin_seq":name,"reason":reason})),
        }
    }
    supersede(&mut rows);
    rows.sort_by_key(|r| {
        (
            sv(r, "ordin_seq").parse::<u64>().unwrap_or(u64::MAX),
            sv(r, "ordin_seq"),
        )
    });
    write_jsonl(out, &rows)?;
    write_jsonl(&errors_path(out), &errors)?;
    Ok((rows.len(), errors.len()))
}

pub fn read_central_map(path: &Path) -> Result<Vec<MapRow>> {
    let base = path.parent().unwrap_or(Path::new("."));
    let mut out = Vec::new();
    for (n, row) in read_jsonl(path)?.iter().enumerate() {
        let field = |k: &str| -> Result<String> {
            row[k]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("{}:{}: {k} 칸이 없다", path.display(), n + 1).into())
        };
        let html = field("html_path")?;
        let html_path = if html.is_empty() || Path::new(&html).is_absolute() {
            html
        } else {
            base.join(&html).to_string_lossy().into_owned()
        };
        out.push(MapRow {
            law_name: field("law_name")?,
            law_id: field("law_id")?,
            kind: field("kind")?,
            ef_yd: field("ef_yd")?,
            html_path,
        });
    }
    Ok(out)
}

fn load_central(row: &MapRow) -> Result<Central> {
    if row.html_path.is_empty() {
        return Ok(Central::NotFetched("no_html_path"));
    }
    let p = Path::new(&row.html_path);
    if !p.is_file() {
        return Ok(Central::NotFetched("html_missing"));
    }
    let html = fs::read_to_string(p)?;
    let file = p
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    let parsed = parse_central(&html, &row.kind, &row.law_id, &row.ef_yd, &file)?;
    Ok(Central::Fetched {
        doc_id: format!("KR:{}:{}:{}", row.kind, row.law_id, row.ef_yd),
        nodes: node_states(&parsed.nodes),
    })
}

type CentralCache = BTreeMap<(String, String, String), Central>;

fn lookup_central(
    map: &[MapRow],
    name: &str,
    as_of: &str,
    cache: &mut CentralCache,
    errors: &mut Vec<Value>,
) -> Central {
    let Some(row) = pick(map, name, as_of) else {
        return Central::NotFetched(if map.iter().any(|r| r.law_name == name) {
            "no_version_on_or_before_as_of"
        } else {
            "not_in_central_map"
        });
    };
    let key = (row.kind.clone(), row.law_id.clone(), row.ef_yd.clone());
    if let Some(c) = cache.get(&key) {
        return c.clone();
    }
    let c = load_central(row).unwrap_or_else(|e| {
        errors.push(json!({"law_name":name,"html_path":row.html_path,"reason":format!("central_load_failed: {e}")}));
        Central::NotFetched("central_load_failed")
    });
    cache.insert(key, c.clone());
    c
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ParseSummary {
    pub parsed: usize,
    pub skipped: usize,
    pub errors: usize,
}

fn count_by(rows: &[Value], key: &str) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for r in rows {
        *m.entry(sv(r, key)).or_default() += 1;
    }
    m
}

/// 명령 2. `as_of`(YYYYMMDD): 중앙 판 고르기 기준일 — 이날 이하에서 시행일이 가장 늦은 판을 쓴다.
pub fn cmd_parse(
    upstream: &Path,
    index: &Path,
    out_root: &Path,
    central_map: Option<&Path>,
    as_of: &str,
) -> Result<ParseSummary> {
    let rows = read_jsonl(index)?;
    let map = match central_map {
        Some(p) => read_central_map(p)?,
        None => Vec::new(),
    };
    let mut cache = CentralCache::new();
    let mut errors = Vec::new();
    let mut sum = ParseSummary::default();
    for row in &rows {
        let (Some(doc_id), Some(lg)) = (row["doc_id"].as_str(), row["lg_code"].as_str()) else {
            sum.skipped += 1;
            continue;
        };
        let (seq, id, ef) = (sv(row, "ordin_seq"), sv(row, "ordin_id"), sv(row, "ef_yd"));
        let fail = |reason: String| json!({"ordin_seq":seq,"doc_id":doc_id,"reason":reason});
        let body = upstream.join("ordin_seq").join(&seq).join("body.html");
        let bytes = match fs::read(&body) {
            Ok(b) => b,
            Err(e) => {
                errors.push(fail(format!("read_failed: {e}")));
                continue;
            }
        };
        if sha256(&bytes) != sv(row, "sha256") {
            errors.push(fail("sha256_mismatch_with_index".to_owned()));
            continue;
        }
        let html = match String::from_utf8(bytes) {
            Ok(h) => h,
            Err(_) => {
                errors.push(fail("not_utf8".to_owned()));
                continue;
            }
        };
        let parsed = match parse_ordin(&html, doc_id, "body.html") {
            Ok(p) => p,
            Err(e) => {
                errors.push(fail(format!("html_error: {e}")));
                continue;
            }
        };
        let defs = find_alias_defs(&parsed.frags);
        let mentions = extract(&parsed.frags, &defs);
        let own_nodes = node_states(&parsed.nodes);
        let mut table = BTreeMap::new();
        for m in &mentions {
            if let Some(Ok(name)) = law_name(m, &defs)
                && !is_ordinance_name(&name)
                && !table.contains_key(&name)
            {
                let c = lookup_central(&map, &name, as_of, &mut cache, &mut errors);
                table.insert(name, c);
            }
        }
        let own = Own {
            doc_id,
            title: &parsed.title,
            nodes: &own_nodes,
        };
        let edges = build_edges(&parsed.frags, &mentions, &defs, &own, &table);
        let unresolved: Vec<Value> = edges
            .iter()
            .filter(|e| e["resolved"] == false)
            .map(|e| {
                json!({"from":e["from"],"to":e["to"],"kind":e["kind"],"evidence":e["evidence"],
                    "evidence_context":e["evidence_context"],
                    "resolve_reason":e["resolve_reason"],"target_label":e["target_label"],"note":e["note"]})
            })
            .collect();
        let aliases: Vec<Value> = defs
            .iter()
            .map(|d| {
                json!({"alias":d.alias,"law":d.law,
                    "node":parsed.frags.get(d.frag).map(|f| f.node.as_str())})
            })
            .collect();
        let dir = out_root
            .join("ordin")
            .join(lg)
            .join(&id)
            .join(format!("{seq}_{ef}"));
        write_jsonl(&dir.join("nodes.jsonl"), &parsed.nodes)?;
        write_jsonl(&dir.join("edges.jsonl"), &edges)?;
        write_jsonl(&dir.join("unresolved.jsonl"), &unresolved)?;
        write_jsonl(&dir.join("unparsed.jsonl"), &parsed.unparsed)?;
        let meta = json!({
            "doc_id": doc_id, "doc_kind": "ordin", "ordin_seq": seq, "ordin_id": id, "lg_code": lg,
            "lg_name": row["lg_name"], "title": parsed.title, "kind": row["kind"], "ef_yd": ef, "as_of": as_of,
            "input_file": "body.html", "input_sha256": row["sha256"], "block_rule": BLOCK_RULE,
            "articles": parsed.blocks.len(), "nodes": parsed.nodes.len(), "edges": edges.len(),
            "unresolved": unresolved.len(), "unparsed": parsed.unparsed.len(),
            "edges_by_kind": count_by(&edges, "kind"), "edges_by_reason": count_by(&edges, "resolve_reason"),
            "aliases": aliases, "addenda_lines": parsed.addenda, "headings": parsed.headings,
            "diagnostics": parsed.diagnostics
        });
        write_json(&dir.join("meta.json"), &meta)?;
        sum.parsed += 1;
    }
    write_jsonl(&out_root.join("ordin_parse_errors.jsonl"), &errors)?;
    sum.errors = errors.len();
    Ok(sum)
}

/// 명령 3.
pub fn cmd_central(html: &Path, kind: &str, law_id: &str, ef: &str, out: &Path) -> Result<Value> {
    let text = fs::read_to_string(html)?;
    let file = html
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    let parsed = parse_central(&text, kind, law_id, ef, &file)?;
    parsed.write(out)?;
    Ok(parsed.meta)
}

fn walk(dir: &Path, acc: &mut Vec<PathBuf>) -> Result<()> {
    let mut entries = Vec::new();
    for e in fs::read_dir(dir)? {
        entries.push(e?.path());
    }
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, acc)?;
        } else if p.file_name().is_some_and(|f| f == "edges.jsonl") {
            acc.push(p);
        }
    }
    Ok(())
}

pub fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

pub const CITES_HEADER: &str =
    "from,to,kind,resolved,resolve_reason,evidence,target_label,ordin_doc_id,lg_code";

/// 명령 4. 돌려줌: resolve_reason별 수.
pub fn cmd_cites(data: &Path, out: &Path) -> Result<BTreeMap<String, usize>> {
    let mut files = Vec::new();
    let root = data.join("ordin");
    if root.is_dir() {
        walk(&root, &mut files)?;
    }
    let mut csv = format!("{CITES_HEADER}\n");
    let mut counts = BTreeMap::new();
    for f in &files {
        let meta: Value =
            serde_json::from_str(&fs::read_to_string(f.with_file_name("meta.json"))?)?;
        for e in read_jsonl(f)? {
            let cells = [
                sv(&e, "from"),
                sv(&e, "to"),
                sv(&e, "kind"),
                e["resolved"].as_bool().unwrap_or(false).to_string(),
                sv(&e, "resolve_reason"),
                sv(&e, "evidence"),
                sv(&e, "target_label"),
                sv(&meta, "doc_id"),
                sv(&meta, "lg_code"),
            ];
            let line: Vec<String> = cells.iter().map(|c| csv_field(c)).collect();
            csv.push_str(&line.join(","));
            csv.push('\n');
            *counts.entry(sv(&e, "resolve_reason")).or_default() += 1;
        }
    }
    atomic_write(out, csv.as_bytes())?;
    Ok(counts)
}
