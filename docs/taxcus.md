# 세무·관세 분야 — 방법과 한계

이 문서는 kr-delegation-atlas의 세무·관세 칸(`domains/tax`, `domains/customs`, `lean/taxcus`, `tools/taxcus`, `results/taxcus`)이 무엇을 어떻게 검증했는지 적는다. 결과는 「불일치 후보 + 근거 조문(원문 SHA-256) + 아는 방법(증명/기계 검사/모델 읽기) + 사람 확인 여부」만 싣고, 법률 결론이나 해석 문장은 넣지 않는다.

## 1. 묶음 지도 (T0) 및 원문 동기화

- 대상 법령: **76개**(세무 64개·23뿌리, 관세 12개·4뿌리; 핵심 대상 13개 법령 모두 법률·시행령·시행규칙 3단 포함).
  - `domains/tax/bundle.json`: 64개 법령, 조 6,820개, 별표 151개, 서식 2,145개, 최근 5년 개정 758회, 위임 줄(`domains/tax/delegation.csv`) 2,589건.
  - `domains/customs/bundle.json`: 12개 법령, 조 1,363개, 별표 101개, 서식 137개, 최근 5년 개정 113회, 위임 줄(`domains/customs/delegation.csv`) 427건.
  - 합계: **76개 법령, 조 8,183개, 본문 120,145줄, 별표 252개, 서식 2,282개, 최근 5년 개정 871회, 위임 줄 3,016건(`delegation_lower_missing = 0`)**.
- **76파일 정본 조문 대조 및 사본 동기화**:
  - legalize-kr 76개 사본을 법제처 공식 현행 본문 HTML(법제처 `lsInfoR.do` 현행 전문 HTML 스냅샷)과 전수 대조한 결과 69개는 조 목록 완전 일치, 7개에서 차이가 발견됐다(`증권거래세법` 법률·시행령, `교통ㆍ에너지ㆍ환경세법` 법률, `교육세법` 법률·시행령, `관세법 시행령` +제95조의2, `조세특례제한법` +제23조의2·제91조의26~28).
  - 7개 차이 법령은 공식 HTML 정본으로 동기화했고(`edition_match: 76/76`), 이미지로만 제공되던 `교육세법 제5조①` 세율표는 법제처 공식 MCP 소량 조회(2초 간격, 누적 49/50건)로 공식 `│호별│` 상자 표를 확보해 반영했다. 이로써 사본 누락에 따른 허위 `danglingRef`를 원천 제거했다.

## 2. T1 Lean 4 계산 규칙층 (`lean/taxcus`, `tools/taxcus/tables`)

Lean 4(`v4.35.0`, Mathlib 없음). 공통 커널(`lean/common`, `LawKr/Kernel`)을 경로 의존성(`path = "../common"`)으로 빌드한다.

- **핵심 모듈 (`TaxCus/Bracket.lean`)**: 세율표 한 줄의 구간 경계(이상/초과, 이하/미만), 누적 세액, 분수 세율, 기준 금액을 정의하고 다섯 가지 성질을 검증한다.
  1. 덮음(①)과 겹치지 않음(②): `wf rows = true`이면 시작 금액 이상의 모든 원 단위 금액이 정확히 한 줄에 든다(`wf_exactlyOne`, `wf_zero_exactlyOne`).
  2. 경계 한쪽 닫힘(③): `oneSided`.
  3. 구간 경계 이어짐(④): `cont` 및 `cont_boundary`.
  4. 교차 법령 배수 일치(⑤): `scaledEq` (`소득세↔개인지방소득세 1/10`, `법인세 1·2호↔법인지방소득세 1/10`, `법인·소득 기업업무추진비 1/1` 등 4쌍).
- **관세율 우선순위 (`TaxCus/Customs/Priority.lean`)**: 관세법 제49조제3호 범위와 제50조제2항 4개 순위(15개 조·호 참조, 전체 424개 조 목록 대조)의 존재성(`refs_exist`), 범위 내 포함(`refs_in_range`), 순위 간 중복 없음(`tiers_disjoint`)을 증명한다.
- **지방세 조례 가감 범위 (`TaxCus/Local/Adjust.lean` 및 `results/taxcus/upper_numbers.jsonl`)**:
  - `지방세법`(법령MST `282559`, 시행 `20260701`, 원문 HTML SHA-256 `506460cc9d368912522c2ee4219b18d8ca93178d8e1cb5d7f519d81ffac254ab`)의 13개 가감 조항(±50% 10개 사슬 + 정액 상한/인하 3개 사슬), 표준세율 9개, 정액 4개, 표준 누진표 6개를 Lean으로 옮기고 26/26 인용 일치(`results/taxcus/t1/local_quotes_check.json`)를 확인했다. `withinRel`은 `den != 0 && r.num ≤ r.den`, `rowsWithin`은 비공집합(`!std.isEmpty`) 불변식을 강제한다.
  - 조례 L5 대조용 **202개 상위법 숫자 경계**를 `results/taxcus/upper_numbers.jsonl`로 수출해 기초 트랙에 인계했다.
- **생성기 결정론 및 두 길 숫자 대조 (`tools/taxcus/tables`)**:
  - 릴리스 빌드·결정론 검증: `cargo fmt --check` 종료 0, `cargo clippy --release --all-targets -- -D warnings` 종료 0, 단위 시험 **25/25 통과**, 2회 연속 생성 `DOUBLE_GEN_IDENTICAL`, 생성 결과와 저장소 `lean/taxcus/TaxCus/Tables*` **24/24 파일 바이트 SHA-256 완전 일치**(통합 SHA-256 `a7b891ce89158734023a72c34ad8daf4836c945e7b9cc670f7a4c4508ef5e4d7`).
  - 두 길 숫자 읽기(결정적 Rust 추출 22표 vs 딥시크 1017 모델 읽기): 19표 일치, 3표는 모델 답의 표 이름 뒤바뀜으로 원문 줄 대조 후 Rust 채택(`results/taxcus/t1/route2_compare.json`). 현재 판 22표 후보 0건, 옛 판본 1,783 표-판 중 읽힌 749표 어긋남 0건(`results/taxcus/t1/history.jsonl`).
- **Lean 4 클린 2회 빌드, 공리 검사 및 반공허참(Anti-Vacuous-Truth) 음성 대조**:
  - 최종 통합 빌드·음성 대조(`lake build`, `LEAN_NUM_THREADS=2`, `exit_code=0`): **37/37 잡 종료 0, 경고 0, 금지어(`sorry`/`admit`/`axiom`/`unsafe`/`native_decide`) 0건**, 2회 클린 빌드 `.olean` **29/29 결정론 SHA-256 일치**(`2044a4eeeb6a7650bb1764143467305f86256973c118a9ea2f07d80ba6a01985`, 1차 74.36s / 2차 74.74s), 핵심 정리 **40건 `#print axioms` 표준 공리만 사용**(`AXIOMS_RC=0`).
  - 음성 대조(`results/taxcus/poteto_controls.json`): 22표·93구간·71인접경계쌍·4관세순위(15참조/424조)·13지방세조항 전건 비공집합(non-empty) 전제 히트 확인, 10개 변이 정리(`flip_gap`·`flip_overlap`·`flip_cont`·`flip_scale`·`flip_customs_dup`·`flip_customs_oob`·`flip_local_hi`·`flip_local_lo`·`flip_local_zero_den`·`flip_local_empty_rows`) `= false` 증명, 6개 의도적 파손 정리(`nc1`~`nc6`, 분모 0 및 빈 표 포함) Lean 커널 거절(`rc=1`) 확인, 단일 필드 변이 오라클 **278/278 탐지**(`results/taxcus/t1/mutate.json`).

## 3. T2 구조·참조 결함 정밀화 (`tools/taxcus/scan` v2 → v3.5) 및 표본 교차 검수

- **v2(후보 1,095건, 표본 오탐 50%) → v3.5(후보 631건) 주요 원인 수정**:
  - ⑳ 초과 원문자 항 분리(`㉑`~`㉟`·`㊱`~`㊿`·`<51>`+): `duplicateDesignation` 8건 → 0건.
  - 괄호·대괄호 어휘 스코프 스택 및 `같은 법`/`같은 법 시행령·시행규칙`/`같은 영`/`같은 규칙`/`같은 조`/`같은 항` 해소, `)이 영` 경계, 닫힌 괄호 외부법 누수 차단, `따옴표 안 인용` 스코프 분리.
  - 조약·협정 소수 조문(`제2.11조제5항`, `제7.3조2제5항`), `부속서`, 상자 표(`│호별│`·`┃N.`), `가목2)` 세목 괄호, `제N호의 1세대` 공백 오인, `준용한다. 이 경우 ... 중` 치환 절 처리.
  - 인라인/미닫힘 HTML `<img alt=...` 앞의 법령 본문 보존 및 `</img>` 유무 확인(`관세법 시행령 제95조① 법 제74조` 등 `<img` 앞 본문·후속 항 누락 제거, `AD-06` 해소).
  - 과거 법령 인용(`종전의`/`개정되기 전의`/괄호 법률번호 `(법률 제N호로 개정...)`) 및 후속 `같은 법`/`같은 조` 전파, 외부 법령 병렬 인용(`…에 따라/따른 <구> 및 제B조에 따라/따른`), 보충 제외 위임 절(`…으로 정하는 것을 제외하고는 … 고시한다`) 제외.
  - 과거 기간 범위(`…부터 …까지`), 대괄호·괄호 한시 세율, 과거 완료형 자격 한정(`취득한`/`공급받은`/`공급한`/`체결된` 등) 제외.
  - 순수 Rust FIPS 180-4 SHA-256 내장으로 모든 후보(`results/taxcus/t2/candidates.jsonl`, `candidates.csv`)와 `evidence`에 원문 HTML **64자리 `source_sha256` 100% 기재**(`969/969` 디스크 바이트 일치 확인, `node id` 13,022건 어긋남 0건).
- **최종 분포 (`results/taxcus/t2/summary.json`, `as_of=2026-12-13`, 631건)**:
  - `danglingRef: 33`, `refToInactive: 105`, `wrongLevel: 3`, `delegationGap: 197`, `duplicateDesignation: 0`, `designationGap: 4`, `figureSlip: 0`, `missingList: 2`, `expired: 287`, `staleName: 0` (옛 정부조직법 14판 기준 옛 기관명 24개 대조).
- **Rust 도구 검증 (`tools/taxcus/scan`)**:
  - `cargo fmt --check` 종료 0, `cargo clippy --release --all-targets -- -D warnings` 종료 0, `cargo test --release` **39/39 통과(실패 0, 무시 0)** — 고정 회귀 시험 외 5개 시드 속성 시험(`prop_circled_numerals_1_to_80` 60건, `prop_treaty_decimals_and_annex` 60건, `prop_expired_ranges_past_participles_and_active_sunsets` 60건, `prop_historical_parallel_and_exclusion_delegation` 50건, `ad06_prose_before_unclosed_img_and_formula_block_property` 50건; 각 양성 대조군 포함).
- **이종 모델 설계·코드·30표본 교차 검수**:
  - **설계 검토**: AIS-Web `gemini-4-neon` Extra High 적대적 엣지케이스 검토 반영.
  - **독립 코드 검수**: COS `gpt-6-2-thinking` xhigh — UTF-8 슬라이싱 패닉 0건 확인, P0/P1/P2 지적 사항 전수 반영 및 회귀 시험화.
  - **Pass 1 (`seed=20261213`, 693건)**: AIS-Web `gemini-4-neon` Extra High(웹 검색 교차 대조) `30/30 TP (0.0% FP)`; COS `gpt-6-2-thinking` xhigh `27/30 TP (비-expired 24/24 100% TP, expired 과거분사 3건 FP)` → v3.3 근본 수정.
  - **Pass 2 (`seed=20261214`, 648건)**: COS `gpt-6-2-thinking` xhigh `27/30 TP (expired 6/6 100% TP, 외부 병렬 1·제외 위임 1·종전 괄호 1 FP)` → v3.4 근본 수정.
  - **Pass 3 최종 (`seed=20261215`, `results/taxcus/t2/sample30.jsonl`; v3.5 `AD-06` 1건 제거 후 631건에도 표본 30/30 전건 유지)**:
    - COS `gpt-6-2-thinking` xhigh(121s): **`29/30 TP, 1/30 FP = 3.33%`**(비-expired 24/24 전원 100% TP; `expired` idx 17 `입주한 기업` 1건 FP).
    - Vertex AI `gemini-3.1-pro-preview`(78.5s): **`29/30 TP, 1/30 FP = 3.33%`**(`idx 9`만 하위법 제56조 언급 1건으로 FP 표기, 나머지 29건 TP).
    - 원문 직접 대조 확정: `idx 9`의 `부가가치세법 시행령` 83줄 언급은 「빈집 및 소규모주택 정비에 관한 특례법」 제56조 인용으로 확인(TP), `idx 17`은 COS 엄격 기준을 보수적으로 채택(FP) → 최종 확정 **`29/30 TP, 1/30 FP = 3.33% <= 5.0% PASS`**.

## 4. T3 역사적 개정 3-Arm 회귀 시험 (`results/taxcus/t3/`)

- `lauren-review` 3-arm 검증을 동일 바이너리(`taxcus-scan scan`)로 수행했다.
  - **Arm (a) 구버전 실제 결함 탐지**: A 갈래(T≠F, T 커밋이 F 개정일보다 이전 — 같은 날 동시 개정 제외) 8개 법령 20건 중 **20/20 탐지**(`danglingRef` 13, `refToInactive` 6, `wrongLevel` 1).
  - **Arm (b) 개정판 대조군 해소**: 동일 20건의 개정 후 판본에서 **20/20 해소**.
  - **Arm (c) 근접 음성 대조군(Near-Miss Controls)**: 과거 법령 괄호 인용(`nm-01`), 협정 소수·과거 기간·㉑~㉔ 원문자(`nm-02`), 외부 법령 병렬 인용 및 보충 제외 위임(`nm-03`) **3/3 전건 `rc=0`, 오탐 0건**.

## 5. T4 국가자격 학습 지도 자료 (`domains/{tax,customs}/study.json`)

- 한국산업인력공단 2026년 공식 시험 시행계획 공고(세무사 공고 제2026–007호, 관세사 공고 제2025–215호) 및 시행령 시험과목 별표 원문 대조 완료(별표 법령 누락 0건).
- `domains/tax/study.json`(19,612줄, 14법률 2,427조, 9개념 사슬 72마디 53선, 노드 대조 2,502/2,502 어긋남 0), `domains/customs/study.json`(5,425줄, 6법률 652조, 1개념 사슬 8마디 2선, 노드 대조 662/662 어긋남 0).

## 6. 한계

- Lean 정리는 「읽은 표·구조에 대한 성질」을 증명하며 원문 OCR/추출 자체의 무오류를 증명하지 않으므로, 줄별 원문 인용·두 길 읽기·생성기 결정론 검증을 병행한다.
- 금액 구간이 아닌 조건 표(관세법 시행령 제90조 특별긴급관세 하락률 표, 종합부동산세법 제9조 나이·보유기간 공제율표)와 민법 기간 해석이 개입하는 기한 계산(`~부터 ~이내`)은 Lean 누진표 모델 대상에서 제외했다.
- 별표 50건·행정규칙 27건의 본문은 기초 수집기의 Wave 2 수집 대상이므로 T2 구조 검사는 현재 76개 법령(법률·시행령·시행규칙) 본문에 한정한다.
- `expired` 규칙의 과거 완료형 관형절 목록은 대표 동사 어간을 기준으로 하며, Pass 3에서 확인된 `입주한` 등 미등록 과거분사 1건(표본 오탐 3.33%)이 남을 수 있어 사람 확인 표시(`reviewed: false`)를 유지한다.
- 문맥 없이 항·조 생략 단독 `제N호`만 적힌 인용은 오탐 방지를 위해 T2에서 미해결(unresolved)로 남겨 둔다.
- 2027년도 세무사·관세사 시행계획 공고(과목 문장)는 시점상 미게시로 `study.json`에 `"y2027": "못 찾음"`으로 기록했다.
