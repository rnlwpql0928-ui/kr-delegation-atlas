//! lawpro-ordin 명령줄: index · parse · central · cites · lean-gen.

#![forbid(unsafe_code)]

use lawpro_ordin::{Result, run};
use std::{collections::BTreeMap, ffi::OsString, path::PathBuf, process::ExitCode};

const USAGE: &str = "사용법:
  lawpro-ordin index   --upstream <뿌리> --lg-codes <lg_codes.csv> --out <ordin_index.jsonl>
  lawpro-ordin parse   --upstream <뿌리> --index <ordin_index.jsonl> --out <data 뿌리> [--central <central_map.jsonl>] [--as-of <YYYYMMDD>]
  lawpro-ordin central --html <파일> --kind <act|decree|rule> --law-id <id> --ef-yd <YYYYMMDD> --out <dir>
  lawpro-ordin cites   --data <data 뿌리> --out <cites.csv>
  lawpro-ordin lean-gen --data <data 뿌리> --central-data <중앙 노드 뿌리> --out <Gen 폴더> [--root <LawProLocal.lean>]
                        [--review <review.jsonl>] [--values <values.jsonl> [--chains <chains.csv>] [--bounds <bounds.jsonl>]] [--module-prefix LawProLocal.Gen]";

struct Args {
    cmd: String,
    opts: BTreeMap<String, OsString>,
}

impl Args {
    fn parse() -> Result<Args> {
        let mut it = std::env::args_os().skip(1);
        let cmd = it
            .next()
            .ok_or("명령이 없다")?
            .into_string()
            .map_err(|_| "명령 이름이 유니코드가 아니다")?;
        let mut opts = BTreeMap::new();
        while let Some(k) = it.next() {
            let k = k
                .into_string()
                .map_err(|_| "옵션 이름이 유니코드가 아니다")?;
            let name = k
                .strip_prefix("--")
                .ok_or_else(|| format!("옵션이 아니다: {k}"))?
                .to_owned();
            let v = it.next().ok_or_else(|| format!("--{name} 값이 없다"))?;
            if opts.insert(name.clone(), v).is_some() {
                return Err(format!("--{name}를 두 번 줬다").into());
            }
        }
        Ok(Args { cmd, opts })
    }
    fn allow(&self, keys: &[&str]) -> Result<()> {
        match self.opts.keys().find(|k| !keys.contains(&k.as_str())) {
            Some(k) => Err(format!("{} 명령이 모르는 옵션: --{k}", self.cmd).into()),
            None => Ok(()),
        }
    }
    fn path(&self, k: &str) -> Result<PathBuf> {
        self.opts
            .get(k)
            .map(PathBuf::from)
            .ok_or_else(|| format!("--{k}가 필요하다").into())
    }
    fn text(&self, k: &str) -> Result<String> {
        let v = self
            .opts
            .get(k)
            .ok_or_else(|| format!("--{k}가 필요하다"))?;
        v.clone()
            .into_string()
            .map_err(|_| format!("--{k} 값이 유니코드가 아니다").into())
    }
}

fn real_main() -> Result<()> {
    let a = Args::parse()?;
    match a.cmd.as_str() {
        "index" => {
            a.allow(&["upstream", "lg-codes", "out"])?;
            let (rows, errors) =
                run::cmd_index(&a.path("upstream")?, &a.path("lg-codes")?, &a.path("out")?)?;
            println!("index: rows={rows} errors={errors}");
        }
        "parse" => {
            a.allow(&["upstream", "index", "out", "central", "as-of"])?;
            let central = a.opts.get("central").map(PathBuf::from);
            // 기준일: 중앙 판 고르기(as_of 이하에서 시행일이 가장 늦은 판). 기본은 실행일 KST.
            let as_of = match a.opts.get("as-of") {
                Some(_) => a.text("as-of")?,
                None => lawpro_ordin::kst_today()?,
            };
            if !lawpro_ordin::valid_yyyymmdd(&as_of) {
                return Err(format!("--as-of는 YYYYMMDD 8자리 날짜여야 한다: {as_of}").into());
            }
            let s = run::cmd_parse(
                &a.path("upstream")?,
                &a.path("index")?,
                &a.path("out")?,
                central.as_deref(),
                &as_of,
            )?;
            println!(
                "parse: parsed={} skipped={} errors={} as_of={as_of}",
                s.parsed, s.skipped, s.errors
            );
        }
        "central" => {
            a.allow(&["html", "kind", "law-id", "ef-yd", "out"])?;
            let meta = run::cmd_central(
                &a.path("html")?,
                &a.text("kind")?,
                &a.text("law-id")?,
                &a.text("ef-yd")?,
                &a.path("out")?,
            )?;
            println!(
                "central: id={} articles={} nodes={} diagnostics={}",
                meta["id"].as_str().unwrap_or(""),
                meta["articles"],
                meta["nodes"],
                meta["diagnostics"]
            );
        }
        "cites" => {
            a.allow(&["data", "out"])?;
            let counts = run::cmd_cites(&a.path("data")?, &a.path("out")?)?;
            let total: usize = counts.values().sum();
            println!("cites: edges={total}");
            for (k, v) in &counts {
                println!("resolve_reason {k}: {v}");
            }
        }
        "lean-gen" => {
            a.allow(&[
                "data",
                "central-data",
                "out",
                "root",
                "review",
                "values",
                "chains",
                "bounds",
                "module-prefix",
            ])?;
            let opt = |k: &str| a.opts.get(k).map(PathBuf::from);
            let (root, review, values, chains, bounds) = (
                opt("root"),
                opt("review"),
                opt("values"),
                opt("chains"),
                opt("bounds"),
            );
            if values.is_some() && chains.is_none() && bounds.is_none() {
                return Err("--values는 --chains 또는 --bounds와 같이 줘야 한다".into());
            }
            if values.is_none() && (chains.is_some() || bounds.is_some()) {
                return Err("--chains·--bounds는 --values와 같이 줘야 한다".into());
            }
            let prefix = match a.opts.get("module-prefix") {
                Some(_) => a.text("module-prefix")?,
                None => "LawProLocal.Gen".to_owned(),
            };
            if prefix.is_empty()
                || !prefix.split('.').all(|p| {
                    p.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                        && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                })
            {
                return Err(
                    format!("--module-prefix가 Lean 모듈 이름 꼴이 아니다: {prefix}").into(),
                );
            }
            let s = lawpro_ordin::lean::cmd_lean_gen(&lawpro_ordin::lean::GenArgs {
                data: &a.path("data")?,
                central: &a.path("central-data")?,
                out: &a.path("out")?,
                root: root.as_deref(),
                review: review.as_deref(),
                values: values.as_deref(),
                chains: chains.as_deref(),
                bounds: bounds.as_deref(),
                prefix: &prefix,
            })?;
            println!(
                "lean-gen: files={} ordinances={} central={} ranges={} review={}",
                s.files.len(),
                s.ordinances.len(),
                s.central,
                s.ranges,
                s.review
            );
            for o in &s.ordinances {
                println!(
                    "ordin {} basis={} faults={} review={} basis_parts={} fault_parts={}",
                    o["doc_id"].as_str().unwrap_or(""),
                    o["basis"],
                    o["faults"],
                    o["review"],
                    o["basis_parts"],
                    o["fault_parts"]
                );
            }
            for (p, h) in &s.files {
                println!("sha256 {h} {p}");
            }
        }
        "help" | "-h" | "--help" => println!("{USAGE}"),
        other => return Err(format!("모르는 명령: {other}").into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match real_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("오류: {e}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
