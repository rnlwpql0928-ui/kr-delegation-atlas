//! lawpro-values — 위임 범위 값 뽑기(L5 결정적 길).
//!
//! 상위 법령이 「…의 범위에서 조례로 정한다」로 넘긴 숫자 테두리(`bounds.jsonl`)와, 자치법규가 그 자리에 적은 값
//! (`values.jsonl`: 값·원문 조각·위치)을 뽑는다. 값과 테두리를 견주는 일은 하지 않는다(그것은 Lean `Range.lean` 몫).
//! 바깥 서버는 부르지 않는다. `work_in` 폴더에 복사해 둔 원 응답만 읽는다.

#![forbid(unsafe_code)]

pub mod pipeline;
pub mod text;
