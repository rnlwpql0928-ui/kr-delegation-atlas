# Contributing to `kr-delegation-atlas`

`kr-delegation-atlas`는 한국 전문 분야 법령의 위임 사슬(법률 → 시행령 → 시행규칙 → 행정규칙·별표 → 자치법규)을 Lean 4(코어 전용, Mathlib 미사용)로 형식화하고, 국가자격 시험 범위 연계 2D 학습 지도를 만드는 비영리·학습·참고용 오픈소스 프로젝트입니다.

이 저장소는 법률 자문이 아니며, **모든 결과는 「불일치 후보 + 근거 조문(원문 SHA-256) + 아는 방법(증명 / 기계 검사 / 모델 읽기) + 사람 확인 여부」** 꼴로만 냅니다.

---

## 1. 받는 기여 (4가지 통로 · `docs/04_설계.md` §6)

### ① 불일치 후보 사람 확인 (`human_checked` 승격 PR)
기계 검사·교차 모델 검수 단계에서 생성된 후보는 기본적으로 `human_checked: false` (`human_verified: false`)로 기록됩니다. 사람이 원문을 직접 대조해 확인한 경우 PR로 승격할 수 있습니다.

필수 포함 항목:
1. 후보 ID 및 대상 노드 ID (`spec/ids.md` §1 규격 준수)
2. 상위·하위 근거 조문 **원문 그대로(verbatim) 각 한 줄**과 원문 UTF-8 `quote_sha256` · 출처 파일 `source_sha256`
3. 확인한 판본의 **시행일(`YYYYMMDD`)** 및 공식 출처 링크(`https://www.law.go.kr/...`)
4. **「같은 대상·같은 양」 판정 근거** (비교 단위·예외 조항 일치 여부)
5. 해당 후보 레코드의 `human_checked` / `human_verified` 갱신(`false` → `true`) 및 확인 인원 수 반영

### ② 새 위임 사슬 추가 (`spec/chains.csv`)
- 상위 조문 노드 ID (`spec/ids.md` §1 정규식 통과)
- 위임 문구 원문 그대로(줄임표·의역 금지)와 `quote_sha256`
- 상위 숫자 범위(상한·하한·가감 비율) 및 법제처 위임 연결 조례 수

### ③ 국가자격 시험 범위 대응 (`domains/*/study.json`)
- **공식 시험 시행계획 공고 원문 링크 및 공고 번호**(예: 한국산업인력공단 큐넷 공고) 필수
- 공고에 적힌 과목 → 법령 → 장·절 단위를 그대로 따름(공고에 없는 조 단위로 임의 확장·축소 금지, 한정 문구가 있으면 `한정 있음` 표시)
- 모든 노드 ID는 `spec/ids.md` 규격을 통과해야 함

### ④ 정정 요청 (Issue)
- 잘못 추출된 숫자, 누락된 단서·전제조건, 깨진 노드 ID, 오탐(FP) 제보
- 반드시 공식 법령 원문(`law.go.kr`) 또는 공식 공고 링크를 함께 첨부

---

## 2. 받지 않는 것

- 위법·위반 여부나 유불리를 단정하는 법률적 결론 문장
- 1차 원문 링크·SHA-256 없는 요약이나 추정
- 비공개 자료, 개인 절대 경로, 계정 이름, 개인 이메일, API 키·토큰·쿠키·`.env`
- 제3자 저작물 본문 (한국산업표준 KS 본문, 사설 수험서·학원 해설 본문 등 — 이름·번호·공식 링크만 인용)
- Lean 금지어(`sorry`, `admit`, `axiom`, `unsafe`, `native_decide`) 또는 Mathlib 의존성 추가

---

## 3. 라이선스 동의 (PR 필수 체크)

모든 PR 본문에 아래 동의 표시를 남겨야 병합할 수 있습니다(`docs/04_설계.md` §5–6):

- [ ] 이 PR의 **코드·스크립트** 기여물은 `LICENSE-MIT` (MIT License)로 공개하는 데 동의합니다.
- [ ] 이 PR의 **Lean 파일·데이터·문서** 기여물은 `LICENSE-CC0-1.0` (CC0 1.0 Universal)로 공개하는 데 동의합니다.
- [ ] 제3자 저작물 본문(KS 본문, 사설 수험서 등)과 개인 경로·비밀정보·법률 결론 문장이 포함되어 있지 않음을 확인했습니다.

---

## 4. PR 전 로컬·자동 검증 기준 (`.github/workflows/ci.yml`)

PR을 올리면 CI가 아래 4개 관문을 자동으로 검사합니다:

1. **위생·중립성 검사 (`hygiene`)**: 개인 경로·이메일·시크릿·`.env`·법률 결론 단정 문구 `0`건.
2. **Rust 도구 검증 (`rust`)**: `tools/` 하위 모든 크레이트에서 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` 실패 `0`건.
3. **통합 Lean 4.35 검증 (`lean`)**: `lean/lean-toolchain`(`v4.35.0`, Mathlib 미사용)으로 `lean/` 통합 `lake build` 종료 `0`, 경고 `0`, 금지어 `0`, 전 라이브러리 `CoreM` `Lean.collectAxioms` 감사(`NONSTANDARD=0`).
4. **정적 2D 학습 지도 검증 (`site`)**: `tools/sitegen` 이중 생성 결정성 일치(`DOUBLE_GEN_MATCH=TRUE`), `sitegen check` 통과, `BAD_QUOTES_NO_SHA=0`, `DUP_INPUTS=0`.

로컬 커밋 훅 설정(Git for Windows):
```powershell
git config --local core.hooksPath .githooks
```
`lean/lean-toolchain`, `lean/lakefile.toml`, `lean/common` 변경을 스테이징하면 `.githooks/pre-commit` → `.githooks/lean-build.ps1`이 전체 통합 빌드를 검증합니다.
