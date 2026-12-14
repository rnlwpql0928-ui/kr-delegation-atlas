//! lawpro-fetch 명령줄. 인자 읽기·출력·종료 코드만 맡는다.

#![forbid(unsafe_code)]

use lawpro_fetch::{
    DEFAULT_ENDPOINT, Exit, LSW_ORIGIN, Stats,
    runner::{Config, Http, RealClock, RealDisk, RunReport, run, status, verify},
    summary_line,
};
use std::{collections::BTreeMap, path::PathBuf, process::ExitCode};

const USAGE: &str = "usage:
  lawpro-fetch run --upstream <dir> --jobs <jsonl> [--jobs <jsonl> ...] [--delay-ms 2000]
                   [--timeout-s 60] [--max-calls N] [--stop-file <path>]
                   [--endpoint <url>] [--lsw-base <url>]
  lawpro-fetch verify --upstream <dir>
  lawpro-fetch status --upstream <dir>";

enum Command {
    Run(Config),
    Verify(PathBuf),
    Status(PathBuf),
}

fn take_number(options: &mut BTreeMap<String, String>, key: &str) -> Result<Option<u64>, String> {
    options
        .remove(key)
        .map(|s| s.parse::<u64>().map_err(|e| format!("{key}: {e}")))
        .transpose()
}

fn parse(args: Vec<String>) -> Result<Command, String> {
    let mut it = args.into_iter();
    let command = it.next().ok_or("missing command")?;
    let mut jobs = Vec::new();
    let mut options = BTreeMap::new();
    while let Some(key) = it.next() {
        if !key.starts_with("--") {
            return Err(format!("unexpected argument: {key}"));
        }
        let value = it
            .next()
            .ok_or_else(|| format!("missing value for {key}"))?;
        if key == "--jobs" {
            jobs.push(PathBuf::from(value));
        } else if options.insert(key.clone(), value).is_some() {
            return Err(format!("duplicate {key}"));
        }
    }
    let upstream = PathBuf::from(options.remove("--upstream").ok_or("missing --upstream")?);
    let parsed = match command.as_str() {
        "run" => Command::Run(Config {
            upstream,
            jobs,
            delay_ms: take_number(&mut options, "--delay-ms")?.unwrap_or(2000),
            timeout_s: take_number(&mut options, "--timeout-s")?.unwrap_or(60),
            max_calls: take_number(&mut options, "--max-calls")?,
            stop_file: options.remove("--stop-file").map(PathBuf::from),
            endpoint: options
                .remove("--endpoint")
                .unwrap_or_else(|| DEFAULT_ENDPOINT.into()),
            lsw_base: options
                .remove("--lsw-base")
                .unwrap_or_else(|| LSW_ORIGIN.into()),
        }),
        "verify" | "status" if !jobs.is_empty() => {
            return Err(format!("{command} does not take --jobs"));
        }
        "verify" => Command::Verify(upstream),
        "status" => Command::Status(upstream),
        other => return Err(format!("unknown command: {other}")),
    };
    if let Some(key) = options.keys().next() {
        return Err(format!("unknown option: {key}"));
    }
    Ok(parsed)
}

fn main() -> ExitCode {
    let command = match parse(std::env::args().skip(1).collect()) {
        Ok(command) => command,
        Err(e) => {
            eprintln!("lawpro-fetch: {e}\n{USAGE}");
            return ExitCode::from(Exit::Input.code());
        }
    };
    match command {
        Command::Run(config) => {
            let report = match Http::new(config.timeout_s) {
                Ok(mut http) => run(&config, &mut http, &mut RealClock::default(), &mut RealDisk),
                Err(e) => RunReport {
                    stats: Stats::default(),
                    exit: Exit::Input,
                    message: Some(e),
                    elapsed_ms: 0,
                },
            };
            if let Some(note) = &report.message {
                eprintln!("lawpro-fetch: {note}");
            }
            println!(
                "{}",
                summary_line(&report.stats, report.elapsed_ms / 1000, report.exit)
            );
            ExitCode::from(report.exit.code())
        }
        Command::Verify(upstream) => match verify(&RealDisk, &upstream) {
            Ok((count, problems)) if problems.is_empty() => {
                println!("verified={count}");
                ExitCode::SUCCESS
            }
            Ok((count, problems)) => {
                for p in &problems {
                    println!("{p}");
                }
                println!("checked={count} problems={}", problems.len());
                ExitCode::from(Exit::Failures.code())
            }
            Err(e) => {
                eprintln!("lawpro-fetch: {e}");
                ExitCode::from(Exit::Input.code())
            }
        },
        Command::Status(upstream) => match status(&RealDisk, &upstream) {
            Ok(v) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&v).unwrap_or_else(|_| v.to_string())
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("lawpro-fetch: {e}");
                ExitCode::from(Exit::Input.code())
            }
        },
    }
}
