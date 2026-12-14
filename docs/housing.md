# 주택·도시정비·부동산 거래 분야 (housing)

학습·참고용 자료다. 법률 상담이 아니다. 이 문서와 결과 파일에는 법령 이름·조문 번호·원문·숫자·경로만 싣는다. 기계가 찾은 자리는 「불일치 후보」라고 부르고, 후보마다 근거 원문(원문 SHA-256)과 아는 방법(증명 / 기계 검사 / 모델 읽기), 사람 확인 여부를 붙인다.

## 1. 대상 법령

핵심 묶음(기획 문서 `docs/03_분야확장.md` §4 N1):

| 묶음 | 법률 | 하위 법령 |
|---|---|---|
| 주택 공급·건설 | 주택법 | 주택법 시행령·시행규칙, 주택건설기준 등에 관한 규정·규칙, 주택공급에 관한 규칙, 공동주택 분양가격의 산정 등에 관한 규칙 |
| 정비사업 | 도시 및 주거환경정비법 | 시행령·시행규칙 |
| 공동주택 관리 | 공동주택관리법 | 시행령·시행규칙, 공동주택 층간소음의 범위와 기준에 관한 규칙 |
| 중개 | 공인중개사법 | 시행령·시행규칙 |
| 거래 신고 | 부동산 거래신고 등에 관한 법률 | 시행령·시행규칙 |

더한 법령(숫자 규칙이 많거나 같은 시험 과목에 나옴): 재건축초과이익 환수에 관한 법률, 주택임대차보호법, 빈집 및 소규모주택 정비에 관한 특례법, 민간임대주택에 관한 특별법, 공공주택 특별법(각 시행령·시행규칙). 총 15개 법률 묶음 34개 파일 목록은 `domains/housing/bundle.json` 및 `domains/housing/bundle_counts.json`, 핵심 5법 체계도·행정규칙 103건은 `domains/housing/hierarchy.json`에 두었다.

조례(시·도 「주택의 중개보수 등에 관한 조례」, 도시 및 주거환경정비 조례 등)와 상위법 사이의 숫자 범위 검사는 기초 갈래(`docs/base.md`)가 맡는다. 이 분야는 중앙 법령·행정규칙 안의 정합성과 상위법 숫자의 Lean화를 맡고, 중개보수 상한요율·정비사업 숫자 상한 42행을 `results/housing/upper_numbers.jsonl`로 내보냈다.

## 2. 원문

- 조문 글: legalize-kr(법제처 국가법령정보센터 원문을 Markdown으로 옮긴 공개 저장소)의 법령별 파일 34개와 파일별 커밋 목록. 판(시행일·공포번호·법령MST)은 파일 머리 칸을 그대로 쓴다.
- 별표 본문·법령 체계도·3단 비교·회귀 제개정이유: 법제처 국가법령정보센터 공개 원문(호출 기록 `calls.jsonl`, 35건: n=1~25 별표·체계도·3단비교, n=26~35 H3 개정본 `lsRvsDocInfoR.do` 제·개정이유, 2.5초 간격). 별표·조문 핵심 원문 7건은 `domains/housing/sources/`에 두었다.
- 대량 원문(전문·별표 전부·연혁·제개정이유) 82건 목록은 기초 갈래 수집기를 통해 보강하도록 정리했다.

## 3. Lean 숫자 규칙층 (`lean/housing/`)

- 공용 커널 `lean/common` (`LawKr`)을 `path = "../common"`으로 참조하고, 공용 `lean/lean-toolchain`(`v4.35.0`)을 쓴다(`VENDORED.md`). Mathlib 없이 Lean 4 코어만 사용한다.
- `Housing/Core/Bracket.lean`: 별표·조문의 금액·면적·세대수 칸을 **원문 비교말 그대로**(이상 `ge`·초과 `gt`·이하 `le`·미만 `lt`) 적고, 그것을 반열린 구간으로 바꾸는 함수와 그 바꾸기가 원문 뜻과 같다는 정리(`Cond.toIval_mem`), 그리고 「칸 목록이 빈틈·겹침 없이 나눈다(`tiles`) → 모든 자연수가 정확히 한 칸에 든다(`Cond.tiles_exactly_one`)」는 정리를 둔다.
- 수작업 표 모듈 6개 + `hnum` 결정적 생성 모듈 2개(`Housing/Gen/Brackets.lean`, `Housing/Gen/Ranges.lean` — 이중 생성 바이트 SHA-256 일치 확인)를 `Housing.lean`에서 모두 불러온다.
- `Brokerage/Fee.lean`·`Reconstruction/Charge.lean`의 단조성 정리는 1-스텝 보조정리(`mono_of_step`)로 증명해 O(k²) 분기를 O(k)로 줄였고, `Tenancy/SmallDeposit.lean`의 `regions_same`은 `rfl`로 검증한다.
- 수작업 표 6모듈의 원문 숫자·비교말 일치 여부는 **COS (`gpt-6-2-thinking xhigh`)** 와 **AIS-Web (`gemini-4-neon xhigh`)** 두 독립 모델군 교차 대조로 전수(별표 4 제1~21호·비고 포함) 확인했다(P0 오기 0건, P1 오기 0건).

| 모듈 | 원문 | 증명한 성질 |
|---|---|---|
| `Core/Bracket.lean` | 공용 구간·타일링 | 비교말↔반열린 구간 동치 · `tiles` → 모든 자연수 정확히 1칸 적중 |
| `Brokerage/Fee.lean` | 공인중개사법 시행규칙 별표 1·제20조 | 매매ㆍ교환·임대차 칸 빈틈·겹침 없음 · 한도액 = 다음 칸 요율 × 경계 · 상한 단조증가 · 제20조⑤1 문턱 = 별표 1 임대차 첫 경계 |
| `Reconstruction/Charge.lean` | 재건축초과이익 환수에 관한 법률 제12조 | 여섯 구간 빈틈·겹침 없음 · 「N원을 초과하는 금액」 문턱 일치 · 고정 금액 연속성 · 부담금 단조증가 |
| `Tenancy/SmallDeposit.lean` | 주택임대차보호법 제8조③, 시행령 제10조·제11조 | 「2분의 1」 세 자리 일치 · 제10조② 상한 내 · 두 조 지역 구분 문자열 일치(`rfl`) · 일정액 ≤ 보증금 상한 |
| `Construction/Community.lean` | 주택건설기준 등에 관한 규정 제55조의2 | ① 두 호 빈틈·겹침 없음(100세대 이상) · 1,000세대 연속 · 최소 면적 단조증가 · ③ 세 호 겹침·포함 관계 및 모든 자연수 `n`에 대한 최상위 호 동치(`facility_union_eq_top_all`) |
| `Supply/Points.lean` | 주택공급에 관한 규칙 별표 1 제2호나목 | 세 항목(40개 구간) 빈틈·겹침 없음 · 점수 단조증가 · 마지막 칸 = 가점상한(32·35·17, 합계 84) · 비고 2의 17점 = ③ 가점상한 |
| `Management/Defect.lean` | 공동주택관리법 제36조③, 시행령 제36조①·별표 4 | 제1~21호 기간 묶음(2·3·5년) 분할 · 지반공사 비고(10년) 포함 모든 기간이 「10년의 범위」 안 |
| `Gen/Brackets.lean` · `Gen/Ranges.lean` | `hnum` 결정적 생성 (34파일) | 문턱 묶음 17건(`tiles` 13 · 누적 4) + 위임 범위 53건 중 숫자 비교 가능 21건(`within` 21 · 넘침 0) |

- 빌드 검증(`lake build`, `LEAN_NUM_THREADS=2`): 12/12 작업 종료 0, 경고 0, 금지 토큰(`sorry`/`admit`/`axiom`/`unsafe`/`native_decide`) 0, Clean Build 1 = `37.58s`, Clean Build 2 = `34.71s`, `.olean` 10개 이중 빌드 SHA-256 일치(`6bcfc34f87bb43cf479e544457574a2d74e7874b8b3fa8d56481dc5b211ec96f`), 공개 정리 99/99개 `#print axioms` 표준 공리만 사용(비표준 0: 표준 공리 30 + 무공리 69).
- 공허참(vacuous truth) 반증 및 전건 적중 수 확인(비파괴 임시 검사, `results/housing/poteto_controls.json`): 수작업 6모듈 + 생성 2모듈의 전건 적중 증인 `#eval` 19항목 종료 0(`saleTable` 6, `leaseTable` 6, `steps` 6, `regions10` 4 + `dec10_2` 상한 발동/미발동 증인, `areaRows` 2, `facilityRows` 3, `Points` 40행, `Defect` 21/21 시설공사 적중 등), 고의 변형 음성 대조 10/10건 모두 Lean 4.35 `Tactic \`decide\` proved that the proposition ... is false`(종료 1, 구문·타입 오류 0)로 반증 확인.

## 4. 구조·참조 검사 (`tools/housing/hrefs` v3.2)

- 검사기 `tools/housing/hrefs` (Rust: `cargo fmt --check` PASS, `cargo clippy --all-targets -- -D warnings` PASS, `cargo test` **26/26 PASS** = 단위·회귀 21 + 시드 고정 생성·오라클 속성 시험 `tests/property.rs` 5종 700건, `no-comments` 감사 미해결 0건)가 34개 법령 본칙(`## 부칙` 앞)을 검사해 6종 불일치 후보를 낸다: `missing_target`(조·항·호·목), `deleted_target`, `orphan_delegation`, `number_words`, `stale_agency`, `stale_date`.
- v2(후보 89건, 표본 30건 중 헛짚음 13건 = 43.3%)에서 파악한 오탐 원인(바깥 법령 이어받기, `<img ...> ... </img>` 다중 행 산식, 폐지 부처명이 아닌 직위·약칭 `주무부`/`국토부`, 조 제목 매칭·벌칙/시행령 상위 조문 인용·괄호 정의 문구의 고아 위임 오탐)을 v3.2에서 모두 해소하고 `목`(`가목`~`하목`) 단위 검사와 `--subset` 모드를 추가했다.
- v3.2 실행 결과(`--today 20261213`, `results/housing/candidates.jsonl`·`candidates.csv`): 총 **50건** (`deleted_target: 1`, `missing_target: 12`, `orphan_delegation: 30`, `stale_date: 7`, `stale_agency: 0`, `number_words: 0`).
  - v2 표본 30건 회귀 대조: v2 진짜(TP) **15/15 유지(0건 손실)**, 판 차이 2/2 유지, v2 헛짚음 **13/13 해소(0건 잔존)**.
  - 신규 계층 표본 30건(`results/housing/sample30.jsonl`: `deleted_target` 1 + `missing_target` 12 + `stale_date` 7 + `orphan_delegation` 10) 독립 원문 대조:
    - **COS (`gpt-6-2-thinking xhigh`, `ad3c5f95`+`587a0ea7`)**: `TP` 19 · `VERSION_LAG` 11 · **`FP` 0 (0.00% ≤ 5%)** · `BLOCKED` 0
    - **AIS-Web (`gemini-4-neon xhigh`, `20261213150608-c2033f`)**: `TP` 21 · `VERSION_LAG` 9 · **`FP` 0 (0.00% ≤ 5%)**

## 5. 과거 개정본 회귀 시험 (`results/housing/regression.jsonl`)

- `legalize-kr` 과거 개정 이력에서 검사기 실행 전 잠근 10개 쌍(기대 줄 12줄: `missing_target` 6쌍, `deleted_target` 2쌍[4줄], `stale_agency` 2쌍)의 개정 전(`P`)·개정 후(`F`) 스냅샷 20개를 `hrefs` v3.2(`--subset`)로 검증했다.
- **결과**: 기대 줄 **11/12 통과** (사례 쌍 **9/10 통과** — `c03, c04, c05, c07, c08[3줄], c09, c14, a01, a04` 모두 `P` 검출 + `F` 해소). `c14`(`제2조제4호다목`)는 v3.2 `목` 단위 검사 추가로 `P` 검출·`F` 해소가 확인되었다.
- **제·개정이유 원문 검증**: 10/10 사례의 개정본 `F` 법령일련번호(`MST`)에 대해 국가법령정보센터 `lsRvsDocInfoR.do` 원문을 2.5초 간격으로 직접 조회해 실제 개정문 일치와 원문 SHA-256을 `results/housing/regression.jsonl`에 기록했다.
- **3-군 동일 명령 재현 증명 (`results/housing/poteto_controls.json`)**: 동일한 `hrefs --subset --today 20260416` 명령으로 개정 전(`Arm A`, 11/12 검출)·개정 후(`Arm B`, 12/12 해소)와 v3 오탐 함정 6종을 모두 담은 정상 근접 대조 스냅샷(`Arm C`, `near_miss_ctrl`, 0건 출력)을 함께 실행해 오탐 억제를 확인했다.
- **미검출 1건(`c10`)**: `공동주택관리법 시행령` 제98조①의 `(제1호 및 제8호의 사무를 수행하는 경우로 한정한다)`는 `제98조` 없이 바깥 법령 인용 뒤 괄호 안에 놓인 단독 호 인용이라 현재 `hrefs` v3.2는 오탐 방지를 위해 해석하지 않는다(재현 한계).

## 6. 학습 지도 자료 (`domains/housing/study.json`)

- 「공인중개사법 시행령」 별표 1(`domains/housing/sources/brokerdecree_288933_byeolpyo1.json`, 2025년 제36회 큐넷 응시 1차 80,387명·2차 33,247명)과 「공동주택관리법 시행령」 별표 7(`domains/housing/sources/aptdecree_287261_byeolpyo7.json`, 2025년 1차 18,683명·2차 3,791명) 공식 법령 원문을 `spec/ids.md` 노드 id 및 9개 개념·7개 의존 간선으로 연결했다(`docs/05_학습지도.md` §5 단위 규칙 준수, 민간 수험 교재·평가 문구 미포함).

## 7. 한계 및 유의 사항

- 원 미만·제곱미터 소수 처리: 원문에 단수 처리 규칙이 없는 자리는 옮긴이가 정했다(원 미만 버림, 면적은 0.1제곱미터 단위). 해당 모듈 머리에 명시했다.
- 별표 원문 PDF 미대조: 별표 본문은 법제처 텍스트 표 응답(JSON/TXT)에서 읽었으며, 원문 PDF(`flSeq`) 병합 셀 시각 대조는 별도 사람 확인 사항이다.
- `공공주택 특별법 시행규칙` 제13조의2(L321)의 `"국토부령으로 정하는 규모"`는 폐지 부처명이 아니라 현행 `국토교통부`의 비공식 약칭이므로 `stale_agency`에서 제외했다(같은 조 L319의 정식 명칭 `"국토교통부령"`과 표기 차이가 있음만 메모).
- `stale_date` 후보 중 과거 기준일·단계적 구간(예: 재초환법 제3조의2 `2017-12-31`, 주택공급규칙 제53조제12호가목 `2024-12-31`)은 기계 검사상 도과 날짜 후보이며 본칙 존치 적정성은 사람 확인 대상이다. `주택건설기준 등에 관한 규칙` 제6조의2①4가목의 `"2023년 6월 31일"`은 달력상 존재하지 않는 날짜 표기가 현행 법령 원문에 그대로 들어 있음을 확인했다.
- legalize-kr 스냅샷 중 일부 법률(`주택법` `2027-03-09`, `도시정비법`·`민간임대법`·`부동산거래신고법` `2027-09-09`, `공동주택관리법` `2028-05-13`)은 공포 후 시행 예정 판이 포함되어 있으며, `공공주택 특별법` 파일(메타 `2026-09-08`)에도 2027-03-09 시행예정 개정 조문(제27조⑦·제40조의7)이 혼입되어 있다. 판이 다른 두 법령을 맞댄 후보에는 `version_note`를 붙여 구분했다.
