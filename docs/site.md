# 2D 법령 학습 지도 정적 웹 UI (`site/`, `tools/sitegen/`)

`kr-delegation-atlas`의 3대 차별축 — (1) 상위법 숫자 범위 ↔ 전 지자체 조례 수치 Lean 4 커널 증명 대조, (2) 별표 결정표(HWP5/HWPX 포함) 실행화, (3) 국가자격 시험 범위 연계 2D 학습 지도 — 을 순수 정적 HTML/CSS/JS로 프리렌더하는 결정적 생성기(`tools/sitegen/`)와 산출물(`site/`), 그리고 재현 가능한 종단간 검증 하네스(`verify-learning-map`)를 기록한다.

> 학습·참고용 실험이며 법률 자문이 아니다. 효력은 관보와 국가법령정보센터 원문에 따르며, 모든 화면은 **불일치 후보 + 근거 조문(원문 SHA-256) + 아는 방법(`λ 증명` / `기계` / `읽기`) + 사람 확인 여부(`human_checked` vs `model_reviewed`)** 만 분리 표기한다.

---

## 1. 아키텍처와 파일 구성

| 경로 | 역할 | 특징 |
|---|---|---|
| `tools/sitegen/` | 순수 Rust 2021 정적 사이트 생성기 (`sitegen 0.1.0`) | 외부 크레이트 0개 (`Cargo.toml` zero-dep), `#![forbid(unsafe_code)]`, 빌드 중 외부 네트워크 호출 0건, 임시 파일 → 원자적 교체 쓰기 |
| `tools/sitegen/src/{sha256,json,csv,ids}.rs` | FIPS 180-4 SHA-256, 결정적 `BTreeMap` JSON, RFC 4180 CSV, `spec/ids.md` v1 경계 검증 | 허용 공식 도메인(`law.go.kr`, `q-net.or.kr`, `kira.or.kr`, `creativecommons.org`, `opensource.org`) 외 HTTPS 외부 링크 차단 |
| `tools/sitegen/src/{model,ingest,html,render,lib,main}.rs` | 도메인·조문·숫자 사슬·후보·Lean·별표 결정표 적재 및 프리렌더 HTML/JSON-LD/`robots.txt`/`llms.txt` 생성 | `sitegen build`, `sitegen check`, `sitegen manifest` 3개 서브커맨드 제공, 내장 위생·JSON-LD·`<script>` 비율 게이트 탑재 |
| `tools/sitegen/assets/{tokens.css,components.css,app.js}` | 정적 디자인 토큰, 레이아웃 CSS, 점진적 향상 JS | 초기 DOM 텍스트 변이 0건(`BVR = 100%`), JS 없이도 1~4층 전체 정보 열람 가능 |
| `tools/sitegen/scripts/verify-learning-map.ps1` | 재현 가능한 콜드 종단간 검증 하네스 | 이중 생성 SHA-256 일치 → `sitegen check` → 임시 로컬 HTTP 서버 → Playwright Chromium E2E → `boteye check` + `boteye xray --render-chrome` → 고아 프로세스 0 검증 및 임시 디렉터리 휴지통 정리 |
| `tools/sitegen/scripts/verify_browser.py` | Playwright Chromium 헤드리스 E2E 및 1440/1024/390 반응형 오버플로 검증 | `# rust-exception: platform` (헤드리스 브라우저 엔진 바인딩) |
| `site/` | 생성된 정적 사이트 산출물 (20개 파일, 3,851,506 B) | `index.html`, `chains.html`, `candidates.html`, `lean.html`, `domains/{tax,customs,building,fire,housing,osh,envfood,local}/index.html`, `robots.txt`, `llms.txt`, `.nojekyll`, `data/{map,build}.json`, `assets/*` |

---

## 2. 공유 디자인 토큰 출처와 WCAG 대비 검증 (`site/assets/tokens.css`)

`site/assets/tokens.css`는 자매 프로젝트 `kr-law-atlas`의 `site/assets/tokens.css`(읽기 전용 참조)를 그대로 승계하고, 학습 지도 전용 의미 토큰 3종(`--c-exam`, `--c-range`, `--c-unverified`)을 추가했다.

- **원본 출처**: `kr-law-atlas` `site/assets/tokens.css`
- **원본 SHA-256**: `5f0927ef1329d98701dd00c5c1571342b8c69317d108eee03053dfce8ab46d07`
- **본 저장소 `site/assets/tokens.css` SHA-256**: `aba81366f3e5186f8fa781d3af14357fa8ba93357916ac0982b5d79a84bc43ae`

| 확장 토큰 | 16진수 값 | `--c-bg` (`#f6f5f1`) 대비 | `--c-surface` (`#ffffff`) 대비 | 전용 소프트 배경 대비 | 병행 비색상 단서 |
|---|---|---|---|---|---|
| `--c-exam` | `#8a1f41` | **8.18 : 1** (AAA) | **8.92 : 1** (AAA) | `--c-exam-soft` (`#faeef2`) **7.89 : 1** | `◆ 시험 범위` 기호 + 2.5px 실선 테두리 |
| `--c-range` | `#0e5e68` | **6.83 : 1** (AA+) | **7.45 : 1** (AAA) | `--c-range-soft` (`#e3f2f4`) **6.48 : 1** | `[a, b]` 범위 막대 + `●` 범위 안 / `▲` 범위 밖 후보 |
| `--c-unverified` | `#636871` | **5.13 : 1** (AA) | **5.60 : 1** (AA) | `--c-surface-sunk` (`#f2f1ec`) **4.96 : 1** | `○` 빈 원 + 점선 테두리 (비교 보류) |

---

## 3. 데이터 계약과 자동 발견 (`domains/`, `results/`, `spec/`, `lean/`)

`sitegen`은 고정 하드코딩 없이 저장소 트리를 결정적으로 스캔(`BTreeMap`/`BTreeSet` 정렬)해 실제 검증 자료를 통합한다.

- **분야 자동 발견 (`domains/*/study.json`, `bundle.json`, `hierarchy.json`)**:
  - `taxcus.study.v1`(`tax`, `customs`)과 `study.v1`(`building`, `fire`, `housing`, `osh`, `envfood`), 그리고 `bundle.json`의 `"laws"` 및 `"statutes"` 두 배열 스키마를 모두 지원한다.
  - Wave 2 `@osh` 최종 산출물(`domains/osh/{study,bundle,hierarchy}.json`, `results/osh/{candidates.jsonl,scan_summary.json,summary.json,poteto_controls.json}`, `lean/osh/`)이 자동 발견되어 `site/domains/osh/index.html`(5개 법령, 3개 국가자격 시험, 7개 불일치 후보, 89개 Lean 정리, `.olean` SHA-256 `2fae378edbd516955c6e9d7c198a78fc60ba52795578159d07e614a6e314e6df`, 음성 대조 10/10 반박)로 자동 포함된다.
  - Wave 3·4 `envfood`(`domains/envfood/{bundle,hierarchy,study}.json`, `results/envfood/{candidates.jsonl,upper_numbers.jsonl,poteto_controls.json,summary.json}`, `lean/envfood/`)가 자동 발견되어 `site/domains/envfood/index.html`(11개 중앙법령, 공식 중대재해법 ID `013993`/`014159`, 4개 시험·연계 범위, 12개 불일치 후보, 60개 수치 경계 결정표, 95개 Lean 정리, `.olean` SHA-256 `e3d9a5f04c4359671fdf3b74673d8e0f53e593ad15a1d5631f14f77dd92f79cd`, 음성 대조 15/15 반박)로 자동 포함된다.
  - HWP `results/hwp/poteto_controls.json`(6/6 음성 대조 반박) 및 확장 `results/local/{l5_values.jsonl,candidates_verified.jsonl,poteto_controls.json,summary.json}`(6,009 L5 수치, 642 후보 전수 조문 문맥 복원·`moved` 2건 [`D07`/`D09`] 구분 및 +30 표본 `sample30_verdict` `29 TP / 1 FP [D14]`, `.olean` SHA-256 `ea31ca2e9690974b2a848444b7bf39e41511d6a83241d5f7419e3809ff94e497`, 추가 2/2 음성 대조 반박)까지 자동 통합되어 전체 음성 대조 **58 / 58 반박**이 표시된다.
- **HWP5/HWPX 별표 통합 (`results/hwp/`)**:
  - `results/hwp/summary.json`(21개 원문 파일, 888셀, parsed 696, merged_header 80, review 112, unparsed 0, 수치 313건), `results/hwp/tables.jsonl`(행/열 좌표·원문·유리수 파싱값·`source_sha256`), `results/hwp/sample30_verification.json`(COS 30/30 TP + AIS-Web 30/30 TP = 0.0% FP, `human_checked: false`, `model_reviewed: true`), `results/local/brokerage_16sido_summary.json`(16개 시·도 주택 중개보수 조례 HWP 별표 현황: 13개 `HWP 추출` + 3개 `상위 규칙 준용`, 모두 `기계` 배지·Lean 증명 귀속 없음)을 `lean.html` 결정표 및 검증 현황에 수록한다.
- **4층 화면 구조 (`docs/05_학습지도.md`)**:
  1. **1층 (분야 + 시험 범위 겹쳐 보기)**: 8개 분야(`세무`, `관세`, `건축`, `소방`, `주택·부동산`, `산업안전`, `환경·식품·중대재해`, `기초 · 자치법규`) + 17개 시험·학습 범위(국가자격 시험 16 + 중대재해처벌법 연계 참고 범위 1) 공고 원문 단위 준수(`한정 있음` 라벨 및 공식 공고 링크 표기, 빈출 예측·정답·법률 단정어 0건). `site/domains/housing/index.html`에서는 공인중개사 2차 부동산공법 6개 시험 법률 전체 구성을 **수록 완료 4법**(국토계획법·도시정비법·주택법·건축법)과 점선 **「아직 싣지 않은 법령」 2법**(도시개발법·농지법 · `한정 있음: 부동산 중개에 관련되는 규정` · 한국산업인력공단 큐넷 공고 제2026-117호 출처 링크)으로 정직하게 구분해 표시한다(가짜 Lean 0건, 부풀림 0건).
  2. **2층 (2D 고정 열 법령 묶음)**: `kr-law-atlas`와 동일한 고정 6열(`헌법 | 법률 | 대통령령 | 총리령·부령 | 행정규칙 | 자치법규`) + 미수록 법령 점선 칸(`아직 싣지 않은 법령`, `한정 있음`·공식 출처 링크 병기), 열당 최대 24정류장, `자치법규` 열 광역 단위 `#region-select` 실시간 필터.
  3. **3층 (조문 원문 & 숫자 사슬 띠)**: 조문 원문·시행일·엄격 소문자 64-hex 원문 SHA-256·위임 연결 + 전체 84/84 숫자 사슬 선택기(`#chain-select`)·상위 범위 `[a, b]` 막대·범위 밖(`in_range == false`) 전수 우선 표시(`dots_total`/`dots_shown` 명시 및 상한 시 `표시 X / 전체 Y건 · 범위 밖 우선` 고지)·비즈웜 분포 마커·비겹침 알약 선택 버튼(`.dot-pills`)·좌우 조문 원문 병렬 대조.
  4. **4층 (Lean 4.35 증명 보기)**: 모듈·정리 목록, `leanprover/lean4:v4.35.0`(Mathlib 미사용), 방법 배지(`λ 증명` / `기계` / `읽기`), `#print axioms` 표준 공리 여부, 항진 방지 음성 대조(Negative Controls) 통과 현황.
- **현재 빌드 실측 집계 (`site/data/build.json`, `site/llms.txt`)**:
  - 분야 **8개**, 수록 중앙 법령 **165건**(연결 자치법규 **1,466건** 별도 추출 — 우선 수집 1,466 / 계획 3,499건 기준), 자치법규 위임 사슬 **514건**(`local` 통합 표기), L5 숫자 범위 경계 **84건**, 지자체 추출 수치 **6,009건**, 자치단체 기관코드 **248곳**, 불일치 후보 **1,369건**(`human_checked: 0`, `model_reviewed: 106` [`bldfire` 27 + `housing` 표본 30 + `osh` 7 + `local` 델타 30 + `envfood` 12]), Lean 4 모듈 **165개 / 정리 1,389건**, 연결 시험·학습 범위 **17개**(국가자격 시험 16 + 중대재해처벌법 연계 참고 범위 1).
  - 조문 원문·실디스크 바이트 SHA-256 무결성 불변식(`N7`): `site/data/map.json` 전체 조문 중 엄격 소문자 16진수 `^[0-9a-f]{64}$` `source_sha256`이 없는 비원문 학습 개념 요약 162건은 `study_summary` 필드로 분리(`quote == ""`, `학습 개념 요약 · 원문 아님` 배지 명시, `BAD_QUOTES_NO_SHA=0`)하고, 모든 문자열 접두 절단은 UTF-8 문자 경계 안전 헬퍼(`take_char_prefix`)만 사용한다. 또한 `sitegen build`·`sitegen check`는 경로 정규화(`CurDir` 제거, `..`·절대경로·심볼릭 링크 거부), 대소문자 무시 추적 접두 판별(`domains/`, `results/`, `lean/`, `spec/`, `tools/`), `results/` 전 하위 디렉터리 재귀 스캔, 다중 출처 키(`source_ref`/`source`/`file`/`source_file`) fail-closed 검증을 거쳐 추적 저장소 파일 215개 빌드 입력과 187개 출처 참조의 실제 디스크 파일 바이트 SHA-256을 직접 재계산 대조(`STALE_SHA=0`)하며, gitignore된 비추적 수집 원본(2,939건) 역시 엄격 소문자 64-hex 형식을 강제한 뒤 `untracked_upstream_scope: "source_manifest_at_extraction"`으로 명확히 분리해 클린 클론 CI에서도 오실패 없이 검증한다. `envfood` 상위법 수치 경계표 60/60 전행은 누락 없이 표시하며 하위 조례 비교 없는 기준 상수는 정직하게 `상위법 기준값` + `기계` 배지로, 16개 시·도 중개보수 HWP 현황 16/16행은 `HWP 추출`(13곳) / `상위 규칙 준용`(3곳) + `기계` 배지로 구분한다.
  - 이중 라이선스 메타데이터: 전 페이지 JSON-LD `@graph`(`#dataset` CC0 1.0 + `#code` MIT `SoftwareSourceCode`), 하단 푸터 링크, `site/llms.txt`에 코드 `MIT`(`LICENSE-MIT`) · Lean/데이터/문서 `CC0 1.0`(`LICENSE-CC0-1.0`)을 그라운딩하여 명시한다.

---

## 4. 상태 전이 계약 (`verify-learning-map.ps1` 및 `sitegen` 실행 수명주기)

| 단계(상태) | 진입 조건 | 소유자 | 불변식 | 실패 시 전이 | 완료·정리 동작 | 증거 위치 |
|---|---|---|---|---|---|---|
| `1_DOUBLE_GEN` | `sitegen` 바이너리(`-SitegenBin` 또는 `target/release`) | `verify-learning-map.ps1` | 두 독립 출력 디렉터리의 파일별 SHA-256 매니페스트 완전 일치(`m1 == m2`), `warnings == 0` | 예외 발생 → `finally`로 이동(Exit != 0) | 임시 디렉터리 `gen1`/`gen2` 보존 후 `finally`에서 휴지통 이동 | `tree_sha256`, `DOUBLE_GEN_MATCH=TRUE` |
| `2_SITE_CHECK` | `1_DOUBLE_GEN` 통과 | `sitegen check` | 디스크 `site/`가 재빌드 트리와 바이트 일치, 위생 0건, JSON-LD 정합, `<script> <= 50%` | 예외 발생 → `finally` | 읽기 전용 비교, `site/` 변조 없음 | `mode=check ... warnings=0` |
| `3_HTTP_SERVE` | `2_SITE_CHECK` 통과 | 로컬 Python `QuietServer` (`127.0.0.1:0`) | 임시 포트 바인딩, stderr 파이프 무차단(`log_message` 무음), 프로세스 `StartTime` 기록 | 포트 타임아웃/조기 종료 → `finally` | `finally`에서 `PID + StartTime` 대조 후 강제 종료·고아 0건 검증 | `ephemeral_port`, `ORPHAN_SERVERS=0` |
| `4_BROWSER_E2E` | `3_HTTP_SERVE` HTTP 200 응답 | `verify_browser.py` (Playwright Chromium) | 전 경로 HTTP 200, 콘솔/페이지/요청 오류 0, 깨진 링크 0, 필터·시험·조문·사슬 점·Lean 탭 상태 전이 통과, 1440/1024/390 가로 넘침 0 | Assertion 실패 → `finally` | 브라우저 컨텍스트 닫기 후 JSON 영수증 반환 | `browser.status=PASS`, 7장 스크린샷 |
| `5_BOTEYE_GATE` | `4_BROWSER_E2E` 통과 | 로컬 `boteye` CLI | `boteye check` 전 HTML 100% PASS, `boteye xray --allow-local --render-chrome` 전 대상 `verdict=pass`, `script_ratio <= 85%`, `BVR >= 85%`, `llms.txt` 정상, 차단 검색봇 0, 숨은 인젝션 0 | 게이트 실패 → `finally` | JSON 영수증 저장(`-ReceiptOut`) 후 `finally` 서버 종료 및 임시 폴더 휴지통 정리 | `boteye_check`, `boteye_xray` |

---

## 5. Rust CI · 결정성 · `verify-learning-map` · `boteye` 검증 영수증

### 5.1 Rust 도구 검증 (클린 클론 원격 ARM64 Rust 빌드 환경, `CARGO_INCREMENTAL=0`)
- **명령**:
  ```sh
  cargo fmt --check && cargo clippy --release --all-targets -- -D warnings && cargo test --release -- --nocapture
  ```
- **실행 영수증**: 클린 클론(gitignore 비추적 원본 디렉터리 부재 상태) 빌드·검증 통과 (exit `0`, `27.0s`)
  - `cargo fmt --check`: **PASS**
  - `cargo clippy --release --all-targets -- -D warnings`: **0 warnings PASS**
  - `cargo test --release`: **18 / 18 PASS** (단위·게이트 테스트 5건 + 고정 시드 `0x517E_2026_0001..0004` 속성 테스트 4건 + 미니 저장소 이중 생성·`osh`/`hwp` 자동 발견 통합 테스트 1건 + 8개 분야 `envfood` 자동 발견·이중 라이선스 JSON-LD 그라운딩 통합 테스트 1건 + 블라인드 감사 회귀 테스트 7건: 전체 사슬 선택·범위 밖 우선·상한 고지, 엄격 64-hex 검증·UTF-8 문자 경계 안전성, 조·항·호 가지번호 한국어 표기 `제43조의2`/`제84조의3제1항`, 추적 저장소 파일 실디스크 바이트 SHA-256 검증·1바이트 변조 차단, 공인중개사 2차 부동산공법 6개 시험 법률 정직 카드 4+2 및 `llms.txt` 반영, `./`/`..`/`source_ref`/빈경로 차단·60/60 전행 렌더링·`상위법 기준값` 정직 상태 검증, 16개 시·도 중개보수 HWP `HWP 추출`/`상위 규칙 준용` 정직 라벨·대소문자 무시 추적 접두·중첩 `results/**` 재귀 스캔·비추적 엄격 64-hex 강제·`study.json`/JSONL fail-closed 검증)

### 5.2 `verify-learning-map` 콜드 종단간 실행 영수증
- **재현 명령**:
  ```powershell
  powershell -ExecutionPolicy Bypass -File tools/sitegen/scripts/verify-learning-map.ps1
  ```
- **이중 생성 결정성 (8개 분야 `envfood` + 확장 `local` L5 6,009건 + 이중 라이선스 + 대소문자 무시·`results/**` 재귀 실디스크 바이트 SHA-256 `N7` + 부동산공법 6/6 정직 카드·`llms.txt` + 60/60 기준값표 + 16시·도 HWP 정직 현황 반영, exit `0`, `27.0s`, `fmt`/`clippy`/테스트 `18/18` PASS)**:
  - `DOUBLE_GEN_MATCH=TRUE` (`files=20`, `bytes=3851506`, `warnings=0`, `inputs=215`, `DUP_INPUTS=0`, `BAD_QUOTES_NO_SHA=0`, `INVERTED_BRANCH_LABELS=0`, `STALE_SHA=0` [추적 입력 215 + 추적 출처 참조 187 실디스크 대조 + 비추적 2,939 엄격 64-hex 검증], 음성 대조 총 `58/58` 반박 반영)
  - `TREE_SHA256`: `596ca6bf350f42ac55af8aa12e818f190757124130b1779ade63ff73177684f5`
  - `sitegen check --root . --out out_a`: **PASS** (`warnings=0`), `boteye check`: **12/12 PASS**, `boteye xray --render-chrome`: **7/7 `BVR=100.0%` PASS**, `SITE_HYGIENE=0`, `ORPHANS=0`
- **Playwright Chromium 헤드리스 여정 (`ephemeral_port=50542`)**:
  - `routes_http_200`: **16 / 16** (`/` · `/robots.txt` · `/llms.txt` · `/chains.html` · `/candidates.html` · `/lean.html` · `/data/{map,build}.json` · 8개 `/domains/<slug>/index.html`)
  - `console_errors=0`, `page_errors=0`, `failed_requests=0`, `broken_links=0` (`internal_links_checked=14`)
  - 상태 전이: `domain_filter_ok=true`, `region_filter_seoul_visible=4`, `exam_overlay_matched=16` (`한정 있음` 확인·중복 접두 0건, `dimmed=90`), `envfood_exam_overlay_matched=1`, `candidate_domain_x_method_ok=true`, `envfood_upper_60_honest_ok=true` (60/60행·`상위법 기준값`·`badge--lean` 0건), `brokerage_16sido_honest_ok=true` (16/16행·`HWP 추출` 13 / `상위 규칙 준용` 3·`범위 안`/`.badge--lean` 0건), `housing_public_law_6_ok=true` (`loaded=4`, `stub=2` [도시개발법·농지법]), `sha_verification_scope_ok=true`, `article_select_node=KR:act:009410:20260701#100-2` (`#a=` URL 해시), `chain_select_options=84`, `chain_select_late_ok=true`, `strip_cap_disclosure_ok=true`, `strip_dots_visible=48` (비겹침 알약 클릭·`사람 미확인`+`SHA-256` 확인), `lean_pane_ok=true` (`v4.35.0`·`음성 대조`)
  - 반응형 가로 넘침: `1440px (1440/1440)`, `1024px (1024/1024)`, `390px (390/390)` — **0px 오버플로**
  - 고아 HTTP 서버 프로세스 검증: **`ORPHAN_SERVERS=0`**

### 5.3 `boteye` AI 크롤러 가시성 게이트 영수증 (`boteye v0.1.0`)
- **`boteye check site/ --min-bvr 0.85 --max-script-ratio 0.85`**: **12 / 12 HTML 페이지 ALL PASS** (`failed_gates=[]`, `script_ratio` `0.49%`~`1.58%`, 4-노드 `@graph` 그라운딩 0오류, 차단 검색봇 `0`, 숨은 인젝션 `0`).
- **`boteye xray <url> --allow-local --render-chrome --min-bvr 0.85 --max-script-ratio 0.85`**: **7 / 7 라이브 경로 ALL PASS (`BVR = 100.0%` 전수 실측)**:

| 경로 | Verdict | Script 비율 | 카나리아 원문 적중 | `llms.txt` | Chrome 실측 BVR |
|---|---|---|---|---|---|
| `/` | **PASS** | `0.65%` | `3 / 3` | `present (text/plain)` | **`BVR = 100.0%`** |
| `/chains.html` | **PASS** | `0.51%` | `2 / 2` | `present (text/plain)` | **`BVR = 100.0%`** |
| `/candidates.html` | **PASS** | `0.49%` | `2 / 2` | `present (text/plain)` | **`BVR = 100.0%`** |
| `/lean.html` | **PASS** | `0.74%` | `3 / 3` | `present (text/plain)` | **`BVR = 100.0%`** |
| `/domains/housing/index.html` | **PASS** | `0.65%` | `4 / 4` | `present (text/plain)` | **`BVR = 100.0%`** |
| `/domains/osh/index.html` | **PASS** | `1.58%` | `2 / 2` | `present (text/plain)` | **`BVR = 100.0%`** |
| `/domains/envfood/index.html` | **PASS** | `1.16%` | `2 / 2` | `present (text/plain)` | **`BVR = 100.0%`** |

- **2축 `robots.txt` 정책**: 검색·실시간 인출 축(`OAI-SearchBot`, `Claude-SearchBot`, `ChatGPT-User`, `Claude-User`, `PerplexityBot`, `Perplexity-User`, `Googlebot`, `Bingbot`, `Applebot`) 9종 명시 허용, 학습 축(`GPTBot`, `ClaudeBot`, `Google-Extended`, `Applebot-Extended`, `CCBot`, `Bytespider`, `Meta-ExternalAgent`) 7종 공공 법령(저작권법 제7조) + CC0 1.0 자료 기준 분리 표기, 정책 충돌 `0`.

---

## 6. 시각 검수 및 위생 점검 기록

- **시각 검수(`design-base` Render Gate)**: 1440px(기본·시험 겹쳐 보기·2D 지도·숫자 사슬 띠·주택 분야), 1024px, 390px 총 7장의 실제 렌더링 스크린샷을 직접 검수하여 다음 3건을 식별·수정 후 재검증했다.
  1. 숫자 사슬 띠 동일 값(`4배`) 지자체 점 겹침 → 트랙 위 비즈웜 분포 마커 + 하단 비겹침 알약 선택 버튼(`.dot-pills`) 분리로 클릭 간섭 제거.
  2. 자치법규 열 긴 범위 배지에 의한 카드 제목 세로 눌림 → `.card-badges` 분리·`word-break: keep-all`·배지 래핑 적용.
  3. 요약 띠 3개 그룹 카드 높이 불균형 및 `bldfire` 모듈 경로명 `"fire"` 오귀속 → `.summary` 높이 정렬, 짧은 시험 버튼 라벨, `BldFire.` 접두 제거 후 도메인 분류 수정(건축 Lean 140 / 소방 Lean 31).
- **위생 및 격리 감사**:
  - `site/` 전체 20개 파일 및 `docs/site.md`, `tools/sitegen/scripts/verify-learning-map.ps1`에서 금지 법률 단정어·시험 예측 표현·라벨 중복 접두·내부 운영/원격 실행 키워드, 개인 홈 경로, 개인 이메일, 미완성 표식 히트 **0건**.
  - `tools/sitegen/{src,assets,scripts}` 내부 `no-comments`(`src/*.rs` 주석 0줄), `unsafe` 블록 0건, 개인 식별자·로컬 드라이브 경로·이메일 0건, 형제 저장소 `kr-law-atlas` 읽기 전용 무수정, `.githooks/*` 무수정 확인.
