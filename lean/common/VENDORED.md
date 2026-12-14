# 사본 기록 (VENDORED)

`kr-delegation-atlas`의 공통 `LawKr` 커널 사본이다. 표는 `kr-law-atlas`(`gen/`)에서 가져온 판의 SHA-256 해시다.

- 원본 프로젝트: `kr-law-atlas` `gen/` (최초 복사: `2026-12-11`, 고정 스냅샷 동기화: `2026-12-13` — `Fault.lean`·`Examples.lean` 추가 생성자 `FaultKind.basisGap`·`Evidence.noDelegWord` 및 `t14`/`f9`/`f10` 반영)
- 스냅샷 고정 안내 (`2026-12-14` 읽기 전용 재대조): 아래 표는 검증된 `2026-12-13` 동기화 스냅샷의 SHA-256이다. `../lean-toolchain`, `LawKr.lean`, `LawKr/Kernel/Basic.lean`, `LawKr/Kernel/Norm.lean` 4개 파일(Lean 파일 기준 3/5)은 형제 저장소(`kr-law-atlas` `gen/`)와 바이트 단위로 동일하며, 형제 저장소의 `Fault.lean`(183줄 vs 사본 133줄) 및 `Examples.lean`(109줄 vs 사본 93줄)은 `2026-12-13` 스냅샷 이후 `splitSlash`/`levelSlipRel`/`noChildren`/`gapOrder`가 추가되었다. `kr-delegation-atlas`는 7개 라이브러리 통합 증명의 재현성 유지를 위해 검증된 `2026-12-13` 커널 스냅샷을 의도적으로 고정 유지한다.
- 도구 체인: 상위 `../lean-toolchain`에 `leanprover/lean4:v4.35.0` (코어 전용, Mathlib 미사용)

| 사본 경로 | 원본 경로 | SHA-256 |
|---|---|---|
| `../lean-toolchain` | `gen/lean-toolchain` | `ca5f1f601d34c49079e38d7e7041eb0f2a9c227fbc1df0f404820069a052330c` |
| `LawKr.lean` | `gen/LawKr.lean` | `a41b56641e4a2e580416296a0d074ad5588304f9382369b376c22d60997b511f` |
| `LawKr/Kernel/Basic.lean` | `gen/LawKr/Kernel/Basic.lean` | `17aef0f052bf45a7c6de8deb536c5ca00d111c318f592f1b851f30c3f3c4483e` |
| `LawKr/Kernel/Examples.lean` | `gen/LawKr/Kernel/Examples.lean` | `6400524987a8ab9a1ce3865ae6e7e792f275ed7da98fc1c8316017a64fdaa7fb` |
| `LawKr/Kernel/Fault.lean` | `gen/LawKr/Kernel/Fault.lean` | `09b965ab9dc8ac7bd9f422c8625eeac11d66daa8a9ee821fd3f152582f9ebda9` |
| `LawKr/Kernel/Norm.lean` | `gen/LawKr/Kernel/Norm.lean` | `5f682fe5d8679c4062b4b4122ce6725057d7d10c4ae61478197d0cfc4211526c` |

원본은 `kr-law-atlas` 저장소(Lean 파일·데이터 CC0 1.0 Universal, `kr-law-atlas` `LICENSE-DATA` 참고; 코드 라이선스는 `LICENSE` MIT)에 있다.
