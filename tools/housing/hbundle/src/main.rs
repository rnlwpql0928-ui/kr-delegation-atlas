//! hbundle 실행 진입점. 인자 해석과 종료 코드만 맡고 나머지는 라이브러리가 한다.

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = match hbundle::parse_args(&args) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("hbundle 오류: {e}");
            return ExitCode::from(2);
        }
    };
    match hbundle::run(&cfg) {
        Ok(bundle) => {
            println!(
                "hbundle: 법령 폴더 {}개, 파일 {}개, 위임 사슬 {}개 -> {}",
                bundle.folder_count,
                bundle.file_count,
                bundle.delegation_chain.len(),
                cfg.out.display()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("hbundle 오류: {e}");
            ExitCode::from(1)
        }
    }
}
