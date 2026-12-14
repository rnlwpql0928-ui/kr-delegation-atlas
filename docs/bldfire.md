# 건축·소방 분야 — 방법과 한계

이 문서는 `kr-delegation-atlas`의 건축·소방 분야(`domains/building`, `domains/fire`, `lean/bldfire`, `tools/bldfire`, `results/bldfire`)가 무엇을 어떻게 검증했는지 적는다. 결과는 「불일치 후보 + 근거 조문(원문 SHA-256) + 아는 방법(증명/기계 검사/모델 읽기) + 사람 확인 여부」만 싣고, 법률 결론 문장은 넣지 않는다.

## 1. 묶음 지도 (F0)

- `domains/building/bundle.json`: 건축법 3단, 건축물의 피난·방화구조·설비기준·구조기준 규칙, 건축물관리법 3단, 주차장법 3단, 국토의 계획 및 이용에 관한 법률 3단(15개).
- `domains/fire/bundle.json`: 소방시설 설치 및 관리에 관한 법률 3단과 소방용품 품질관리 규칙, 화재의 예방 및 안전관리에 관한 법률 3단, 소방기본법 3단, 위험물안전관리법 3단, 다중이용업소 안전관리 특별법 3단, 소방시설공사업법 3단, 초고층 및 지하연계 복합건축물 재난관리 특별법 3단(22개).
- 법령마다 판 번호(mst)·시행일·상위 법령(`parent_mst`)으로 위임 사슬을 기록했고, 37개 법령의 법령ID·조문 수·별표 수를 채웠다(5년 개정 횟수는 6개 법령 집계).

## 2. 원문

- 출처는 법제처 공식 MCP와 기초 트랙이 수집한 law.go.kr 현행 본문 HTML(비공개 원문 수집본, 파일별 SHA-256 기록)이다.
- 긴 별표(건축법 시행령 별표 1, 소방시설법 시행령 별표 2·4·5·7)는 법제처 응답의 원문 PDF에서 `pdftotext -layout`으로 추출해 `tools/bldfire/testdata/`에 두고 SHA-256을 기록했다.
- Wave 1에서 기초 트랙을 통해 미확인 법령 2건의 공식 연혁·시행예정 여부(법제처 연혁 검색 결과: `빈 건축물 정비 및 지원에 관한 특별법` MST 289319 시행예정, `공유토지분할에 관한 특례법` MST 191630 한시법 실효)를 확인해 F3 판정에 반영했다.

## 3. Lean 규칙층 (F1·F2)

Lean 4(`v4.35.0`, Mathlib 없음). 공통 커널(`lean/common`, `LawKr/Kernel`)을 경로 의존성(`path = "../common"`)으로 빌드한다.

- 원격 빌드 검증(`LEAN_NUM_THREADS=2`): 11 `.lean` 전체 0경고·종료 0, 금지어(`sorry`·`admit`·`axiom`·`unsafe`·`native_decide`) 0건, 핵심 정리 32건(`orderDelivery_b_unreg` 포함) `#print axioms` 표준 공리만 사용(`propext`/`Classical.choice`/`Quot.sound` 또는 공리 없음), 2회 클린 빌드 `.olean` 11개 결정론적 SHA-256 일치(`5c0e66e23e5adac9f6cc1b3907475097ad510e4e1119fb5ff9534d31e398dbf1`, 1차 43.99s / 2차 48.76s).
- 비공허 전건 적중·반증 음극 대조(`results/bldfire/poteto_controls.json`): `covDecree` 21/21·`farDecree` 21/21, 증명된 `agree = true` 15개 정리 전체에서 대표 환경 229/229 양측 적중(공허 참 0), `agree = false` 12개 정리 210/210 적중(`orderDelivery` 10환경), `Fire.Install` 10개 묶음 96개 대표 환경(최소 5)을 확인했고, 5개 반증 변이(`NC1` 건폐율 71%, `NC2` 소매점 500㎡ 불일치, `NC3` 지하주차장 199㎡ 빈틈, `NC4` 과태료 상한 500만1원, `NC5` 물류창고업 등록 비대상 200㎡ `B_GEUN2` 가정 반증) 모두 Lean 4.35 커널 `decide` 거짓 판정(`exit 1`)을 확인했다.
- `BldFire/Core/{Cmp,Threshold,Cond}.lean`: `이상`/`초과`/`이하`/`미만` 구간 검증과 대표값 환원 정리 `checkAll_sound`로 전칭(∀) 명제를 커널 계산(`decide +kernel`)으로 증명한다.
- `BldFire/Use/{Classify,Tables,Checks}.lean`: 건축 별표 1과 소방 별표 2의 31개 용도 사례(2023-09-12판 공동주택 대조 포함)를 대조한다. Wave 1에서 건축 18. 창고시설(머리말 제외 단서 + 18.가/18.라)과 소방 16. 창고시설(근린생활시설 제외 단서 없음 + 16.가)을 대칭 반영해 기존 F1 오탐 2건(공유보관시설·주문배송시설 빈칸)을 원인 제거하고, 대신 1천㎡ 미만·500㎡ 미만 구간에서 건축(제2종 근생) 대 소방(창고시설) 분류 차이를 Lean으로 증명했다(`sharedStorage_agree = false`, `orderDelivery_agree = false`). 특히 `orderDelivery`는 건축 별표 1 4.머 괄호 요건(「물류시설의 개발 및 운영에 관한 법률」 제21조의2제1항 물류창고업 등록 의무)을 `Env.flags` 입력 칸 0으로 명시해 등록 비대상(`flag 0 = false`)은 양측 모두 창고시설로 일치함(`orderDelivery_b_unreg`)과 등록 대상(`flag 0 = true`) 500㎡ 미만에서만 분류가 갈림(`orderDelivery_w`)을 구분해 증명했다.
- `BldFire/Fire/Install.lean`: 소방 별표 4 설치 의무 짝 문턱·잣대 어긋남·범위 역전을 검증한다. Wave 1에서 연결살수설비 5.다.2)(지하층 150㎡ 이상)를 추가 모델링해 기존 F1 오탐 1건(차고·주차장 300㎡ 의무 빈칸)을 원인 제거했다(`parkingSuppress_covered_by_5da2`).
- 별표 읽기 2갈래 대조(`bfscan quotes`): `Tables.lean` 103/103 발췌 일치(숫자 found 63·missing 0), `Install.lean` 24/24 발췌 일치(숫자 found 20·부모 머리말 상속 `inherited` 4·missing 0), 오류 0건.

### 3.1 상위법 숫자 (`BldFire/Upper/Numbers.lean`, `results/bldfire/upper_numbers.jsonl`)

- 85줄(`국토계획법` 제77·78조 18, 같은 법 시행령 제84·85조 63, `위험물안전관리법` 제5조②1·제39조①⑥ 3, `주차장법` 제19조의13⑥ 1). 각 줄에 노드 id, 비교 말, 값, 단위, 원문 발췌, HTML 경로:줄, 원문 SHA-256을 담고 기초 트랙 L5 조례 대조에 인계했다.
- 중앙 법령 내 정합성(`cov_within`, `far_within`, `far_lo_le_hi`, `hazard_ordin_cap_le_law`, `parkingRelax_le_one`)을 Lean으로 증명했다(어긋남 후보 0).

## 4. 구조·참조 결함 정밀화 (F3) 및 30표본 교차 검수

- `bfscan cites` (`tools/bldfire/src/cites.rs`):
  - 묶음 37개 법령 현행 본문 HTML을 현행 법령 목록(`known_laws_20261211.txt`, 5,643개 — 시행예정 제정법 `빈 건축물 정비 및 지원에 관한 특별법` MST 289319 보강)과 대조한다.
  - 부칙·별표서식 제외, `종전의`·`법령번호` 표지 인식 + 연속 열거 목록(`종전의 「A」, 「B」 또는 「C」`) 전파 + 기존건축물 특례·경과조치 조항 표지(`old_marker="기존특례"`)로 의도적 과거법 인용을 원인 제거한다.
  - 최종 본문 미표지 불일치 후보: **6건** (`초고층법 시행령 제13조의3`, `다중이용업소법 시행규칙 제11조의3`, `화재예방법 시행규칙 제17조`, `건축법 제73조`, `국토계획법 시행규칙 제10조`, `국토계획법 시행령 제41조`).
- `bfscan refs` (`tools/bldfire/src/scan.rs`):
  - 법령입안심사기준에 맞춰 범위 내부 가지번호(`27의2 ∈ [1, 30]`)는 범위에 포함하고 끝점 뒤 가지번호만 표시하며, `비고` 내 정의어 문맥(`"..."이란`) 및 역방향 예외(`제2호에도 불구하고`)를 결정적으로 해소해 기존 F3 오탐 4건을 원인 제거했다.
- **표본 30건 검증 두 축의 구분 (`results/bldfire/sample30.jsonl` vs 전 단계 이종 모델 30표본 교차 검수)**:
  - **`results/bldfire/sample30.jsonl` (F3 전용 30표본)**: F3 구조·참조 결함(`bfscan cites`·`refs`)의 활성 후보 6건 전수(`맞음` 6) + 제외·해소 대조 24건(`old_marker` 10, 시행예정 MST 289319 1, `refs` 해소 4, 부칙 제외 9 — `제외맞음` 24)을 원문 대조한 파일이다(`results/bldfire/summary.json` `sample30`).
  - **전 단계(F1+F2+F3) 이종 모델 30표본 교차 검수** (COS `gpt-6-2-thinking` xhigh + AIS-Web `gemini-4-neon` Extra High): 1차 활성 후보 전수 28건(F1 6 + F2 15 + F3 7) + 제외 대조 2건 = 30표본을 교차 검증했다. 1차 결과는 COS `27/28 TP, 1 FP (1차 BF-F3-01=공유토지분할법, 3.57%)`, AIS-Web `25/28 TP, 3 FP (1차 BF-F3-01=공유토지분할법, BF-F2-13, BF-F2-14, 10.71%)`, 제외 대조 양측 `2/2 EXCL_OK`였다.
  - 양측이 지적한 3건(1차 `BF-F3-01` 제외 후 잔여 F3 6건을 최종 `BF-F3-01~06`으로 재번호 부여; `BF-F2-13·14`는 소방 16.가 대칭 모델링 및 `orderDelivery` 물류창고업 등록 요건 `flag 0` 반영)을 코드·Lean에서 모두 원인 수정해 최종 활성 후보 **27건(F1 6, F2 15, F3 6; 모든 `evidence` 항목에 원문 64자리 SHA-256 포함, 전 행 `"human_checked": false`, `"model_reviewed": true`)** 기준 미해소 오탐 **0/27 (0.0%, 목표 <= 5% 통과)**.

## 5. 회귀 시험 (F4) — 13/13 탐지

- `tools/bldfire`에 `bfscan organs`(기관 열거 누락, `testdata/organ_rules.tsv`)와 `bfscan dates`(기한 만료·재검토 기한 경과, 과거 수식어·개정 표지 제외)를 추가해 기존 미탐지 2건(R12 `통합특별시장` 누락, R13 `2022년 12월 1일` 경과 기한)을 닫았다.
- 13개 실제 개정 사례 전부(13/13)에서 옛 판본 결함 탐지 + 개정 판본 0건 해소 + 근접 오탐 대조 4건 0오탐(3-arm 재현 시험)을 확인했다(`names` 11, `cites` 11, `organs` 1, `dates` 1, `missed: []`).
- Rust 도구 검증(`tools/bldfire`): `cargo fmt --check` 종료 0, `cargo clippy --all-targets -- -D warnings` 종료 0, `cargo test` **43/43 통과**(실패 0, 무시 0; `tests/property_tests.rs` 시드 속성 600케이스 + 축소 양극 대조 2건 + 3-arm F4 재현 시험 + `names.rs`/`dates.rs` 윤년·월말 달력 진입 경계 검증 포함) 및 `bfscan quotes` Tables 103/103·Install 24/24(누락 숫자 0).

## 6. 학습 지도 (F5) 및 결과물 (F6)

- `domains/{building,fire}/study.json`: 소방시설관리사 1차·소방설비기사(기계) 11항목, 건축기사 「건축관계법규」 71항목(건축사 필기 법규 과목 없음 확인) 및 개념 의존 그래프.
- `results/bldfire/`: `candidates.jsonl`(27줄), `candidates.csv`(28줄), `regression.jsonl`(13줄, 13/13 잡음), `sample30.jsonl`(30줄), `poteto_controls.json`(비공허·음극 5/5·속성 43시험 영수증), `summary.json`(`node_id_out_of_spec: []`, `active_fp_rate_pct: 0.0`), `upper_numbers.jsonl`(85줄), `use_class_map.csv`(17쌍), `use_cases.csv`(31용도: 다름 12·같음 15·미대응 4), `scan/`(22파일), `cites/`(37페이지 + 목록), `f4/`(130출력 + cases/asof).

## 7. 한계

- PDF 줄바꿈 특성상 원문 발췌 대조는 공백을 제거해 비교한다.
- 용도 표에서 「그 밖에 이와 비슷한 것」 같은 포괄 칸 적용 여부는 사람 확인 대상으로 남겨 둔다.
- 소방시설법 시행령 별표 5(2단 표)는 줄 단위 항목 파싱 대상에서 제외한다.
- 조례 수치와 상위법 숫자 범위의 대조는 기초 트랙(L5)이 `results/bldfire/upper_numbers.jsonl`을 받아 수행한다.
