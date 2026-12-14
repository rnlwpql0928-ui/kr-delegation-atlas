# kr-delegation-atlas

한국 전문 분야 법령을 법률 → 시행령 → 시행규칙 → 행정규칙(고시)·별표 → 자치법규(조례·규칙)까지 Lean 4(코어 전용, Mathlib 미사용)로 옮기는 비영리 오픈소스입니다. 기초(자치법규 위임 사슬 + HWP5/HWPX 별표)·세무·관세·건축·소방·주택·부동산(N1)·산업안전(N2)·환경·식품·중대재해(N3) 7개 Lean 라이브러리(8개 학습 지도 분야)와 정적 2D 학습 지도(`site/`)를 구축했습니다. 층 사이에서 숫자와 인용이 서로 맞지 않는 자리를 **불일치 후보**로 보이고, 공부할 때 따라가는 **국가자격 시험 범위 연계 2D 학습 지도**를 제공합니다.

- **공개 2D 학습 지도 (GitHub Pages)**: [https://rnlwpql0928-ui.github.io/kr-delegation-atlas/](https://rnlwpql0928-ui.github.io/kr-delegation-atlas/)
- **형제 저장소 (전 중앙법령 넓이 + 자본시장법 깊이)**: [rnlwpql0928-ui/kr-law-atlas](https://github.com/rnlwpql0928-ui/kr-law-atlas)

학습·참고용입니다. 이 저장소의 자료와 화면은 조문·경로·근거만 싣습니다. 위법·위반·유불리 단정 같은 법률적 결론은 싣지 않으며, 법률 자문이 아닙니다.

## 무엇을 하나 (3대 차별점)

1. **상위법 숫자 범위 ↔ 전 지자체 조례 수치 Lean 커널 증명 대조**: 법률·시행령 조문이 「대통령령으로 정한다」「조례로 정한다」로 넘긴 숫자(세율·요율·과태료·기간·건폐율·용적률 등)를 시행령·별표·전 지자체 조례까지 따라가, 하위 값이 상위가 준 범위 안에 있는지 Lean 4 정리·술어로 판정해 범위 이탈 후보를 찾습니다.
   - 예: 지방세법 제111조③ 「표준세율의 100분의 50의 범위에서 가감」 → 시·군·구세 조례의 세율
   - 예: 위험물안전관리법 제39조⑥ 「200만원 이하의 과태료」 → 시·도 조례의 과태료
2. **별표 결정표(HWP 별표 포함) Lean 실행화**: 법제처 마크다운 개방에서 제외된 별표(건축↔소방 용도·시설 기준 별표, 세율표, 위험물·산업안전 별표, 조례 중개보수·요금표 등)를 결정표로 옮겨 Lean으로 실행·대조합니다. Wave 2에서 순수 Rust HWP5/HWPX 결정표 파서·Lean 생성기(`tools/hwp/`)로 실제 공식 HWP5/HWPX 21개 파일(888셀)을 파싱·검증했습니다(전수 확장은 후속 확장 예정).
3. **국가자격 시험 범위 연계 2D 학습 지도 웹 UI**: 공인중개사·세무사·관세사·건축사·소방(소방시설관리사·소방설비기사)·산업안전·환경·식품(대기환경기사·식품기사·폐기물처리기사) 등 시험 공고 원문의 출제 범위 16개와 중대재해처벌법 연계 참고 범위 1개(총 17개 시험·학습 범위)를 조문·하위 법령·별표·조례와 Lean 판정 결과에 잇는 정적 2D 학습 지도(`tools/sitegen/`, `site/`)입니다.

모든 결과는 법률적 결론 없이 다음 네 항목으로만 냅니다.
- **불일치 후보** (판정이 아닌 검토 대기 목록)
- **근거 조문** (상위·하위 원문 각 한 줄, 시행일 판본, 원문 SHA-256)
- **아는 방법**: Lean 증명 / 기계 검사 / 모델 읽기
- **사람 확인 여부** (`human_checked` / `human_verified`: `true` / `false` 및 원문 대조 확인 수; 기계·교차 모델 검수만 마친 후보는 `false`로 명시 구분)

## 왜 만드나

- 법령 원문을 Lean으로 옮기는 공개 프로젝트가 여럿 있습니다(`docs/02_차별점.md`). `krlaw`, `klaw-lean4`, `FormalizeLaw-KR`, `Land-Use` 등을 원문으로 대조했습니다.
- 이 프로젝트(`kr-delegation-atlas`)는 전 법령 넓이 경쟁 대신 시험 범위로 묶은 전문 분야를 조례·별표까지 깊게 다룹니다.
- 조례·규칙까지 Lean으로 다룬다고 적은 곳(`klaw-lean4`), 조세·관세 법률·시행령·시행규칙 89개를 다룬 곳(`FormalizeLaw-KR`, 고시·별표 미포함), 여러 지자체 조례의 건폐율·용적률 값을 모은 계산기(`Land-Use`)는 이미 있습니다.
- 조사 시점(2026-12-11, `2026-12-14` 공개 직전 재확인)에 아래 세 가지를 한데 둔 곳은 찾지 못했습니다(「없다」가 아니라 「못 찾음」).
  - 상위법 숫자 범위 ↔ 전 지자체 조례 수치 Lean 커널 증명 대조(범위 이탈 후보)
  - 별표 결정표(HWP 별표 포함) Lean 실행화
  - 국가자격 시험 범위 연계 2D 학습 지도 웹 UI

## 지금 되는 것 (Wave 4 공개전 검증 기준)

| 항목 | 값 |
|---|---|
| 다루는 분야 (Wave 1~4 완료) | 기초(자치법규 위임 사슬 + HWP5/HWPX 별표)·세무·관세·건축·소방·주택·부동산(N1)·산업안전(N2)·환경·식품·중대재해(N3) (`8`개 학습 지도 분야) |
| 통합 Lean 4 워크스페이스 (`lean/lakefile.toml`) | 7개 라이브러리(`LawKr`·`TaxCus`·`BldFire`·`Housing`·`LawProLocal`·`Osh`·`EnvFood`), `165`개 `.lean` 파일, 소스 `theorem` `1,389`개(+`example` `84`개) · 커널 `thmInfo` `2,052`개 |
| 통합 `lake build` / 금지어 / 공리 | 통합 이중 클린 빌드 종료 `0`, 경고 `0`, 금지어(`sorry`·`admit`·`axiom`·`unsafe`·`native_decide`) `0`, `165/165` `.olean` 이중 빌드 SHA-256 일치(`a2d48d1f…`), `2,052/2,052` 표준 공리만(`NONSTANDARD=0`), `58/58` `decide` 음성 대조 반증 |
| 위임 사슬 수 / L5 범위 / 지자체 수치 | `spec/chains.csv` `514`줄, L5 상위 범위 `84`건, 지자체 추출 값 `6,009`건, 직렬 수집기(`<= 1 req/2s`) 자치법규 `1,466`건 누적 |
| HWP5/HWPX 별표 결정표 (`tools/hwp/`) | 공식 HWP5/HWPX `21`개 파일(`888`셀, `unparsed=0`, COS 30/30 + AIS 30/30 오탐 `0.0%`, `human_checked=false` / `model_reviewed=true`) |
| 불일치 후보 수 / 사람 확인 수 | `sitegen` 통합 집계 `1,369`건 (`model_reviewed=106` [`bldfire 27 + housing sample30 30 + osh 7 + local W3 delta 30 + envfood 12`], `human_checked=0` — 표본 교차 모델 오탐률 `<= 5%`) |
| 2D 학습 지도 정적 사이트 (`site/`) | `20`개 파일(`8`개 분야, `165`개 중앙 법령, `17`개 시험·학습 범위[국가자격 시험 `16` + 중대재해처벌법 연계 참고 범위 `1`], 공인중개사 부동산공법 6/6 정직 구성[수록 4 + 미수록 점선 2], `TREE_SHA256=596ca6bf…`), `boteye check` `12/12` PASS, `7/7` 라이브 경로 `BVR=100.0%`, Playwright E2E 오류 `0`건 |

숫자는 `tools/sitegen/`(`site/data/build.json`) 및 각 도메인 검증 영수증(`results/*/summary.json`, `results/*/poteto_controls.json`)에서 집계된 실측값입니다.

## Lean 전체 빌드

`lean/lakefile.toml`(`KrDelegationAtlas`)은 7개 라이브러리(`LawKr`·`TaxCus`·`BldFire`·`Housing`·`LawProLocal`·`Osh`·`EnvFood`)를 `srcDir`로 묶어 단일 `lean/lean-toolchain`(`leanprover/lean4:v4.35.0`, 코어 전용, Mathlib 미사용) 아래에서 한 번에 빌드합니다. 각 도메인 폴더의 독립 `lakefile.toml`(`path = "../common"`)도 그대로 유지되므로 도메인 단독 빌드와 통합 빌드가 모두 동작합니다.

Git for Windows에서는 `git config --local core.hooksPath .githooks`를 한 번 실행합니다. 도구 체인(`lean/lean-toolchain`), 통합 설정(`lean/lakefile.toml`), 또는 공통 커널(`lean/common`) 변경을 스테이징하고 커밋하면, `.githooks/pre-commit` → `.githooks/lean-build.ps1`이 인덱스에서 읽은 소스 사본으로 7개 라이브러리 전체 통합 `lake build`를 실행하고 7개 루트 `.olean` 생성과 경고 `0`건을 확인합니다(원격 연산 도구가 없는 환경에서는 로컬 `lake`로 자동 폴백).

로컬 환경에서 전체를 한 번에 확인할 때는 `lean/`에서 `lake build`(Windows에서는 `%USERPROFILE%\.elan\bin\lake.exe build`)를 실행하고, 도메인 하나씩 확인할 때는 `lean/taxcus`, `lean/bldfire`, `lean/housing`, `lean/local`, `lean/osh`, `lean/envfood`에서 실행합니다.

## 한계

- 「불일치 후보」는 판정이 아니라 검토 대기 목록입니다. 모든 후보는 3단계 출처·검증 계약에 따라 투명하게 기록합니다: ① **아는 방법**(`증명`·`기계 검사`·`모델 읽기`), ② **근거 조문 원문과 SHA-256 해시**, ③ **검수 수준 구분**(교차 모델 표본 원문 대조 + 독립 검증 표본 확인 기준 오탐률 `<= 5%`, 그리고 사람이 원문으로 직접 확인했는지를 구분하는 `human_checked` / `human_verified`: `true` / `false` 플래그). 기계·모델 검수 단계에서 올라온 후보는 `human_checked` / `human_verified: false`로 명시해 사람이 원문으로 직접 확인한 후보(`true`)와 구분합니다.
- 법제처 위임 연결·체계도에 빠진 조례가 있을 수 있습니다(법제처 응답 안내 문구).
- 별표는 법제처가 마크다운으로 주지 않아(법제처 보도자료 2026-11-30) 따로 옮깁니다. 표 모양이 복잡한 별표는 늦어질 수 있습니다.
- 계획 단계 검증(`docs/01_스피어헤드.md`)은 0/3으로 통과하지 못했습니다. 이유는 가정한 값(사람이 쓰는 분, 쓰는 비율)이 결과를 좌우하기 때문입니다. 그 값을 재는 실험은 로드맵에 나눠 두었습니다(E1·E2는 1단계, E3은 4단계, E4는 공개 뒤).

## 문서

- `docs/01_스피어헤드.md` — 계획 검증 기록(판정 원문 그대로)
- `docs/02_차별점.md` — 비슷한 프로젝트 비교표와 근거
- `docs/03_분야확장.md` — 다음 분야 채점(법제처 조회·큐넷 통계 근거)
- `docs/04_설계.md` — 저장소 구조, Lean 프로젝트 합치기, 라이선스, 기여 통로
- `docs/05_학습지도.md` — 화면 설계
- `docs/06_로드맵.md` — 단계와 관문
- `docs/base.md` · `docs/taxcus.md` · `docs/bldfire.md` · `docs/housing.md` · `docs/osh.md` · `docs/envfood.md` · `docs/site.md` — 도메인·학습 지도 검증 보고
- `CONTRIBUTING.md` · `.github/workflows/ci.yml` — 기여 통로와 자동 CI 검증
- `spec/ids.md` — 노드 id 규격(행정규칙·자치법규·별표 확장)

## 출처

- 법령 원문·위임 연결·체계도·별표: 법제처 국가법령정보센터(`https://www.law.go.kr`)
- 시험 공고·통계: 큐넷(`https://www.q-net.or.kr`)
- 노드 id·Lean 핵심 꼴: [kr-law-atlas](https://github.com/rnlwpql0928-ui/kr-law-atlas)의 규격과 `LawKr/Kernel`을 사본으로 씁니다(공통 사본의 원본 경로와 SHA-256을 `lean/common/VENDORED.md`에 적음).

## 라이선스

- 코드·스크립트·도구: MIT (`LICENSE-MIT`)
- Lean 파일·데이터·문서: CC0 1.0 Universal (`LICENSE-CC0-1.0`)
- 법령·자치법규·행정규칙 원문은 저작권법 제7조(보호받지 못하는 저작물)의 1호 「헌법ㆍ법률ㆍ조약ㆍ명령ㆍ조례 및 규칙」, 2호 「국가 또는 지방자치단체의 고시ㆍ공고ㆍ훈령 그 밖에 이와 유사한 것」에 해당합니다.
- 국가·지자체가 아닌 곳이 낸 기술 기준(예: 한국산업표준 본문)은 싣지 않고 이름·번호·링크만 둡니다(`docs/04_설계.md` 5절).

## 기여

불일치 후보 확인(`human_checked` 승격 PR), 새 위임 사슬, 시험 범위 대응, 정정 요청을 받습니다. 모두 원문 링크가 있어야 하고, 결론 문장은 받지 않습니다. 자세한 절차와 라이선스 동의 체크리스트는 `CONTRIBUTING.md` 및 `docs/04_설계.md` 6절에 있습니다.
