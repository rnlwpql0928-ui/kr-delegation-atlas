#![forbid(unsafe_code)]

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = Vec::new();
    for a in std::env::args_os().skip(1) {
        match a.into_string() {
            Ok(s) => args.push(s),
            Err(_) => {
                let _ = writeln!(std::io::stderr(), "bfscan: argument is not valid UTF-8");
                return ExitCode::from(2);
            }
        }
    }
    match bfscan::cli::run(&args, &bfscan::cli::Fs) {
        Ok(out) => {
            let mut so = std::io::stdout().lock();
            if let Err(e) = so.write_all(out.as_bytes()).and_then(|()| so.flush()) {
                let _ = writeln!(std::io::stderr(), "bfscan: cannot write output: {e}");
                return ExitCode::from(2);
            }
            ExitCode::SUCCESS
        }
        Err(msg) => {
            let _ = writeln!(std::io::stderr(), "bfscan: {msg}");
            ExitCode::from(2)
        }
    }
}
