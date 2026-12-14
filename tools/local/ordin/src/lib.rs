//! lawpro-ordin — 자치법규 구조층(L4 앞부분).
//!
//! 판단(머리 칸 읽기·판 가르기·인용 찾기·풀기)은 순수 함수이고, 파일 읽기·쓰기는 `run` 모듈에만 둔다.
//! 바깥 서버는 부르지 않는다. 받은 원 응답 파일만 읽는다.

#![forbid(unsafe_code)]

pub mod central;
pub mod cite;
pub mod compare;
pub mod html;
pub mod index;
pub mod lean;
pub mod mark;
pub mod ordin;
pub mod range;
pub mod resolve;
pub mod run;

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

static TEMP_ID: AtomicU64 = AtomicU64::new(0);

/// 원본: kr-law-atlas/tools/lawgen/src/lib.rs `atomic_write` — 임시 파일에 쓴 뒤 이름 바꾸기.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    path.file_name().ok_or("missing output filename")?;
    let temp = parent.join(format!(
        ".lawpro-ordin-{}-{}.tmp",
        std::process::id(),
        TEMP_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    Ok(result?)
}

pub fn write_json(path: &Path, value: &Value) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    atomic_write(path, &bytes)
}

pub fn write_jsonl(path: &Path, rows: &[Value]) -> Result<()> {
    let mut bytes = Vec::new();
    for row in rows {
        serde_json::to_writer(&mut bytes, row)?;
        bytes.push(b'\n');
    }
    atomic_write(path, &bytes)
}

pub fn read_jsonl(path: &Path) -> Result<Vec<Value>> {
    let text = fs::read_to_string(path)?;
    let mut rows = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let row =
            serde_json::from_str(line).map_err(|e| format!("{}:{}: {e}", path.display(), n + 1))?;
        rows.push(row);
    }
    Ok(rows)
}

/// 문자열 칸(없으면 빈 글).
pub fn sv(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_owned()
}

/// 유닉스 초 → KST(UTC+9) 날짜 `YYYYMMDD`. 날짜 셈은 Howard Hinnant `civil_from_days`(그레고리력).
pub fn kst_date(unix_secs: i64) -> String {
    let days = (unix_secs + 9 * 3600).div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}")
}

/// 실행일(KST) `YYYYMMDD`. 시계는 여기서만 읽는다(판단은 `kst_date`).
pub fn kst_today() -> Result<String> {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    Ok(kst_date(i64::try_from(secs)?))
}

/// `--as-of` 값 확인: 8자리 숫자이고 월 01~12, 일 01~31.
pub fn valid_yyyymmdd(s: &str) -> bool {
    let num = |r: std::ops::Range<usize>| s.get(r).and_then(|x| x.parse::<u32>().ok());
    s.len() == 8
        && digits(s)
        && matches!(num(4..6), Some(1..=12))
        && matches!(num(6..8), Some(1..=31))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kst_date_boundaries() {
        // 2026-12-10T15:00:00Z = KST 2026-12-11 00:00
        assert_eq!(kst_date(1_796_914_800), "20261211");
        assert_eq!(kst_date(1_796_914_799), "20261210");
        assert_eq!(kst_date(0), "19700101");
        assert_eq!(kst_date(-32_400), "19700101");
        assert_eq!(kst_date(-32_401), "19691231");
        // 2000-02-29T00:00:00Z (윤일)
        assert_eq!(kst_date(951_782_400), "20000229");
        assert_eq!(kst_date(951_782_400 + 86_400), "20000301");
    }

    #[test]
    fn as_of_format() {
        assert!(valid_yyyymmdd("20261211"));
        assert!(valid_yyyymmdd("20250101"));
        for bad in [
            "2026121",
            "202612111",
            "2026-12-11",
            "2026121a",
            "20261311",
            "20261200",
            "20260032",
            "",
            "２０２６１２１１",
        ] {
            assert!(!valid_yyyymmdd(bad), "{bad}");
        }
    }
}
