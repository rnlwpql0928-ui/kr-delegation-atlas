//! `hnum` 명령줄 진입점.

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match hnum::parse_args(&args).and_then(|cfg| hnum::run(&cfg)) {
        Ok(summary) => {
            print!("{summary}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("hnum: {e}");
            ExitCode::from(2)
        }
    }
}
