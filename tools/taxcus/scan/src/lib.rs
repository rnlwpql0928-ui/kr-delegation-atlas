//! taxcus-scan: 세무·관세 법령 묶음 지도(T0)와 본문 구조·참조 결함 후보(T2).
//!
//! 결론을 내지 않는다. 결과는 「불일치 후보」와 원문 줄·파일·줄 번호뿐이다.

#![forbid(unsafe_code)]

pub mod bundle;
pub mod doc;
pub mod numerals;
pub mod refs;
pub mod scan;
pub mod util;

#[cfg(test)]
mod tests;
