# 기초 갈래 — 방법·측정·한계

작성 범위: 기초·자치법규 갈래(단일 직렬 수집·자치법규 파싱·수치 범위 증명·HWP 별표). 노드 id는 `spec/ids.md`, 원문 보관 꼴은 `spec/record.md`를 따른다. 이 글에는 조문·경로·근거만 적는다.

## 1. 수집 길 재기 (L1, 2026-12-11 00:30~00:41)

### 1.1 받는 길 — 모두 인증 없음

| 받을 것 | 길 | 한 번에 받는 양 | 잰 시간 | 확인한 원문 |
|---|---|---|---|---|
| 자치법규 검색·건수 | `lawmcp` `search_ordinances` | 목록 최대 100건, `전체건수` | 0.59~0.69초 | `query=조례, kind=조례` 전체건수 146,867 / `query=규칙, kind=규칙` 34,072 |
| 자치법규 본문(JSON) | `lawmcp` `get_ordinance(mst=ordinSeq)` | 조문 전부(조마다 한 덩어리 글), 별표·서식 **제목만**, 최근 부칙 | 평균 0.99초, 최대 2.22초(20건) | 시범 20건 모두 `생략` 칸 없음, `isError` 0 |
| 자치법규 화면(자치법규ID) | `lsw` `GET /LSW/ordinInfoP.do?ordinSeq=` | `ordinId`·`ordinKndCd` 숨은 칸 | 평균 0.74초, 최대 1.38초(20건) | 20건 모두 `ordinId` 있음 |
| **자치법규 본문(HTML, 한 번에 다)** | `lsw` `POST /LSW/ordinInfoR.do` 몸 `ordinSeq=` | 조문 전부 + `ordinId` + 「[시행 …]」 + 별표·서식 `bylSeq`·`flSeq`(파일 번호) + 담당부서 | 0.35초, 163,646바이트(광명시 주차장 조례) | `body_only_seq_2187433.html`: `ordinId" value="2158445`, `제1조(목적)`, `bylInfoDiv(` 11개 |
| 자치법규 별표 본문 | `lsw` `GET /LSW/ordinBylContentsInfoR.do?bylSeq=` | 글이 없음 | 0.15초 | 응답 글 「미리보기가 지원되지 않습니다.」 |
| 자치법규 별표 파일 | `lsw` `GET /LSW/flDownload.do?flSeq=` | 한글(HWP 5.0) 파일 | 0.28초, 65,536바이트 | `Content-Type: application/hwp`, 파일명 「[별표 1] 공영주차장 주차요금표(…).hwp」 |
| 자치법규 연혁(모든 판) | `lsw` `POST /LSW/ordinHstListR.do` 몸 `ordinSeq=&ordinId=` | 판마다 `ordinSeq`·시행일·공포번호 | — | 광진구 주차장 조례 28판(2005-07-15~2026-02-27) |
| 자치법규 제·개정이유 | `lsw` `POST /LSW/ordinRvsDocInfoR.do` 몸 `ordinSeq=&ordinId=` | 그 판의 「【제정·개정이유】」 | 0.20초 | `ordinRvs_2112919.html` |
| 위임 조문·연결 조례 | `lawmcp` `get_delegated_ordinances(law_id|law_name[, no][, region])` | no 없이: 위임 조 목록·조마다 연결 조례 수 / no: 위임 문구 전문 + 연결 조례(이름·`ordinSeq`) 전부 | no 없이 약 4초(목록), no=9 4.32초 | 주차장법 제9조 연결 238건, 문구 ③ 「그 주차요금의 4배 이내의 금액에 해당하는 가산금」 |
| 중앙 법령 연혁 | `lawmcp` `compare_law_versions(law_id, from_date, to_date)` | 두 날짜 사이 시행본마다 시행일·공포번호·`mst` | 1.02초 | 주차장법 2021-12-11~2026-12-11 |
| 중앙 법령 옛 판 조문 | `lawmcp` `get_law_as_of_date(law_id, date, no)` | 조 하나 + 적용버전 `mst`·`ef_yd` | — | 주차장법 2020-01-01 → 적용버전 20190119·`mst` 205850 |
| 중앙 법령 전문(HTML) | `lsw` `GET /LSW/lsInfoR.do?lsiSeq=<mst>&efYd=<ef_yd>` | 법령 한 판 전부 | (형제 저장소 장부 0.11~0.15초) | 형제 `kr-law-atlas` 저장소의 현행 5,254건 사본을 읽기 전용으로 재활용(호출 0) |
| 중앙 법령 제·개정이유 | `lawmcp` `get_law_info(mst)` | 그 공포본의 제개정이유 | — | 도구 설명 |
| 행정규칙 화면·본문 | `lsw` `admRulInfoP.do?admRulSeq=`, `POST admRulLsInfoR.do` 몸 `admRulSeq=` | 화면: `admRulId`·`efYd`·`prmlYd`·`prmlNo` / 본문: 조문·별표 제목 | — | 기계식주차장치 고시 본문 「제1조(목적)」 「[별표 1] 사용검사 기준」 |
| 행정규칙 연혁 | `lsw` `POST admRulHstListR.do` 몸 `admRulSeq=&admRulId=` | 판마다 `admRulSeq`·시행일 | — | 같은 고시 10판 |
| 지자체 기관코드 | `lsw` `ordinSc.do`(광역 19) + `POST AreaListR.do?keyCd=` | 248곳 | 19번 | `spec/lg_codes.csv` |

### 1.2 시범 수집 20건 (주차장법 제9조에 연결된 조례 앞 20건, `get_ordinance` + `ordinInfoP.do`)

- 40번 불러 40번 HTTP 200, `isError` 0, `생략` 0. 시각은 KST, 시간은 `get_ordinance` / 화면(ms), SHA-256은 `get_ordinance` 응답 바이트.
- 지자체 이름 20개가 모두 `spec/lg_codes.csv`의 `full_name` 하나에 맞았다(강원특별자치도 고성군 4341000 / 경상남도 고성군 5420000 갈림 포함).

| 시각 | ordinSeq | ordinId | 지자체 | 시행일 | ms | SHA-256 |
|---|---|---|---|---|---|---|
| 00:35:46 | 2039645 | 2019996 | 경기도 가평군 | 20250519 | 922 / 547 | 5a745371becd97455d0843b7ff349104b1586038ce61b6b42df8d5649d3434f5 |
| 00:35:54 | 1969911 | 2020565 | 강원특별자치도 강릉시 | 20240925 | 760 / 739 | 72deb8c0d7d379e2e6dd24fbb92c70e79d2e958cf59f494bd3405eb0560e4ce3 |
| 00:36:02 | 2169057 | 2021769 | 전남광주통합특별시 강진군 | 20260810 | 856 / 1233 | 687bf0425a17c7deb7ac1989b479d67b3ccc6a42faa3f0218dd2d6ecdf656698 |
| 00:36:11 | 2071593 | 2022208 | 인천광역시 강화군 | 20250926 | 877 / 561 | 5974f114913444602cc504f9e36c05dd6ff2cef1d6d178c5e99f09519dfc1ef5 |
| 00:36:19 | 2184983 | 2022832 | 경상남도 거제시 | 20261112 | 872 / 778 | d2673008b24c3dbe5646a3197db8e4d2988f91cf1da507dabafef4898cafe397 |
| 00:36:27 | 2103757 | 2023361 | 경상남도 거창군 | 20251231 | 846 / 545 | 6d9657c592cffe005339ebfaa1e325c89dfb38c56be412cd076b302549649a3f |
| 00:36:35 | 2072899 | 2025591 | 경상북도 경산시 | 20250929 | 1046 / 1378 | 10b7eb1b58c21e02a80a4f8fbf5e9c89bede6ea944dbe7e996432119406c66c4 |
| 00:36:46 | 2112099 | 2147883 | 경상북도 경주시 | 20260225 | 2223 / 1021 | c38e0c66f9a52dd01d1d42621c379e0292bd0c26bab8ff1c84b98ae2ccbdd877 |
| 00:36:56 | 2091087 | 2028308 | 충청남도 계룡시 | 20251210 | 1276 / 657 | a64ab871b30301ecd3c28ce6b204351522e9bf0a54c151124a56ddfd7c8980ca |
| 00:37:04 | 1883057 | 2028704 | 경상북도 고령군 | 20231214 | 876 / 578 | 42d597489fef9a083a678d77c02efaf1d7e8ef4f487c7508a598767d49af2f24 |
| 00:37:12 | 2121231 | 2029442 | 강원특별자치도 고성군 | 20260410 | 898 / 617 | 50b51403498c2f85ceb93c884522fa9f2a4bb3c6ca8e3d809b966229f7de0cdf |
| 00:37:19 | 1940583 | 2029444 | 경상남도 고성군 | 20240625 | 833 / 530 | 7c2211cd930ac7ce13ed84f9aeee1d4de1501c7b13855db04edcbddda0c900e3 |
| 00:37:27 | 2148065 | 2150852 | 경기도 고양시 | 20260710 | 1036 / 525 | 4981dcf995c66076ccf2a4fd746d8ed7b9762fb4dc0099aed982ff5c99c3f327 |
| 00:37:34 | 1995295 | 2030283 | 전북특별자치도 고창군 | 20241216 | 840 / 485 | afd41afaf7389fa580cd6f07ccf6d9449b0c70933b97cef05018fb4fa0d82a4f |
| 00:37:41 | 2157703 | 2030779 | 전남광주통합특별시 고흥군 | 20260824 | 754 / 592 | e92e76e4a7474f51be1b964a4c5205055d133f39dbb6cf276d5953c23fe1bf85 |
| 00:37:48 | 2002903 | 2031177 | 전남광주통합특별시 곡성군 | 20241230 | 781 / 922 | 7468bf8699e68732a7138a37cf61df1e025e25cef46fd6aec743288e5e9c3c62 |
| 00:37:57 | 2122883 | 2031744 | 충청남도 공주시 | 20260415 | 1045 / 1098 | 3b0c351b2916d0229cfbdbe49d31297c23d9301fba3ba52b113aed01af58559f |
| 00:38:06 | 2160457 | 2007263 | 경기도 과천시 | 20260813 | 911 / 649 | aa98348c5aaf255ff336210190414817be4c9b36e5eee49cff1ab2076363ecf5 |
| 00:38:14 | 2187433 | 2158445 | 경기도 광명시 | 20261116 | 1198 / 716 | 609bab67443bb61f3e7fe9284a4bfa2f581fe7483a52ce7853bf76c97c5c0d88 |
| 00:38:23 | 1988175 | 2032610 | 전남광주통합특별시 광양시 | 20241101 | 974 / 570 | 203b405e369d9bfbadfc31875195a79038debd96c967facdfe9aaaf55387dc28 |

### 1.3 양과 시간 어림 (전체 2초당 1회 직렬 기준)

- 자치법규 전체: 이름에 「조례」가 든 것 146,867건 + 「규칙」이 든 것 34,072건(두 검색은 겹칠 수 있음: 「…조례 시행규칙」). 현행 판만 해도 15만~18만 건으로 본다.
  - 한 판에 `ordinInfoR.do` 한 번(본문·ID·별표 파일 번호 포함)이면 15만 건 × 2초 ≈ 83시간, 18만 건 ≈ 100시간. 판마다 JSON(`get_ordinance`)을 더 받으면 그 두 배.
  - 별표 숫자가 필요한 판은 별표 파일(HWP)을 한 번씩 더 받는다.
  - 옛 판·개정이유는 판마다 한 번씩 더 든다.
  - 우선순위 순서대로 숫자 범위 위임 사슬 → 사항 위임 사슬 → 나머지로 단계별 직렬 수집하고, 남은 양은 체크포인트 JSON에 기록한다.
- 도메인별 요청(초기 370줄 기준): 중앙 법령 113건 전문 + 별표 87 + 연혁 64 + 개정이유 64 + 행정규칙 37 + 옛 판 5. 중앙 법령 현행 전문은 형제 `kr-law-atlas` 저장소 사본(`lsInfoR.do` 원 응답과 장부 SHA-256)이 있으면 무호출 복사하고, 없으면 한 번씩 받는다.
- 위임 목록(L2): 113개 법령 × 목록 1번 + 위임 조마다 1번 ≈ 500~800번 ≈ 20~30분.
- 사슬에 걸린 자치법규: 주차장법만 고유 526건(`get_law_hierarchy` 「자치법규_고유_건수」).

### 1.4 한계

- 자치법규 별표는 글이 아니라 한글 파일이다. 별표에 든 숫자(요금표 등)는 HWP를 읽어야 하고, 읽기 전에는 「미확인」으로 둔다(「조항 없음」으로 세지 않는다).
- 위임 연결(`get_delegated_ordinances`)은 법제처가 관리하는 연결 자료다. 연결이 없다고 그 지자체에 조례가 없다는 뜻이 아니다. 「위임됐는데 조항 없음」 후보는 그 지자체 자치법규 본문 검색(`search_ordinances body_search=true`)까지 해 본 뒤에만 낸다.
- 하루·초당 호출 한도를 명시한 법제처 공지는 찾지 못했으나, `tools/fetch`에서 코드 강제 하한 `2,000ms`(2초)를 지키고 배치 운영 설정은 `2,250ms`로 보수 운영한다.

## 2. 단일 직렬 `law.go.kr` 수집 결과 (L2~L3, `<= 1 req/2s`)

- 기초 갈래가 대량 수집을 전담하며(로컬 비추적 원문 저장소 `fetch_ledger.jsonl`, HTTP 429/403 차단 0건), 12-11 초기 Rust 수집기 완성 전 임시 스크립트(`central_web.sh`·`mini_exec.py`)가 `2026-12-11T00:54:36+09:00`(장부 226~227줄)에 같은 초 겹침 1건이 있었다. 이후 Wave 1~3 수집은 단일 직렬 실행으로 통일했으며, `tools/fetch`는 **코드 강제 하한 2,000ms(2초), 배치 운영 설정 2,250ms(실측 평균 >= 2.33초)** 를 적용하고 `fetch_state.json`(`last_call_unix_ms` + `last_call_unix`)·장부 복원을 통해 프로세스 재시작 경계(`100.999s→101.000s`)에서도 간격을 보장한다.
- **교차 도메인 긴급 요청 처리 (`*.done.jsonl`)**:
  - 건축·소방 요청 L180~L183 완료: `빈 건축물 정비 및 지원에 관한 특별법` 시행예정(`20270909`, MST `289319`), `공유토지분할에 관한 특례법` 한시법 실효(현행 0건·연혁 32건, 최종 MST `191630`), `주차장법 시행령` 별표 1(`288729_20260828/1.json`), `위험물안전관리법 시행령` 별표 1(`287381_20260701/1.json`).
  - 주택·부동산 중앙 법령 22/22건 전량 수집 완료(Wave 1 누적 중앙 법령 HTML 135건 → Wave 3 누적 174건).
  - 형제 저장소 `kr-law-atlas` 요청(`law_atlas_breadth.jsonl`, 1,624줄): Wave 1 시범 자치단체 2곳(`lg:5690000` 세종특별자치시, `lg:3040000` 서울특별시 광진구) 시범 응답 기록 후 Wave 2(+50)·Wave 3(+100)에서 `hier` 누적 152/1,624건 완료.
- **우선 사슬 조례 본문 및 별표 수집**:
  - `spec/chains.csv`(514줄, 고유 조례 일감 3,499건) 가운데 Wave 1 **1,216건**, Wave 2 **1,266건**, Wave 3 **1,466건** 본문 수집 완료(잔여 2,033건 대기열).
  - 광역 16개 시·도 주택 중개보수 조례 별표 현황(`results/local/brokerage_16sido_summary.json`): **16개 시·도 중 13개 HWP 별표 직접 추출 · 3개 시행규칙 별표 1 준용**(HWP5/HWPX 14건 수집·파싱 완료; 세종 `1802169`·대전 `1931021`·인천 `1984359`는 자체 HWP 별표 표 없이 상위 시행규칙 별표 1 준용 조문만 존재).

## 3. L4~L5 전국 조례 파싱·수치 추출 및 Lean 4 증명

### 3.1 `tools/local/values` v3 수치 추출
- 1차 오독 26건(용도지구 특례·예외항, `경감한다`, `중과기준세율의`, 호번호 붙임)과 교차 감사(`AD-01`)에서 적발된 주차장 `과징금`/`체납액` 32건 및 `부설주차장 개방`(`S22` 수원시 제19조의3제3항 등) 5건 총 37건을 `tools/local/values/src/{text.rs,pipeline.rs}`에서 근본 차단했다.
- Wave 1 1,216건 이중 실행 바이트 일치(`values_v3_1216`: `5,800`값, 미매핑 지방세 직접세율 28건 검토 제외 → L5 반영 `5,772`값): `001814_9_2`(노상주차장 가산금) **206값**(과징금·체납·부설주차장 개방 0건), `009419_84_1`(건폐율) **2,937값**, `009419_85_1`(용적률) **2,595값**, `001649_*`(지방세 ±50% 가감) **62값**.

### 3.2 통합 L5 상위법 테두리(84건) ↔ 조례 수치(6,006 → 6,009건) 연결
- `results/bldfire/upper_numbers.jsonl`(85줄), `results/taxcus/upper_numbers.jsonl`(202줄), `results/housing/upper_numbers.jsonl`(42줄), `spec/chains.csv`를 통합해 `results/local/l5_bounds.jsonl`(**84건**, 84/84 `spec/ids.md:41` 깊이 정규식 검증·`quote_sha256` 인용문 해시 통일·`source_sha256` 원문 파일 해시 분리, SHA-256 `9cc7c7f0c0ec70f5...`)과 `results/local/l5_values.jsonl`(Wave 1 `6,006`값 → Wave 3 `6,009`값, 전량 `spec/lg_codes.csv` 실기관코드 7자리 매핑·`0000000` 0건)을 구성했다.
- `tools/local/ordin`에 `Bound::Pm(base, rate)`, `--bounds`, `valid_ordin_site`(7자리 비영 기관코드+`ordin_id`+8자리 시행일 진입 경계 차단), 20건 단위 분할 증명(`Support.all_append_true`)을 추가하고 이중 생성(`lean-gen` run1 == run2) 바이트 100% 일치를 검증했다.

### 3.3 전국 상위법 인용 구조 검사 (`lawpro-ordin`)
- 중앙 법령 법령구분(`act`/`decree`/`rule`)을 교정한 뒤 Wave 1 1,216건(`parsed=1,209`, 인용 선 `127,967`건 → 고유 후보 612건/361조례)에서 Wave 3 1,466건(`parsed=1,457`, 인용 선 `132,762`건 → 고유 후보 **642건/385조례**)으로 확장했다. 주요 빈발 패턴:
  - 삭제된 `건축법 시행령 제86조제1항` 인용 131건
  - 삭제된 `국토계획법 시행령 제48조제10호` 인용 34건 / `제84조의2제3항` 인용 10건 / `국토계획법 제120조` 인용 15건
  - 미존재 `주차장법 시행령 제17조제2항` 인용 24건 / 삭제된 `주차장법 제12조제6항` 인용 17건

### 3.4 `lean/local` (`../common` 이관) 이중 빌드 및 공리 검증
- 구 벤더 사본을 제거하고 `lean/local/lakefile.toml`을 공유 커널 `path = "../common"` 의존으로 이관했다(`lean/lean-toolchain` = `leanprover/lean4:v4.35.0`, 코어 전용·Mathlib 없음, `lean/local/VENDORED.md` 갱신).
- Wave 1 생성 모듈: 중앙 법령 15 + 대표 조례 9(불일치 후보 22건 커널 증명 + L6 개정 완료 4건·광명시 0건 증명) + 활성 범위 모듈 68(6,006값 전수 `inside=6,006`/`outside=0` 커널 증명) = 총 93개 생성 파일, 이중 빌드 `.olean` SHA-256 일치(`d090a1d5...`), 38개 정리 표준 공리만 사용, 공허참 방지 음수 대조군 4/4 반박(`results/local/poteto_controls.json`).

## 4. 30건 층화 표본 이종 모델 교차 검증 (`FP <= 5%` 통과)

- 6개 층(건폐율 8, 용적률 8, 주차장 가산금 6, 지방세 가감 4, 위험물 과태료 2, 중개보수 별표 HWP 2)에서 무작위 층화 추출한 30개 고유 조례 표본을 유료 API 없이 2개 이종 모델 계열로 독립 교차 검증했다(`results/local/sample30_verification.json`).
  - **OpenAI `gpt-6-2-thinking` (`xhigh`, 85초)**: 패킷 내 비절단 항목 26/26 일치 + 절단 발췌 2건(`S20`·`S29`)·범위 확인 1건(`S19`) 표시 + 실제 범위 오분류 1건(`S22`) 적발.
  - **Google `gemini-4-neon` (`Extra High`, `truncated=false`, `apiKey=none`)**: **29/30 TP, 1/30 FP (3.33%)**, `S19`·`S20`·`S29` 원문 대조 TP 확인 및 동일한 **1건(`S22`)** FP 수렴.
- **최종 대조 판정**: **29/30 TP, 1/30 FP = `3.33% <= 5.0%` (PASS)**.
  - 확인된 1건 FP(`S22`): `수원시 주차장 조례` 제19조의3제3항(노상주차장이 아닌 `부설주차장 개방` 조항으로 사슬 `001814_9_2` 범위 오분류 → `values` v3에서 근본 제거).

## 5. L6 실제 개정 이력 회귀 검증 (7/7건 통과, 목표 `>= 5`; 약칭 탈락 1건 별도 제외)

- `ordinRvsDocInfoR.do` + `ordinHstListR.do` + 구판 `ordinInfoR.do`로 총 46쌍을 수집·재파싱하고 원문 변경 가드(`text_change_guard`)를 적용해, **구판에서 `lawpro-ordin`이 상위법 인용 불일치 후보를 검출하고 실제 개정판에서 해당 인용 문구가 수정·삭제되어 0건으로 해소된 7쌍**을 원문 SHA-256과 함께 확정했다(`results/local/l6_regression_verified.json`).
- 교차 감사(`AD-02`)에서 확인된 `봉화군 주차장 조례`(`2113331 → 2188585`)는 원문 `영 제17조제1항`이 동일하게 남고 약칭 정의(`"영"`)만 빠진 사례이므로 통과 목록에서 제외하고 `excluded_alias_drop_pairs`에 별도 기록했다.

| 번호 | 자치법규 | 구판 → 신판 (`ordinSeq`, 시행일) | 결함 수 | 구판 검출 → 신판 해소 대상 |
|---|---|---|---|---|
| L6-01 | 예산군 주차장 설치 조례 | `1663233`(2021-12-24) → `2032883`(2025-04-30) | `1 → 0` | `no_subpath` 주차장법 제12조의2제2항 |
| L6-02 | 고성군 주차장 설치 및 관리 조례 | `1754465`(2022-12-09) → `2121231`(2026-04-10) | `1 → 0` | `deleted` 주차장법 제12조제6항 |
| L6-03 | 성남시 주차장 설치 및 관리 운영에 관한 조례 | `2122295`(2026-04-13) → `2170951`(2026-09-28) | `1 → 0` | `no_subpath` 주차장법 시행령 제17조제2항 |
| L6-04 | 서울특별시 건축 조례 | `2116749`(2026-03-30) → `2171799`(2026-11-12) | `1 → 0` | `deleted` 건축법 시행령 제86조제1항 (→ 법 제61조제1항) |
| L6-05 | 평택시 건축 조례 | `2161129`(2026-08-14) → `2186997`(2026-11-16) | `1 → 0` | `deleted` 건축법 시행령 제86조제1항 |
| L6-06 | 과천시 건축 조례 | `1927741`(2024-05-03) → `2188371`(2026-11-19) | `1 → 0` | `deleted` 건축법 시행령 제86조제1항 |
| L6-07 | 부산광역시 동구 주차장 설치 및 관리 조례 | `1914637`(2024-03-20) → `2192611`(2026-12-07) | `1 → 0` | `no_subpath` 주차장법 시행령 제17조제2항 |

## 6. Rust 도구 품질 검증 및 통제 (5개 기초 크레이트 172/172 통과, `#![forbid(unsafe_code)]`)

| 크레이트 | `#![forbid(unsafe_code)]` | `cargo fmt --check` | `clippy -D warnings` | `cargo test` (Wave 4 클린 클론) |
|---|---|---|---|---|
| `tools/fetch` | 적용 (`lib.rs`, `main.rs`) | PASS | PASS | **45/45 PASS** (밀리초 재시작 페이싱 + 정수 초 보수 폴백 시험 포함) |
| `tools/local/chains` | 적용 (`lib.rs`, `main.rs`) | PASS | PASS | **30/30 PASS** |
| `tools/local/ordin` | 적용 (`lib.rs`, `main.rs`) | PASS | PASS | **46/46 PASS** (`NodeState::Moved` + `N5` 문맥 복원·500건 시드 속성 시험 포함) |
| `tools/local/values` | 적용 (`lib.rs`, `main.rs` + 벤더 `ordin`) | PASS | PASS | **38/38 PASS** (`합한` `op=add` + `is_heavy_base` 가드 + 시드 속성 시험 3종) |
| `tools/hwp` | 적용 (`lib.rs`, `main.rs`) | PASS | PASS | **13/13 PASS** (120건 시드 HWP5/HWPX 왕복 오라클 + 감사 회귀 4종) |

- **전건 히트 및 3-Arm 회귀 재현 (`results/local/poteto_controls.json`)**:
  - 전건 히트: 활성 68개 `Range` 모듈 0건 공집합(총 6,009값, 모듈당 1~206건), 9개 `Ordin` 모듈 747건 유효 인용 + 22건 결함 증명.
  - 동일 명령(`lawpro-ordin`) 3-Arm 재현: (a) 개정 전 7/7건 검출(원문 변경 가드 통과, 봉화군 약칭 탈락 1건 제외), (b) 개정 후 7/7건 0건 해소, (c) 인접 현행 조항 근접 대조군 6종 = **540건 `ok`, 오탐 0건**.
  - `no-comments` 검사: `.rs`/`.lean` 파일에서 `TODO`/`FIXME`/`HACK`/`workaround` 0건.

## 7. 중립성·한계 및 후속 수집 대기열

- 모든 산출물은 「불일치 후보 + 근거 조문(원문 SHA-256) + 아는 방법(증명/기계검사/모델읽기) + 사람 확인 여부(`human_verified=false`)」만 적으며 법적 효력 판단이나 법률 자문을 내리지 않는다.
- Wave 3까지 누적 처리 후 남은 직렬 수집 대기열: ① 우선 사슬 조례 잔여 2,033건(1,466/3,499 완료), ② 형제 저장소 `law_atlas_breadth` 잔여 1,472건(152/1,624 완료).

## 8. Wave 2 — 순수 Rust HWP5/HWPX 별표 결정표 파이프라인 및 직렬 수집 속개

### 8.1 순수 Rust HWP5/HWPX 파서 (`tools/hwp`, `lawpro-hwp`)
- 상태 기계: **상태 기계 없음** (단일 통과 결정론적 MS-CFB/OLE2·HWP 5.0 `BodyText` 레코드 파서 + ZIP/XML HWPX 파서 + `spec/ids.md` 검증기 + Lean 4 생성기, `#![forbid(unsafe_code)]`, `src/` `TODO`/`unwrap`/`expect`/`unsafe` 0건).
- 단위·속성 시험 **13/13 PASS**(120건 시드 HWP5/HWPX 왕복 오라클 + 서울 `임대차 등 (매매ㆍ교환 이외의 거래)` 및 동일 `doc_id` 복수 별표 회귀 + `(단위 : 원/천원/만원/백만원)` 배율 + `1만5천원`·`1천500만원` 복합 한국어 통화 파싱 + HWPX `cellAddr` 누락 fail-closed `Err`). 재실행 결과 21개 실제 HWP 산출물 및 Lean 생성물 전원 바이트 일치.
- HWP5 `HWPTAG_LIST_HEADER`(`tag=72`) 셀 좌표로 서울특별시(`1773273`) 중개보수 한도액 4건을 완전 복원해 **13개 활성 시·도 × 16 = 208셀**을 추출했다.

### 8.2 실제 21개 HWP5/HWPX 코퍼스 이중 파싱 및 30셀 이종 모델 교차 검증 (`FP = 0.0%`)
- 대상: 중앙 부령·대통령령 숫자 별표 5건 + 광역 시·도 주택 중개보수 별표 14건(HWP5 12·HWPX 2) + 지자체 주차요금 별표 2건(서울·광진구) = **총 21건**(HWP5 19 · HWPX 2).
- 산출물(`results/hwp/`): `manifest.json` (`4e366816...`), `tables.jsonl` (`846d0217...`, `720,811 B`, 이중 파싱 일치), `tables.csv` (`fa849a10...`, `371,208 B`, 이중 파싱 일치), `summary.json` (`ee7eb2a7...`): **888셀**(`parsed=696`, `merged_header=80`, `review=112`, **`unparsed=0`**, 수치 `313`, `human_checked=false`).
- **층화 30셀 이종 모델 검증(`results/hwp/sample30_verification.json`, `a851a90a...`, 유료 API 0건)**: Google `gemini-4-neon`(`xhigh`) **30/30 TP** & OpenAI `gpt-6-2-thinking`(`xhigh`) **30/30 TP**, **0.0% FP (`<= 5.0%` PASS)**, `model_reviewed=true`, `human_checked=false`.

### 8.3 `lean/local` Wave 2 HWP 커널 정리 및 이중 빌드·공리·음수 대조군
- 생성 파일(이중 생성 바이트 일치): `lean/local/LawProLocal/Hwp.lean` (`90892754...`, 정리 2건), `lean/local/LawProLocal/Gen/HwpTables.lean` (`d4206cc3...`, 정리 20건: 부령 중개보수 상한 16 ↔ 지자체 HWP5/HWPX 208셀 전원 범위 내 증명, 오피스텔 상한 2건, 위험물 지정수량 41건, 산안법 상시근로자 기준 2건, 주차요금표 24건).
- Lean 4.35(코어 전용·Mathlib 없음) 이중 클린 빌드 일치(`97/97` `.olean` SHA-256 `c1913624...`, 경고 0·금지 토큰 0), 31/31 정리 표준 공리만 사용, 6/6 `#eval` 비공집합 증인(`16`/`208`/`2`/`41`/`2`/`24`), 6/6 공허참 방지 음수 대조군 반박(`results/hwp/poteto_controls.json`).

### 8.4 단일 직렬 `law.go.kr` 수집기 Wave 2 속개 (`results/local/collector_wave2_checkpoint.json`)
- `tools/fetch` release 바이너리(`--delay-ms 2250`, HTTP 429/403 차단 0건)로 3개 배치 총 **153/153 HTTP OK(실패 0)** 처리(`collector_wave2_checkpoint.json` `9eca2706...`): 산업안전보건 분야 34/34 완료(+ 형제 저장소 SHA-256 무호출 복사 5건), 형제 저장소 `hier` +50건(`52/1,624`), 우선 사슬 조례 +50건(`1,266/3,499`), 2차 재실행 멱등 중복차단(`calls=0, skip_have=100`) 실증.

---

## 9. Wave 3 — 환경·식품·중대재해 우선 수집·직렬 확장·1,466조례 증분 추출·델타 30건 교차검수·`lean/local` 재검증

### 9.1 단일 직렬 `law.go.kr` 수집기 Wave 3 운영 (`<= 1 req/2s`, 429/403 0건)
- **우선 순위 1 (환경·식품·중대재해 도메인 44/44 100% 완료)**: 1단계(`ok=25, retry=1, fail=0`) + 읽기 전용 형제 저장소 SHA-256 무호출 복사 11건 + 2단계(`ok=23, fail=0`: 연혁 HTML 11·`get_law_info` 6·`lsRvsDocInfoR.do` 6) 완료(영수증 SHA-256 `dc5224b4...`).
- **유한 직렬 확장 배치 (`--delay-ms 2250`, 0 HTTP 429/403)**:
  - 우선 사슬 조례 `+200`건 (`1,266 → 1,466 / 3,499`, 잔여 `2,033`): Batch W3-A(`100/100`) + Batch W3-B(`100/100`).
  - 형제 저장소 `law_atlas_breadth.jsonl` `hier` `+100`건 (`52 → 152 / 1,624`, `hierarchy` 누적 `154`건): Batch W3-C1(`50/50`) + Batch W3-C2(1차 `50/50`).
  - **전체 300건 디스크 스테이징 멱등 중복차단 실증**: `calls=0, ok=0, skip=300, fail=0, exit=0`.
  - 체크포인트 영수증: `results/local/collector_wave3_checkpoint.json` (`fe7245012f6328a53009694b16415c3627fff8ac3c1d6e51fac95568848b9d4f`, `fetch_ledger.jsonl` `3,272`줄 `07ce6ec1...`).

### 9.2 1,466개 조례 증분 재파싱·수치 추출·델타 30건 양모델 전수 교차검수
- **Rust 크레이트 보안·정확도 강화**:
  - `tools/local/values/src/text.rs`: `"합한"`/`"합하여"`/`"합하는"` → `op=add` 분류 추가(`is_heavy_base` 가드를 `has_add` 위에 유지, 회귀 시험 추가).
  - `tools/fetch/src/{lib.rs,runner.rs}`: `State.last_call_unix_ms` 밀리초 영속화 + 정수 초 구버전 보수 폴백(`now_unix.saturating_sub(last).saturating_sub(1)`)으로 재시작 경계(`100.999s→101.000s`) 2,250ms 간격 보장.
  - `tools/local/ordin/src/{resolve.rs,lean.rs}` 및 벤더 `ordin`: `NodeState::Moved` → `resolve_reason: "moved"` 정식 분리(1,466조례 실실행에서 정확히 `D07`/`D09` 2건 `moved` 확인).
  - 전체 저장소 14/14 크레이트 27/27 비벤더 루트(+ 벤더 `ordin` 2루트 = 29/29 루트) `#![forbid(unsafe_code)]` 적용 완료.
- **1,466개 조례 전수 증분 출력**:
  - `results/local/l5_values.jsonl` 및 `results/local/l5_values_wave3_expanded.jsonl` (`d2df9c49c6e69a9666630d262dd1c2245148714c10c65d70b6d5e67bb60f61b8`): **`6,009`건**(`+3`: `C_001649_111_aircraft` 3건·`C_001649_81_1_delta` 21건, `0000000` 0건, 주차 가산금 FP 0건, 이중 실행 바이트 일치).
  - `results/local/candidates_verified.jsonl` (`a367b0f825cf661ede99bf7076d866c93d87d32a7ce410aae483dbb6833e13e5`): **`642`건 / `385`개 조례**(`+30`, `deleted=343`/`moved=2`/`no_article=30`/`no_subpath=267`, 100% 이중 64-hex SHA-256 + `quote_sha256`, `human_verified=false` 전건 유지, 신규 30건 `model_reviewed=true` + `"sample30_verdict": "TP"|"FP"` 명시).
- **Wave 3 델타 +30건 전수 이종 모델 정밀도 검수(`results/local/sample30_wave3_delta_verification.json`, `4150582d7d49802be904ff87bc60c1aeee5c894b3201916b085ff6a9a8bbd711`, 유료 API 0건)**:
  - **검수자별 원(raw) 판정률과 조정 판정률 병기**:
    - **Reviewer 1 (`gpt-6-2-thinking`, `xhigh`, 89초)**: 원 판정 **`26/30 TP, 4/30 FP (13.3%)`** — `D07`/`D09`(`deleted`→`moved` 하위라벨 지적), `D12`(검수 패킷 발췌문 내 인접 조문 누락에 따른 fail-closed 지적), `D14`(비정형 오기 파서 절단) 4건 지적.
    - **Reviewer 2 (`gemini-4-neon`, `Extra High`, `apiKey=none`, `truncated=false`)**: 원 판정 **`29/30 TP, 1/30 FP (3.33%)`** — `D14` 1건만 FP 판정.
  - **원문 HTML 직접 대조 및 조정 판정**: `D07`/`D09`는 현행 `지방세징수법 시행규칙 제52조의3`이 본문 없는 `[종전 제52조의3은 제73조의8로 이동 <2022. 3. 18.>]` 공백 조문이며 `NodeState::Moved` 수정(`resolve_reason: "moved"`)으로 하위라벨을 분리(`TP`), `D12`는 `지방세기본법 시행령` 원문에 `제61조의2` 0건(`제61조→제62조→제62조의2`, `TP`), `D14`는 강남구 조례 원문 오기 `「지방세징수법」 제7조제2조제3항`을 파서가 뒤쪽 `제2조제3항`으로 절단한 **확정 FP** → 원문 HTML 대조 + `NodeState::Moved` 수정 후 **조정 판정 `29/30 TP, 1/30 FP (3.33% <= 5.0% PASS)`**. 단, **`human_verified=0` (`642/642` 전건 사람 미확인)** 이며 모델 간 원 판정이 갈렸던 **`D07`/`D09`/`D12` 3건은 독립·사람 재확인 대기 대상**으로 `results/local/summary.json`에 명시했다.

### 9.3 `lean/local` Wave 3 클린 이중 빌드·공리·증인·음수 대조군
- 이중 `lean-gen`(`DOUBLE_GEN_MATCH=TRUE`, `BANNED_LINES=0`)으로 변동 Range 모듈 2건 반영: `C_001649_111_aircraft.lean` (`9e83192c...`, `inside=3`, `outside=0`), `C_001649_81_1_delta.lean` (`6791972b...`, `inside=21`, `inside_p0`+`inside_p1` 분할 → `+2` 정리, `outside=0`).
- Lean 4.35(코어 전용·Mathlib 없음) 클린 검증: **97 `.lean` 파일**(공통 5 포함 102 Lake 작업), **`789` `theorem` + `17` `example`**, `0` 경고·`0` 금지 토큰·`0` 자리표시자 `0000000`, Build 1(`150.7s`) == Build 2(`142.2s`) **97/97 `.olean` 매니페스트 SHA-256 `ea31ca2e9690974b2a848444b7bf39e41511d6a83241d5f7419e3809ff94e497` (`DOUBLE_BUILD_MATCH=True`)**, `#print axioms` **20/20 표준 공리만**(무공리 8 + `propext`/`Quot.sound` 12), 커널/`#eval` 비공집합 증인 3건(`aircraft=3`, `tax81_delta=21`, `municipalBrokerageAll=208`), Wave 3 신규 음수 대조군 **2/2 `decide` 반박**(누적 12/12 반박).

---

## 10. Wave 4 — 인용문 원문 문맥 복원(`N5`)·체크포인트 범위 분리(`N1`)·공개 위생 마감(`N2`)

- **인용문 원문 문맥 복원 (`N5`, `tools/local/ordin` + `tools/local/values/vendor/ordin`)**:
  - `cite::evidence_context(frag_text, start, end)`(UTF-8 문자 경계 안전, 문장·공백 경계 확장, 단어 중간 절단 0건)를 추가하고 `edges.jsonl`/`unresolved.jsonl`에 `evidence_context`를 출력하도록 개선했다(`lean-gen` 출력 및 `lean/local/` 변경 0건).
  - 로컬 원본 HTML(HTTP 호출 0건)로 1,466개 조례를 재실행해 `results/local/candidates_verified.jsonl` (`a367b0f825cf661ede99bf7076d866c93d87d32a7ce410aae483dbb6833e13e5`) 642건 전수 인용문을 원문 조항 문맥으로 복원했다:
    - 10자 이하 짧은 조각(`"제6항"`, `"제14호"`, `"제2조제3항"` 등): **`366건 → 0건`**.
    - 384행(`D14` 서울특별시 강남구 구세 징수 조례): 원문 오기 **`「지방세징수법」(이하 “법”이라 한다) 제7조제2조제3항에 따른 사업의 정지 또는 허가 등의 취소를 요구할 수 있는 체납액은 3회 이상 체납하고 100만원 이상인 경우로 한다.`** 전체 노출.
    - 642/642건 원본 HTML 바이트 원문 대조 불일치 `0건`, 전건 `quote_sha256` 및 양쪽 파일 64-hex `sha256` 검증 완료, `deleted=343`/`moved=2`/`no_article=30`/`no_subpath=267`, `human_verified=false` `642/642`, `sample30_verdict` 30행(`29 TP`, `1 FP [D14]`) 100% 보존.
- **체크포인트 범위 분리 (`N1`, `results/local/collector_wave3_checkpoint.json` `fe724501...`)**:
  - `code_enforced_floor_ms: 2000`과 `delay_ms: 2250`을 명시하고, 격리 스테이징 재수집(`prior_cache_overlap_refetches_in_batch: 86`)과 전체 300건 디스크 스테이징 멱등 검증(`pass2_idempotency_proof_duplicate_fetches: 0`)의 범위를 분리 기록했다.
- **클린 클론 CI 및 공개 위생 (`N2`)**:
  - 비추적 원문 폴더가 없는 클린 클론 환경에서 5개 기초 크레이트 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` **172/172 PASS**(`N5` 회귀 2종 + 500건 시드 속성 시험 `0x4E35_C0DE_2026` + `F4` `moved`/`deleted` 회귀 포함).
  - 최신 요약·통제 영수증: `results/local/summary.json` (`5be62cfe0fe3e2ff95d17cf93da854c9ca4eb32f90ca6362bc8e877407c69295`), `results/local/poteto_controls.json` (`e69e5a0c35b4176e7adeee74d8d351aacae711bd49a5ee937d063a5dd94d0d33`), `results/local/sample30_wave3_delta_verification.json` (`4150582d7d49802be904ff87bc60c1aeee5c894b3201916b085ff6a9a8bbd711`).
