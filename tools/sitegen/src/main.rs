#![forbid(unsafe_code)]

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() -> &'static str {
    "Usage:\n  sitegen build --root <repo_root> [--out <out_dir>]\n  sitegen check --root <repo_root> [--out <out_dir>]\n  sitegen manifest --dir <site_dir>"
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("{}", usage());
        return ExitCode::from(2);
    }

    match args[0].as_str() {
        "build" | "check" => {
            let mode = args[0].as_str();
            let mut root: Option<PathBuf> = None;
            let mut out: Option<PathBuf> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--root" => {
                        i += 1;
                        if i >= args.len() {
                            eprintln!("missing value for --root");
                            return ExitCode::from(2);
                        }
                        root = Some(PathBuf::from(&args[i]));
                    }
                    "--out" => {
                        i += 1;
                        if i >= args.len() {
                            eprintln!("missing value for --out");
                            return ExitCode::from(2);
                        }
                        out = Some(PathBuf::from(&args[i]));
                    }
                    other => {
                        eprintln!("unknown argument: {other}\n{}", usage());
                        return ExitCode::from(2);
                    }
                }
                i += 1;
            }
            let Some(root_dir) = root else {
                eprintln!("--root is required\n{}", usage());
                return ExitCode::from(2);
            };
            let out_dir = out.unwrap_or_else(|| root_dir.join("site"));
            let res = if mode == "build" {
                sitegen::build_site(&root_dir, &out_dir)
            } else {
                sitegen::check_site(&root_dir, &out_dir)
            };
            match res {
                Ok(receipt) => {
                    println!(
                        "mode={} files={} bytes={} tree_sha256={} warnings={}",
                        mode,
                        receipt.files_written,
                        receipt.total_bytes,
                        receipt.tree_sha256,
                        receipt.warnings.len()
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    ExitCode::from(1)
                }
            }
        }
        "manifest" => {
            let mut dir: Option<PathBuf> = None;
            let mut i = 1;
            while i < args.len() {
                if args[i] == "--dir" {
                    i += 1;
                    if i >= args.len() {
                        eprintln!("missing value for --dir");
                        return ExitCode::from(2);
                    }
                    dir = Some(PathBuf::from(&args[i]));
                } else {
                    eprintln!("unknown argument: {}\n{}", args[i], usage());
                    return ExitCode::from(2);
                }
                i += 1;
            }
            let Some(target) = dir else {
                eprintln!("--dir is required\n{}", usage());
                return ExitCode::from(2);
            };
            match sitegen::manifest_dir(&target) {
                Ok((entries, tree_sha)) => {
                    for (rel, sha) in &entries {
                        println!("{sha}  {rel}");
                    }
                    println!("TREE_SHA256={tree_sha} FILES={}", entries.len());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("{}", usage());
            ExitCode::from(2)
        }
    }
}
