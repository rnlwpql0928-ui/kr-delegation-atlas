//! CLI entry point for `lawpro-hwp`.

#![forbid(unsafe_code)]

use lawpro_hwp::lean_gen::{generate_hwp_core_lean, generate_hwp_tables_lean};
use lawpro_hwp::model::{ManifestEntry, TableCellRecord};
use lawpro_hwp::table::sha256_hex;
use lawpro_hwp::{parse_bytes, parse_manifest, render_csv};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  lawpro-hwp parse --repo-root <dir> --manifest <json> --out-jsonl <path> --out-csv <path> --out-summary <path>
  lawpro-hwp lean-gen --tables <jsonl> --out-dir <lean_local_dir>
  lawpro-hwp inspect --file <path>";

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("rename {}: {e}", path.display()))
}

fn parse_opts(args: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    let mut i = 0usize;
    while i < args.len() {
        let k = &args[i];
        if !k.starts_with("--") {
            return Err(format!("unexpected arg: {k}"));
        }
        let v = args
            .get(i + 1)
            .ok_or_else(|| format!("missing value for {k}"))?;
        if map.insert(k.clone(), v.clone()).is_some() {
            return Err(format!("duplicate option: {k}"));
        }
        i += 2;
    }
    Ok(map)
}

fn req_opt(opts: &BTreeMap<String, String>, key: &str) -> Result<String, String> {
    opts.get(key)
        .cloned()
        .ok_or_else(|| format!("missing required option {key}"))
}

fn run_parse(opts: &BTreeMap<String, String>) -> Result<(), String> {
    let repo_root = PathBuf::from(req_opt(opts, "--repo-root")?);
    let manifest_path = PathBuf::from(req_opt(opts, "--manifest")?);
    let out_jsonl = PathBuf::from(req_opt(opts, "--out-jsonl")?);
    let out_csv = PathBuf::from(req_opt(opts, "--out-csv")?);
    let out_summary = PathBuf::from(req_opt(opts, "--out-summary")?);

    let manifest_bytes = fs::read(&manifest_path)
        .map_err(|e| format!("read manifest {}: {e}", manifest_path.display()))?;
    let entries: Vec<ManifestEntry> = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| format!("invalid manifest JSON: {e}"))?;

    let (records, summaries) = parse_manifest(&repo_root, &entries)?;

    let mut jsonl = String::new();
    for rec in &records {
        let line = serde_json::to_string(rec).map_err(|e| format!("json serialize: {e}"))?;
        jsonl.push_str(&line);
        jsonl.push('\n');
    }
    let csv = render_csv(&records);

    write_atomic(&out_jsonl, jsonl.as_bytes())?;
    write_atomic(&out_csv, csv.as_bytes())?;

    let total_parsed: usize = summaries.iter().map(|s| s.parsed_count).sum();
    let total_merged: usize = summaries.iter().map(|s| s.merged_header_count).sum();
    let total_review: usize = summaries.iter().map(|s| s.review_count).sum();
    let total_unparsed: usize = summaries.iter().map(|s| s.unparsed_count).sum();
    let total_numeric: usize = summaries.iter().map(|s| s.numeric_values_count).sum();

    let summary_obj = serde_json::json!({
        "files_total": summaries.len(),
        "cells_total": records.len(),
        "parsed_count": total_parsed,
        "merged_header_count": total_merged,
        "review_count": total_review,
        "unparsed_count": total_unparsed,
        "numeric_values_count": total_numeric,
        "tables_jsonl_sha256": sha256_hex(jsonl.as_bytes()),
        "tables_csv_sha256": sha256_hex(csv.as_bytes()),
        "human_checked": false,
        "model_reviewed": false,
        "files": summaries,
    });
    let sum_str = serde_json::to_string_pretty(&summary_obj)
        .map_err(|e| format!("summary json: {e}"))?
        + "\n";
    write_atomic(&out_summary, sum_str.as_bytes())?;

    println!(
        "files={} cells={} parsed={} merged_header={} review={} unparsed={} numeric={} jsonl_sha256={}",
        summaries.len(),
        records.len(),
        total_parsed,
        total_merged,
        total_review,
        total_unparsed,
        total_numeric,
        sha256_hex(jsonl.as_bytes()),
    );
    Ok(())
}

fn run_lean_gen(opts: &BTreeMap<String, String>) -> Result<(), String> {
    let tables_path = PathBuf::from(req_opt(opts, "--tables")?);
    let out_dir = PathBuf::from(req_opt(opts, "--out-dir")?);

    let text = fs::read_to_string(&tables_path)
        .map_err(|e| format!("read {}: {e}", tables_path.display()))?;
    let mut records = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let rec: TableCellRecord = serde_json::from_str(trimmed)
            .map_err(|e| format!("tables.jsonl line {}: {e}", idx + 1))?;
        records.push(rec);
    }

    let core_lean = generate_hwp_core_lean();
    let gen_lean = generate_hwp_tables_lean(&records)?;

    let core_path = out_dir.join("LawProLocal").join("Hwp.lean");
    let gen_path = out_dir
        .join("LawProLocal")
        .join("Gen")
        .join("HwpTables.lean");
    write_atomic(&core_path, core_lean.as_bytes())?;
    write_atomic(&gen_path, gen_lean.as_bytes())?;

    println!(
        "hwp_core_sha256={} hwp_tables_sha256={}",
        sha256_hex(core_lean.as_bytes()),
        sha256_hex(gen_lean.as_bytes()),
    );
    Ok(())
}

fn run_inspect(opts: &BTreeMap<String, String>) -> Result<(), String> {
    let file = PathBuf::from(req_opt(opts, "--file")?);
    let bytes = fs::read(&file).map_err(|e| format!("read {}: {e}", file.display()))?;
    let doc = parse_bytes(&bytes)?;
    println!(
        "format={} sha256={} paragraphs={} tables={}",
        doc.format.as_str(),
        sha256_hex(&bytes),
        doc.paragraphs.len(),
        doc.tables.len()
    );
    for t in &doc.tables {
        println!(
            "  table#{} {}x{} cells={}",
            t.table_idx,
            t.nrows,
            t.ncols,
            t.cells.len()
        );
        for c in t.cells.iter().take(12) {
            println!(
                "    ({},{}) span={}x{} nested={} {:?}",
                c.row, c.col, c.row_span, c.col_span, c.has_nested_table, c.text
            );
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((cmd, rest)) = args.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let opts = match parse_opts(rest) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("lawpro-hwp: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let res = match cmd.as_str() {
        "parse" => run_parse(&opts),
        "lean-gen" => run_lean_gen(&opts),
        "inspect" => run_inspect(&opts),
        other => Err(format!("unknown subcommand: {other}\n{USAGE}")),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lawpro-hwp: {e}");
            ExitCode::from(1)
        }
    }
}
