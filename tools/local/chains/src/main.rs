//! 명령줄: plan · chains · plan-ordin · judge.

#![forbid(unsafe_code)]

use lawpro_chains::store::FsStore;
use lawpro_chains::{chains, csvio, judge, ordin, plan};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage:
  lawpro-chains plan --upstream <root> --out <jobs.jsonl>
  lawpro-chains chains --upstream <root> --domains <map.csv> --out-csv <chains.csv> --out-summary <summary.json>
  lawpro-chains plan-ordin --upstream <root> --chains <chains.csv> --classes numeric_range[,other,matter] --out <jobs.jsonl>
  lawpro-chains judge <wording>";

enum CliError {
    Usage(String),
    Run(String),
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(CliError::Usage(m)) => {
            eprintln!("usage error: {m}\n{USAGE}");
            ExitCode::from(2)
        }
        Err(CliError::Run(m)) => {
            eprintln!("error: {m}");
            ExitCode::from(1)
        }
    }
}

fn flags(args: &[String], names: &[&str]) -> Result<BTreeMap<String, String>, CliError> {
    let mut out = BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let Some(name) = a.strip_prefix("--") else {
            return Err(CliError::Usage(format!("unexpected argument {a}")));
        };
        if !names.contains(&name) {
            return Err(CliError::Usage(format!("unknown flag --{name}")));
        }
        let Some(v) = args.get(i + 1) else {
            return Err(CliError::Usage(format!("--{name} needs a value")));
        };
        if out.insert(name.to_string(), v.clone()).is_some() {
            return Err(CliError::Usage(format!("--{name} given twice")));
        }
        i += 2;
    }
    for n in names {
        if !out.contains_key(*n) {
            return Err(CliError::Usage(format!("--{n} is required")));
        }
    }
    Ok(out)
}

fn get<'a>(f: &'a BTreeMap<String, String>, name: &str) -> Result<&'a str, CliError> {
    f.get(name)
        .map(String::as_str)
        .ok_or_else(|| CliError::Usage(format!("--{name} is required")))
}

fn upstream(f: &BTreeMap<String, String>) -> Result<FsStore, CliError> {
    let root = Path::new(get(f, "upstream")?);
    if !root.is_dir() {
        return Err(CliError::Run(format!(
            "upstream root is not a directory: {}",
            root.display()
        )));
    }
    Ok(FsStore::new(root))
}

/// 임시 파일에 쓴 뒤 이름을 바꾼다(같은 폴더).
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)
            .map_err(|e| CliError::Run(format!("mkdir {}: {e}", dir.display())))?;
    }
    let name = path
        .file_name()
        .ok_or_else(|| CliError::Run(format!("not a file path: {}", path.display())))?;
    let tmp = path.with_file_name(format!(
        "{}.tmp-{}",
        name.to_string_lossy(),
        std::process::id()
    ));
    fs::write(&tmp, bytes).map_err(|e| CliError::Run(format!("write {}: {e}", tmp.display())))?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(CliError::Run(format!("rename to {}: {e}", path.display())));
    }
    Ok(())
}

fn load_domains(path: &Path) -> Result<BTreeMap<String, String>, CliError> {
    let text = fs::read_to_string(path)
        .map_err(|e| CliError::Run(format!("read {}: {e}", path.display())))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let rows = csvio::parse(text).map_err(CliError::Run)?;
    let Some((head, body)) = rows.split_first() else {
        return Err(CliError::Run("domains csv is empty".to_string()));
    };
    let pos = |n: &str| head.iter().position(|h| h.trim() == n);
    let (Some(a), Some(b)) = (pos("law_name"), pos("domain")) else {
        return Err(CliError::Run(
            "domains csv needs law_name,domain columns".to_string(),
        ));
    };
    let mut map = BTreeMap::new();
    for r in body {
        let (Some(n), Some(d)) = (r.get(a), r.get(b)) else {
            continue;
        };
        if !n.trim().is_empty() {
            map.insert(n.trim().to_string(), d.trim().to_string());
        }
    }
    Ok(map)
}

fn run(args: &[String]) -> Result<(), CliError> {
    let Some((cmd, rest)) = args.split_first() else {
        return Err(CliError::Usage("no command".to_string()));
    };
    match cmd.as_str() {
        "plan" => {
            let f = flags(rest, &["upstream", "out"])?;
            let store = upstream(&f)?;
            let rep = plan::plan(&store).map_err(CliError::Run)?;
            write_atomic(Path::new(get(&f, "out")?), rep.jsonl().as_bytes())?;
            println!("{}", rep.summary_json());
            Ok(())
        }
        "chains" => {
            let f = flags(rest, &["upstream", "domains", "out-csv", "out-summary"])?;
            let store = upstream(&f)?;
            let domains = load_domains(Path::new(get(&f, "domains")?))?;
            let out = chains::build_chains(&store, &domains).map_err(CliError::Run)?;
            let mut summary = serde_json::to_string_pretty(&out.summary)
                .map_err(|e| CliError::Run(format!("serialize summary: {e}")))?;
            summary.push('\n');
            write_atomic(Path::new(get(&f, "out-csv")?), out.csv.as_bytes())?;
            write_atomic(Path::new(get(&f, "out-summary")?), summary.as_bytes())?;
            let brief = serde_json::json!({
                "chains": out.rows,
                "by_class": out.summary.get("by_class"),
                "by_range_op": out.summary.get("by_range_op"),
            });
            println!("{brief}");
            Ok(())
        }
        "plan-ordin" => {
            let f = flags(rest, &["upstream", "chains", "classes", "out"])?;
            let store = upstream(&f)?;
            let classes = ordin::parse_classes(get(&f, "classes")?).map_err(CliError::Usage)?;
            let chains_path = Path::new(get(&f, "chains")?);
            let text = fs::read_to_string(chains_path)
                .map_err(|e| CliError::Run(format!("read {}: {e}", chains_path.display())))?;
            let p = ordin::plan_ordin(&store, &text, &classes).map_err(CliError::Run)?;
            write_atomic(Path::new(get(&f, "out")?), p.jsonl().as_bytes())?;
            println!("{}", p.summary_json());
            println!("remaining={}", p.lines.len());
            Ok(())
        }
        "judge" => {
            let [w] = rest else {
                return Err(CliError::Usage("judge takes one wording".to_string()));
            };
            println!("{}", judge::judge(w).to_json());
            Ok(())
        }
        "help" | "-h" | "--help" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(CliError::Usage(format!("unknown command {other}"))),
    }
}
