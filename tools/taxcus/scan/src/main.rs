//! taxcus-scan 명령줄 진입점. 경로는 모두 인자로 받는다.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;
use taxcus_scan::bundle::{self, Mode, Opts};
use taxcus_scan::util::Error;

const USAGE: &str = "쓰는 법: taxcus-scan <bundle|scan|all> --src <legalize 폴더> --lawgokr <체계도 폴더> --requests <요청 jsonl> --as-of YYYY-MM-DD [--domains-out <domains 폴더>] [--t2-out <t2 결과 폴더>] [--gov-old <옛 정부조직법 판 폴더>] [--central-web <공식 HTML 폴더>]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match real_main(&args) {
        Ok(msg) => {
            println!("{msg}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("taxcus-scan: {e}");
            ExitCode::from(2)
        }
    }
}

fn real_main(args: &[String]) -> Result<String, Error> {
    let mode = match args.first().map(String::as_str) {
        Some("bundle") => Mode::Bundle,
        Some("scan") => Mode::Scan,
        Some("all") => Mode::All,
        _ => return Err(Error::Input(USAGE.to_string())),
    };
    let mut kv: HashMap<String, String> = HashMap::new();
    let mut i = 1;
    while i < args.len() {
        let key = args[i]
            .strip_prefix("--")
            .ok_or_else(|| Error::Input(format!("알 수 없는 인자 {}\n{USAGE}", args[i])))?;
        let val = args
            .get(i + 1)
            .ok_or_else(|| Error::Input(format!("--{key} 값 없음")))?;
        kv.insert(key.to_string(), val.clone());
        i += 2;
    }
    let need = |k: &str| {
        kv.get(k)
            .cloned()
            .ok_or_else(|| Error::Input(format!("--{k} 필요\n{USAGE}")))
    };
    let opts = Opts {
        src: PathBuf::from(need("src")?),
        lawgokr: PathBuf::from(need("lawgokr")?),
        requests: PathBuf::from(need("requests")?),
        as_of: need("as-of")?,
        domains_out: kv.get("domains-out").map(PathBuf::from),
        t2_out: kv.get("t2-out").map(PathBuf::from),
        gov_old: kv.get("gov-old").map(PathBuf::from),
        central_web: kv.get("central-web").map(PathBuf::from),
    };
    bundle::run(&opts, mode)
}
