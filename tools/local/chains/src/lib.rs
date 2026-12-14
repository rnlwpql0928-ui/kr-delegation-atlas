//! lawpro-chains: 위임 목록 → 일감(`plan`), 위임 조 응답 → 사슬 CSV(`chains`),
//! 사슬 → 자치법규 본문 일감(`plan-ordin`). 바깥 서버는 부르지 않고 받은 원 응답만 읽는다.

#![forbid(unsafe_code)]

pub mod article;
pub mod chains;
pub mod csvio;
pub mod envelope;
pub mod judge;
pub mod ordin;
pub mod plan;
pub mod store;

use sha2::{Digest, Sha256};
use std::fmt::Write as _;

/// 바이트의 SHA-256(소문자 16진수).
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// 글 앞 `n`글자(글자 단위라 한글에서도 안전).
pub fn first_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
