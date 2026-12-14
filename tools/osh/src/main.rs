#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use oshscan::{
    analyze, id::validate_node_id, load_corpus, load_gov_html, load_manifest, render_bundle_counts,
    render_candidates_csv, render_candidates_jsonl, render_scan_summary, write_atomic, GovDoc,
};

const USAGE: &str = "usage:
  oshscan scan --manifest <manifest.json> --gov <gov.html> --gov-ef <YYYYMMDD> --out-dir <dir> [--today YYYYMMDD] [--subset]
  oshscan bundle --manifest <manifest.json> --out <bundle_counts.json>
  oshscan validate-id <node_id>";

fn parse_opts(args: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        let key = &args[i];
        if !key.starts_with("--") {
            return Err(format!("unexpected argument: {key}"));
        }
        if key == "--subset" {
            map.insert(key.clone(), "true".to_string());
            i += 1;
            continue;
        }
        let val = args
            .get(i + 1)
            .ok_or_else(|| format!("missing value for {key}"))?;
        map.insert(key.clone(), val.clone());
        i += 2;
    }
    Ok(map)
}

fn run(args: Vec<String>) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).ok_or(USAGE)?;
    match cmd {
        "validate-id" => {
            let nid = args.get(1).ok_or("missing <node_id>")?;
            validate_node_id(nid)?;
            println!("OK {nid}");
            Ok(())
        }
        "bundle" => {
            let opts = parse_opts(&args[1..])?;
            let manifest = PathBuf::from(opts.get("--manifest").ok_or("missing --manifest")?);
            let out = PathBuf::from(opts.get("--out").ok_or("missing --out")?);
            let entries = load_manifest(&manifest)?;
            let gov = GovDoc {
                ef_yd: "20261002".to_string(),
                body: String::new(),
                buchik: String::new(),
            };
            let corpus = load_corpus(&entries, gov)?;
            let rendered = render_bundle_counts(&corpus.docs);
            write_atomic(&out, &rendered)?;
            println!("wrote {} ({} docs)", out.display(), corpus.docs.len());
            Ok(())
        }
        "scan" => {
            let opts = parse_opts(&args[1..])?;
            let manifest = PathBuf::from(opts.get("--manifest").ok_or("missing --manifest")?);
            let gov_path = PathBuf::from(opts.get("--gov").ok_or("missing --gov")?);
            let gov_ef = opts.get("--gov-ef").map_or("20261002", String::as_str);
            let out_dir = PathBuf::from(opts.get("--out-dir").ok_or("missing --out-dir")?);
            let today: u32 = opts
                .get("--today")
                .map_or("20261214", String::as_str)
                .parse()
                .map_err(|e| format!("invalid --today: {e}"))?;
            let subset = opts.contains_key("--subset");

            let entries = load_manifest(&manifest)?;
            let gov = load_gov_html(&gov_path, gov_ef)?;
            let corpus = load_corpus(&entries, gov)?;
            let report = analyze(&corpus, today, !subset)?;

            let jsonl = render_candidates_jsonl(&report.candidates)?;
            let csv = render_candidates_csv(&report.candidates);
            let summary = render_scan_summary(&report, today);

            write_atomic(&out_dir.join("candidates.jsonl"), &jsonl)?;
            write_atomic(&out_dir.join("candidates.csv"), &csv)?;
            write_atomic(&out_dir.join("scan_summary.json"), &summary)?;

            println!(
                "scan complete: docs={} candidates={} resolved_refs={}",
                corpus.docs.len(),
                report.candidates.len(),
                report.stats.resolved
            );
            Ok(())
        }
        other => Err(format!("unknown subcommand: {other}\n{USAGE}")),
    }
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("oshscan: {e}");
            ExitCode::FAILURE
        }
    }
}
