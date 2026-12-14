//! 명령: `run --work-in <dir> --out <dir>` · `same <dirA> <dirB>`(두 번 돌린 결과 바이트 대조).

#![forbid(unsafe_code)]

use lawpro_values::pipeline::{self, Result, OUTPUT_FILES};
use std::path::PathBuf;
use std::process::ExitCode;

fn arg(args: &[String], name: &str) -> Option<PathBuf> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
}

fn run(args: &[String]) -> Result<()> {
    let work = arg(args, "--work-in").ok_or("missing --work-in")?;
    let out = arg(args, "--out").ok_or("missing --out")?;
    let inputs = pipeline::load(&work)?;
    let outputs = pipeline::extract(&inputs);
    let files = pipeline::render(&outputs)?;
    pipeline::write_outputs(&out, &files)?;
    let s = &outputs.summary;
    println!(
        "bodies={} parsed={} failed={} values={} absent={} review={}",
        s.bodies_in_work_in,
        s.docs_parsed,
        s.docs_failed,
        s.values_total,
        s.absent_total,
        s.review_total
    );
    Ok(())
}

fn same(args: &[String]) -> Result<bool> {
    let a = PathBuf::from(args.get(1).ok_or("missing dirA")?);
    let b = PathBuf::from(args.get(2).ok_or("missing dirB")?);
    let mut all = true;
    let mut rows = Vec::new();
    for f in OUTPUT_FILES {
        let x = std::fs::read(a.join(f))?;
        let y = std::fs::read(b.join(f))?;
        let eq = x == y;
        all &= eq;
        let (hx, hy) = (pipeline::sha256_hex(&x), pipeline::sha256_hex(&y));
        println!("{f} equal={eq} bytes={} sha256={hx}", x.len());
        rows.push(serde_json::json!({"file": f, "equal": eq, "bytes_a": x.len(), "bytes_b": y.len(), "sha256_a": hx, "sha256_b": hy}));
    }
    let mut bytes =
        serde_json::to_vec_pretty(&serde_json::json!({"all_equal": all, "files": rows}))?;
    bytes.push(b'\n');
    lawpro_ordin::atomic_write(&a.join("repeat_check.json"), &bytes)?;
    Ok(all)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = match args.first().map(String::as_str) {
        Some("run") => run(&args).map(|()| true),
        Some("same") => same(&args),
        _ => {
            Err("usage: lawpro-values run --work-in <dir> --out <dir> | same <dirA> <dirB>".into())
        }
    };
    match res {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            eprintln!("outputs differ");
            ExitCode::from(3)
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}
