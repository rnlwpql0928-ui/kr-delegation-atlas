//! hrefs 실행 파일: 인자를 라이브러리에 넘기고 종료 코드만 정한다.

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match hrefs::cli(&args) {
        Ok(msg) => {
            println!("{msg}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("hrefs: {e}");
            ExitCode::from(2)
        }
    }
}
