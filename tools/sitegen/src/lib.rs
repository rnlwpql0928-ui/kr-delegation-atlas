#![forbid(unsafe_code)]

pub mod csv;
pub mod html;
pub mod ids;
pub mod ingest;
pub mod json;
pub mod model;
pub mod plates;
pub mod render;
pub mod sha256;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::json::Json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedShaReport {
    pub verified_tracked_refs: usize,
    pub untracked_upstream_refs: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildReceipt {
    pub files_written: usize,
    pub total_bytes: usize,
    pub tree_sha256: String,
    pub warnings: Vec<String>,
}

const TRACKED_PREFIXES: [&str; 5] = ["domains/", "results/", "lean/", "spec/", "tools/"];

pub fn build_site(root: &Path, out_dir: &Path) -> Result<BuildReceipt, String> {
    let sha_report = verify_tracked_repo_shas(root).map_err(|errs| {
        format!(
            "tracked repo SHA-256 verification failed ({} errors):\n{}",
            errs.len(),
            errs.join("\n")
        )
    })?;
    let mut data = ingest::ingest_repo(root)?;
    data.tracked_source_refs_verified = sha_report.verified_tracked_refs;
    data.untracked_upstream_refs_recorded = sha_report.untracked_upstream_refs;
    let files = render::render_all_files(&data).map_err(|e| format!("plate render failed: {e}"))?;
    if let Err(errs) = verify_generated_files(&files) {
        return Err(format!(
            "generated site failed internal gates:\n{}",
            errs.join("\n")
        ));
    }

    let mut total_bytes = 0usize;
    for (rel, content) in &files {
        let dest = out_dir.join(rel);
        write_atomic(&dest, content.as_bytes())?;
        total_bytes += content.len();
    }

    let tree_sha256 = compute_map_tree_sha256(&files);
    Ok(BuildReceipt {
        files_written: files.len(),
        total_bytes,
        tree_sha256,
        warnings: data.warnings,
    })
}

pub fn check_site(root: &Path, out_dir: &Path) -> Result<BuildReceipt, String> {
    let sha_report = verify_tracked_repo_shas(root).map_err(|errs| {
        format!(
            "tracked repo SHA-256 verification failed ({} errors):\n{}",
            errs.len(),
            errs.join("\n")
        )
    })?;

    let disk_build_path = out_dir.join("data/build.json");
    let disk_build_raw = fs::read_to_string(&disk_build_path).map_err(|e| {
        format!(
            "site check failed: missing or unreadable {}: {e}",
            disk_build_path.display()
        )
    })?;
    if let Err(errs) = verify_build_inputs_on_disk(root, &disk_build_raw) {
        return Err(format!(
            "site check failed on tracked disk inputs ({} errors):\n{}",
            errs.len(),
            errs.join("\n")
        ));
    }

    let disk_map_path = out_dir.join("data/map.json");
    let disk_map_raw = fs::read_to_string(&disk_map_path).map_err(|e| {
        format!(
            "site check failed: missing or unreadable {}: {e}",
            disk_map_path.display()
        )
    })?;
    verify_map_json(&disk_map_raw)?;

    let mut data = ingest::ingest_repo(root)?;
    data.tracked_source_refs_verified = sha_report.verified_tracked_refs;
    data.untracked_upstream_refs_recorded = sha_report.untracked_upstream_refs;
    let files = render::render_all_files(&data).map_err(|e| format!("plate render failed: {e}"))?;
    if let Err(errs) = verify_generated_files(&files) {
        return Err(format!(
            "generated site failed internal gates:\n{}",
            errs.join("\n")
        ));
    }

    let mut mismatches = Vec::new();
    let mut total_bytes = 0usize;
    for (rel, expected) in &files {
        total_bytes += expected.len();
        let dest = out_dir.join(rel);
        match fs::read(&dest) {
            Ok(actual) => {
                if actual != expected.as_bytes() {
                    mismatches.push(format!("content mismatch: {rel}"));
                }
            }
            Err(e) => mismatches.push(format!("missing output {rel}: {e}")),
        }
    }

    if !mismatches.is_empty() {
        return Err(format!(
            "site check failed ({} mismatches):\n{}",
            mismatches.len(),
            mismatches.join("\n")
        ));
    }

    let tree_sha256 = compute_map_tree_sha256(&files);
    Ok(BuildReceipt {
        files_written: files.len(),
        total_bytes,
        tree_sha256,
        warnings: data.warnings,
    })
}

pub fn normalize_repo_rel_path(raw: &str) -> Result<Option<String>, String> {
    let norm = raw.trim().replace('\\', "/");
    if norm.is_empty() || norm.starts_with("http://") || norm.starts_with("https://") {
        return Ok(None);
    }
    if norm.starts_with('/') {
        return Err(format!("absolute path rejected: {raw}"));
    }
    let bytes = norm.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(format!("drive-prefixed path rejected: {raw}"));
    }
    let path_part = match norm.split_once(':') {
        Some((p, _)) => p.trim(),
        None => norm.as_str(),
    };
    if path_part.is_empty() {
        return Ok(None);
    }
    let mut parts: Vec<String> = Vec::new();
    for comp in Path::new(path_part).components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                return Err(format!("parent traversal '..' rejected: {raw}"));
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!("root/prefix path rejected: {raw}"));
            }
            Component::Normal(seg) => {
                let s = seg
                    .to_str()
                    .ok_or_else(|| format!("non-UTF-8 path segment rejected: {raw}"))?;
                if !s.is_empty() {
                    parts.push(s.to_string());
                }
            }
        }
    }
    if parts.is_empty() {
        return Ok(None);
    }
    Ok(Some(parts.join("/")))
}

fn is_allowed_untracked_source_path(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    if lower.starts_with(concat!("up", "stream/"))
        || lower.starts_with("src/exam/")
        || lower.starts_with("asof/")
    {
        return true;
    }
    let allowed_exts = [
        ".html", ".htm", ".md", ".xml", ".txt", ".json", ".pdf", ".hwp",
    ];
    let has_allowed_ext = allowed_exts.iter().any(|ext| lower.ends_with(ext));
    if !has_allowed_ext {
        return false;
    }
    let segs: Vec<&str> = rel.split('/').collect();
    if segs.len() == 1 {
        return true;
    }
    if segs.len() == 2 && !segs[0].starts_with('.') && !segs[0].contains('.') {
        return true;
    }
    false
}

fn check_disk_sha_pair(
    root: &Path,
    origin: &str,
    raw_path: &str,
    sha: &str,
    errs: &mut Vec<String>,
    report: &mut TrackedShaReport,
) {
    let sha_trimmed = sha.trim();
    let rel = match normalize_repo_rel_path(raw_path) {
        Ok(Some(p)) => p,
        Ok(None) => {
            if !sha_trimmed.is_empty() {
                errs.push(format!("{origin}: SHA-256 present with empty source path"));
            }
            return;
        }
        Err(reason) => {
            errs.push(format!("{origin}: {reason}"));
            return;
        }
    };
    let rel_lower = rel.to_ascii_lowercase();
    if TRACKED_PREFIXES.iter().any(|p| rel_lower.starts_with(p)) {
        if !ids::is_valid_sha256_hex(sha_trimmed) {
            errs.push(format!(
                "{origin}: invalid lowercase 64-hex SHA-256 for tracked file {rel}"
            ));
            return;
        }
        let full = root.join(&rel);
        match fs::symlink_metadata(&full) {
            Ok(meta) if meta.is_file() && !meta.file_type().is_symlink() => match fs::read(&full) {
                Ok(bytes) => {
                    let got = sha256::digest_hex(&bytes);
                    if got != sha_trimmed {
                        errs.push(format!(
                            "{origin}: STALE_SHA for tracked file {rel} (recorded={sha_trimmed}, disk={got})"
                        ));
                    } else {
                        report.verified_tracked_refs += 1;
                    }
                }
                Err(e) => errs.push(format!("{origin}: unreadable tracked file {rel}: {e}")),
            },
            _ => errs.push(format!("{origin}: missing tracked file {rel}")),
        }
    } else if is_allowed_untracked_source_path(&rel) {
        if !sha_trimmed.is_empty() {
            if !ids::is_valid_sha256_hex(sha_trimmed) {
                errs.push(format!(
                    "{origin}: invalid lowercase 64-hex SHA-256 for untracked file {rel}"
                ));
                return;
            }
            report.untracked_upstream_refs += 1;
        }
    } else {
        errs.push(format!(
            "{origin}: unrecognized non-tracked source path '{rel}'"
        ));
    }
}

fn collect_result_jsonl_files(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect_result_jsonl_files(&path, root, out);
        } else if meta.is_file() {
            let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let is_target = fname == "upper_numbers.jsonl"
                || (fname.starts_with("candidates") && fname.ends_with(".jsonl"));
            if is_target {
                if let Ok(rel) = path.strip_prefix(root) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
}

fn collect_row_source_paths(row: &Json) -> Vec<&str> {
    let mut out = Vec::new();
    for key in ["source_ref", "source", "file", "source_file"] {
        if let Some(val) = row.get_str(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && !out.contains(&trimmed) {
                out.push(trimmed);
            }
        }
    }
    out
}

pub fn verify_tracked_repo_shas(root: &Path) -> Result<TrackedShaReport, Vec<String>> {
    let mut errs = Vec::new();
    let mut report = TrackedShaReport {
        verified_tracked_refs: 0,
        untracked_upstream_refs: 0,
    };

    let domains_dir = root.join("domains");
    if let Ok(entries) = fs::read_dir(&domains_dir) {
        let mut slugs: Vec<String> = entries
            .flatten()
            .filter(|e| {
                e.file_type()
                    .is_ok_and(|ft| ft.is_dir() && !ft.is_symlink())
            })
            .filter_map(|e| e.file_name().to_str().map(str::to_string))
            .collect();
        slugs.sort();
        for slug in slugs {
            let mf_rel = format!("domains/{slug}/sources/manifest.json");
            let mf_path = root.join(&mf_rel);
            if let Ok(raw) = fs::read_to_string(&mf_path) {
                match json::parse(&raw) {
                    Ok(doc) => {
                        for arr_key in ["files", "excerpts"] {
                            if let Some(arr) = doc.get(arr_key).and_then(Json::as_arr) {
                                for ent in arr {
                                    let p = ent
                                        .get_str("path")
                                        .or_else(|| ent.get_str("file"))
                                        .unwrap_or("");
                                    let s = ent.get_str("sha256").unwrap_or("");
                                    check_disk_sha_pair(
                                        root,
                                        &mf_rel,
                                        p,
                                        s,
                                        &mut errs,
                                        &mut report,
                                    );
                                }
                            }
                        }
                    }
                    Err(e) => errs.push(format!("{mf_rel}: JSON parse error: {e}")),
                }
            }

            let st_rel = format!("domains/{slug}/study.json");
            let st_path = root.join(&st_rel);
            if st_path.exists() {
                match fs::read_to_string(&st_path) {
                    Ok(raw) => match json::parse(&raw) {
                        Ok(doc) => {
                            if let Some(exams) = doc.get("exams").and_then(Json::as_arr) {
                                for ex in exams {
                                    if let Some(src) = ex.get("source") {
                                        let p = src.get_str("file").unwrap_or("").trim();
                                        let s = src.get_str("sha256").unwrap_or("").trim();
                                        if !p.is_empty() || !s.is_empty() {
                                            check_disk_sha_pair(
                                                root,
                                                &st_rel,
                                                p,
                                                s,
                                                &mut errs,
                                                &mut report,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) => errs.push(format!("{st_rel}: JSON parse error: {e}")),
                    },
                    Err(e) => errs.push(format!("{st_rel}: unreadable: {e}")),
                }
            }
        }
    }

    let results_dir = root.join("results");
    if results_dir.is_dir() {
        let mut rel_files = Vec::new();
        collect_result_jsonl_files(&results_dir, root, &mut rel_files);
        rel_files.sort();
        for rel_file in rel_files {
            let full_file = root.join(&rel_file);
            let raw = match fs::read_to_string(&full_file) {
                Ok(r) => r,
                Err(e) => {
                    errs.push(format!("{rel_file}: unreadable: {e}"));
                    continue;
                }
            };
            for (idx, line) in raw.lines().enumerate() {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let origin = format!("{rel_file}:{}", idx + 1);
                let row = match json::parse(trimmed) {
                    Ok(v) => v,
                    Err(e) => {
                        errs.push(format!("{origin}: JSONL parse error: {e}"));
                        continue;
                    }
                };
                let row_paths = collect_row_source_paths(&row);
                let s = row
                    .get_str("source_sha256")
                    .or_else(|| row.get_str("sha256"))
                    .unwrap_or("")
                    .trim();
                if row_paths.is_empty() {
                    if !s.is_empty() {
                        errs.push(format!("{origin}: SHA-256 present with empty source path"));
                    }
                } else {
                    for p in row_paths {
                        check_disk_sha_pair(root, &origin, p, s, &mut errs, &mut report);
                    }
                }

                if let Some(ev_arr) = row.get("evidence").and_then(Json::as_arr) {
                    for ev in ev_arr {
                        let ep = ev
                            .get_str("source_ref")
                            .or_else(|| ev.get_str("file"))
                            .unwrap_or("");
                        let es = ev.get_str("sha256").unwrap_or("");
                        check_disk_sha_pair(root, &origin, ep, es, &mut errs, &mut report);
                    }
                }
            }
        }
    }

    if errs.is_empty() {
        Ok(report)
    } else {
        Err(errs)
    }
}

pub fn verify_build_inputs_on_disk(
    root: &Path,
    build_json_raw: &str,
) -> Result<usize, Vec<String>> {
    let parsed = match json::parse(build_json_raw) {
        Ok(v) => v,
        Err(e) => return Err(vec![format!("data/build.json parse error: {e}")]),
    };
    let Some(inputs) = parsed.get("inputs").and_then(Json::as_arr) else {
        return Err(vec!["data/build.json missing inputs array".to_string()]);
    };
    let mut errs = Vec::new();
    let mut seen = BTreeSet::new();
    let mut verified = 0usize;
    for inp in inputs {
        let raw_rel = inp.get_str("path").unwrap_or("");
        let sha = inp.get_str("sha256").unwrap_or("");
        let expected_bytes = inp.get_u64("bytes");
        let rel = match normalize_repo_rel_path(raw_rel) {
            Ok(Some(p)) => p,
            Ok(None) => {
                errs.push("data/build.json: empty input path".to_string());
                continue;
            }
            Err(reason) => {
                errs.push(format!("data/build.json: invalid input path: {reason}"));
                continue;
            }
        };
        if !seen.insert(rel.clone()) {
            errs.push(format!("data/build.json: duplicate input path '{rel}'"));
            continue;
        }
        if !ids::is_valid_sha256_hex(sha) {
            errs.push(format!(
                "data/build.json: invalid lowercase 64-hex sha256 for '{rel}'"
            ));
            continue;
        }
        let full = root.join(&rel);
        match fs::symlink_metadata(&full) {
            Ok(meta) if meta.is_file() && !meta.file_type().is_symlink() => match fs::read(&full) {
                Ok(bytes) => {
                    if let Some(eb) = expected_bytes {
                        if bytes.len() as u64 != eb {
                            errs.push(format!(
                                "data/build.json: STALE_BYTES for '{rel}' (recorded={eb}, disk={})",
                                bytes.len()
                            ));
                            continue;
                        }
                    }
                    let got = sha256::digest_hex(&bytes);
                    if got != sha {
                        errs.push(format!(
                            "data/build.json: STALE_SHA for '{rel}' (recorded={sha}, disk={got})"
                        ));
                    } else {
                        verified += 1;
                    }
                }
                Err(e) => errs.push(format!(
                    "data/build.json: unreadable tracked input '{rel}': {e}"
                )),
            },
            _ => errs.push(format!(
                "data/build.json: missing or symlink tracked input '{rel}'"
            )),
        }
    }
    if errs.is_empty() {
        Ok(verified)
    } else {
        Err(errs)
    }
}

pub fn manifest_dir(dir: &Path) -> Result<(Vec<(String, String)>, String), String> {
    let mut rel_paths = Vec::new();
    collect_files(dir, dir, &mut rel_paths)?;
    rel_paths.sort();

    let mut entries = Vec::new();
    let mut acc = String::new();
    for rel in rel_paths {
        let full = dir.join(&rel);
        let bytes = fs::read(&full).map_err(|e| format!("failed to read {rel}: {e}"))?;
        let digest = sha256::digest_hex(&bytes);
        acc.push_str(&rel);
        acc.push(' ');
        acc.push_str(&digest);
        acc.push('\n');
        entries.push((rel, digest));
    }
    let tree_sha = sha256::digest_hex(acc.as_bytes());
    Ok((entries, tree_sha))
}

pub fn compute_map_tree_sha256(files: &BTreeMap<String, String>) -> String {
    let mut acc = String::new();
    for (rel, content) in files {
        acc.push_str(rel);
        acc.push(' ');
        acc.push_str(&sha256::digest_hex(content.as_bytes()));
        acc.push('\n');
    }
    sha256::digest_hex(acc.as_bytes())
}

pub fn verify_generated_files(files: &BTreeMap<String, String>) -> Result<(), Vec<String>> {
    let mut errs = Vec::new();
    let forbidden = [
        "위반이다",
        "불법이다",
        "적법하다",
        "위법이다",
        "자주 나온다",
        "100% 커버",
        "한정 있음: 한정 있음",
        concat!("C", ":\\Users\\"),
        "/Users/",
        "/home/",
        "@gmail.com",
        "@naver.com",
        "docs/03_분야확장.md",
        "산업안전보건법 N2",
        concat!("오", "케"),
        concat!("코", "디"),
        concat!("발주", "문"),
        concat!("워", "커"),
        concat!("old", "lap"),
        concat!("note", "20u"),
        concat!(".", "spear", "head/"),
        concat!("up", "stream/"),
    ];

    for (rel, content) in files {
        for needle in forbidden {
            if content.contains(needle) {
                errs.push(format!("hygiene hit '{needle}' in {rel}"));
            }
        }
        if rel.ends_with(".html") {
            if let Err(e) = verify_html_page(rel, content) {
                errs.push(e);
            }
        }
        if rel == "data/map.json" {
            if let Err(e) = verify_map_json(content) {
                errs.push(e);
            }
        }
        if rel == "data/build.json" {
            if let Err(e) = verify_build_json(content) {
                errs.push(e);
            }
        }
    }

    if errs.is_empty() {
        Ok(())
    } else {
        Err(errs)
    }
}

fn verify_build_json(raw: &str) -> Result<(), String> {
    let parsed = json::parse(raw).map_err(|e| format!("data/build.json parse error: {e}"))?;
    if let Some(inputs) = parsed.get("inputs").and_then(Json::as_arr) {
        let mut seen = BTreeSet::new();
        for inp in inputs {
            let p = inp.get_str("path").unwrap_or("");
            if !seen.insert(p.to_string()) {
                return Err(format!("data/build.json: duplicate input path '{p}'"));
            }
        }
    }
    Ok(())
}

fn verify_map_json(raw: &str) -> Result<(), String> {
    let parsed = json::parse(raw).map_err(|e| format!("data/map.json parse error: {e}"))?;
    if let Some(Json::Obj(arts)) = parsed.get("articles") {
        for (nid, art) in arts {
            let q = art.get_str("quote").unwrap_or("");
            let sha = art.get_str("source_sha256").unwrap_or("");
            if !q.is_empty() && !ids::is_valid_sha256_hex(sha) {
                return Err(format!(
                    "data/map.json: article {nid} has quote without valid lowercase 64-hex source_sha256"
                ));
            }
        }
    }
    if let Some(Json::Obj(chains)) = parsed.get("chains") {
        for (cid, ch) in chains {
            let outside = ch.get_u64("outside_count").unwrap_or(0) as usize;
            let dots_total = ch
                .get_u64("dots_total")
                .ok_or_else(|| format!("data/map.json: chain {cid} missing dots_total"))?
                as usize;
            let dots_shown = ch
                .get_u64("dots_shown")
                .ok_or_else(|| format!("data/map.json: chain {cid} missing dots_shown"))?
                as usize;
            let dots = ch
                .get("dots")
                .and_then(Json::as_arr)
                .ok_or_else(|| format!("data/map.json: chain {cid} missing dots array"))?;
            if dots_shown != dots.len() || dots_shown > dots_total {
                return Err(format!(
                    "data/map.json: chain {cid} invalid dots_shown={dots_shown}/dots_total={dots_total} len={}",
                    dots.len()
                ));
            }
            let out_shown = dots
                .iter()
                .filter(|d| d.get_bool("in_range") == Some(false))
                .count();
            if out_shown != outside {
                return Err(format!(
                    "data/map.json: chain {cid} dropped out-of-range dots ({out_shown} != {outside})"
                ));
            }
            let mut seen_in = false;
            for d in dots {
                let is_in = d.get_bool("in_range").unwrap_or(true);
                if is_in {
                    seen_in = true;
                } else if seen_in {
                    return Err(format!(
                        "data/map.json: chain {cid} out-of-range dot not prioritized before in-range dots"
                    ));
                }
            }
        }
    }
    Ok(())
}

pub fn verify_html_page(rel: &str, html: &str) -> Result<(), String> {
    if !html.contains("<main") || !html.contains("<h1") {
        return Err(format!("{rel}: missing semantic <main> or <h1>"));
    }

    let script_bytes = measure_script_bytes(html);
    if !html.is_empty() {
        let ratio = (script_bytes as f64) / (html.len() as f64);
        if ratio > 0.50 {
            return Err(format!(
                "{rel}: inline <script> share {:.2}% exceeds 50% safety margin",
                ratio * 100.0
            ));
        }
    }

    let ld_prefix = "<script type=\"application/ld+json\">";
    let Some(start) = html.find(ld_prefix) else {
        return Err(format!("{rel}: missing JSON-LD @graph block"));
    };
    let rest = &html[start + ld_prefix.len()..];
    let Some(end) = rest.find("</script>") else {
        return Err(format!("{rel}: unterminated JSON-LD block"));
    };
    let ld_raw = &rest[..end];
    let parsed = json::parse(ld_raw).map_err(|e| format!("{rel}: JSON-LD parse error: {e}"))?;
    let graph = parsed
        .get("@graph")
        .and_then(Json::as_arr)
        .ok_or_else(|| format!("{rel}: JSON-LD missing @graph array"))?;

    let mut defined_ids = BTreeSet::new();
    let mut referenced_ids = BTreeSet::new();
    let visible_html = strip_script_blocks(html);

    for node in graph {
        if let Some(id) = node.get_str("@id") {
            defined_ids.insert(id.to_string());
        }
        for key in ["name", "headline", "description"] {
            if let Some(lit) = node.get_str(key) {
                let escaped = html::escape_html(lit);
                if !visible_html.contains(lit) && !visible_html.contains(&escaped) {
                    return Err(format!("{rel}: ungrounded JSON-LD {key} literal '{lit}'"));
                }
            }
        }
        for ref_key in ["isPartOf", "about", "author", "publisher"] {
            if let Some(ref_id) = node.get(ref_key).and_then(|v| v.get_str("@id")) {
                referenced_ids.insert(ref_id.to_string());
            }
        }
    }

    for r in referenced_ids {
        if !defined_ids.contains(&r) {
            return Err(format!("{rel}: dangling JSON-LD @id reference '{r}'"));
        }
    }

    Ok(())
}

fn measure_script_bytes(html: &str) -> usize {
    let mut total = 0usize;
    let mut pos = 0usize;
    while let Some(rel_start) = html[pos..].find("<script") {
        let s = pos + rel_start;
        if let Some(rel_end) = html[s..].find("</script>") {
            let e = s + rel_end + "</script>".len();
            total += e - s;
            pos = e;
        } else {
            break;
        }
    }
    total
}

fn strip_script_blocks(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut pos = 0usize;
    while let Some(rel_start) = html[pos..].find("<script") {
        let s = pos + rel_start;
        out.push_str(&html[pos..s]);
        if let Some(rel_end) = html[s..].find("</script>") {
            pos = s + rel_end + "</script>".len();
        } else {
            pos = html.len();
            break;
        }
    }
    if pos < html.len() {
        out.push_str(&html[pos..]);
    }
    out
}

fn write_atomic(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create dir {}: {e}", parent.display()))?;
    }
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("invalid target path: {}", dest.display()))?;
    let tmp_name = format!(".{file_name}.sitegen.tmp");
    let tmp_path = dest.with_file_name(tmp_name);
    fs::write(&tmp_path, bytes)
        .map_err(|e| format!("failed to write temp {}: {e}", tmp_path.display()))?;

    if fs::rename(&tmp_path, dest).is_err() {
        let _ = fs::remove_file(dest);
        fs::rename(&tmp_path, dest).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            format!("failed to replace {}: {e}", dest.display())
        })?;
    }
    Ok(())
}

fn collect_files(dir: &Path, base: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("failed to read dir {}: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        paths.push(entry.path());
    }
    paths.sort();
    for path in paths {
        let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect_files(&path, base, out)?;
        } else if meta.is_file() {
            let rel = path
                .strip_prefix(base)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            out.push(rel);
        }
    }
    Ok(())
}
