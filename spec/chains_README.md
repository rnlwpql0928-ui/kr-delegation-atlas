# 위임 사슬 표 `chains.csv` — 읽는 법

만든 도구: `tools/local/chains`(Rust 크레이트 `lawpro-chains`). 만든 날: 2026-12-11. 바깥 서버를 부르지 않고 로컬 비추적 원문 저장소의 원 응답만 읽는다.

## 지금 상태 (부분)

- 이 `chains.csv`(385줄)·`chains_summary.json`은 2026-12-11 기준 로컬 비추적 원문 저장소의 `delegation/by_name/*/articles/*.json` 230개로 만든 **부분 결과**다. 위임 조 92개(주차장법·지방세법·지방세특례제한법 등)는 아직 받지 않았다(`chains_summary.json`의 `missing_article_files`).
- `info/by_name/<법령명>.json`이 아직 없어 모든 줄이 `info_missing`이다. 그래서 `law_id`·`ef_yd`·`law_kind`·`upper_article_id`·`upper_node_id`가 비어 있고, `chain_id` 앞부분은 법령명 SHA-256 앞 8자다. 법령 정보가 들어온 뒤 다시 돌리면 `chain_id` 앞부분이 법령ID로 바뀐다.
- 다시 만들기(입력 원문을 `work_in/`에 배치한 뒤):
  `cargo run --manifest-path tools/local/chains/Cargo.toml -q -- chains --upstream work_in --domains work_in/domains.csv --out-csv out/chains.csv --out-summary out/chains_summary.json`

## 한 줄 = 위임 문구 하나

`articles/<조키>.json`의 `위임_문구[]` 하나(항·호 하나)가 한 줄이다. 정렬은 법령 이름 → 조 번호 → 문구 순번이라 같은 입력이면 같은 바이트다. UTF-8, BOM 없음, LF.

| 칸 | 뜻 |
|---|---|
| `chain_id` | `<법령ID 또는 법령명 해시 8자>_<조키>_<문구 순번(1부터)>` |
| `domain` | `domains.csv`에 지정된 분야. 없으면 `unknown` |
| `law_id`·`ef_yd`·`law_kind` | `info/by_name/<법령명>.json`(`get_law_info`)의 법령ID·현행 시행본 시행일자·법종구분(법률 act, 대통령령 decree, 총리령·…부령 rule) |
| `article` | 응답의 `조` 글(「제9조(노상주차장의 주차요금 징수 등)」) |
| `upper_article_id` | `KR:<law_kind>:<law_id>:<ef_yd>#<조키>` (법령 정보가 없으면 빈 칸) |
| `upper_node_id` | 문구 맨 앞 표지로 정한 항 노드 `…#<조키>-<항>`. 원문자 ①…⑳·㉑…㊿ → 그 항, 표지 없음 → 항 0 |
| `node_note` | `;`로 이은 표지(아래) |
| `wording` | 원문 그대로 |
| `class` | `numeric_range` · `other` · `matter` |
| `range_op` | `le` `lt` `ge` `gt` `between` `pm` `scope`, 테두리가 없으면 빈 칸 |
| `range_lo`·`range_hi` | 분수 글자 `분자/분모`. le·lt·scope·pm은 `range_hi`, ge·gt는 `range_lo`, between은 둘 다 |
| `range_unit` | `ratio`(분의·퍼센트·배) `won` `m` `m2` `day` `month` `year` `hour` `count` `floor`, 그 밖은 원문 단위 글자, 단위 없는 수(「0.4 범위에서」)는 빈 칸 |
| `range_text` | 판정 근거가 된 문구 안의 연속 부분 글 그대로 |
| `local_kind` | `ordinance`(조례) · `rule`(규칙으로, 「시행규칙」 제외) · `both` |
| `linked_count` | 그 문구의 `조례_수` |
| `linked_lg_estimate` | 응답 `조례[]` 자치법규명 첫 낱말(지자체 이름)의 서로 다른 수. 같은 이름 다른 지자체(고성군 등)가 합쳐지므로 어림 |
| `source_path`·`source_sha256` | 읽은 원 응답(뿌리 상대 경로)과 그 바이트의 SHA-256 |

## 판정 차례

1. **숫자 테두리**(`numeric_range`): 숫자 덩이 바로 뒤에 범위 낱말(이상·이하·이내·미만·초과·범위·까지·한도, 「…을 초과하지 아니하는 범위」)이 있고, 그 뒤가 테두리 꼴(「의 범위에서」「에서」「로」「의 금액」 등)이며, 그 문장(「다.」까지)에 조례·규칙이 있을 때.
   - 조문 번호(「제3호」「제8조의2」「같은 법 제51조제3항」「별표 4」), 날짜(「7월 16일부터 7월 31일까지」「2028년 12월 31일」), 목록 번호(「2)의」)는 숫자로 세지 않는다.
   - 「1천제곱미터 이상인 건축물」「2층 이하로서」「30년 이상 지난」「1년을 초과하는 면허」처럼 뒤가 「인·로서·지난·하는」이면 조건이라 테두리가 아니다.
   - 「가감」「더하거나 빼」가 같은 문장에서 테두리 뒤에 오면 `pm`. 「100분의 50의 범위에서 가감」.
   - 문구에 테두리가 여럿이면 첫 것을 쓰고 `review:multiple_bounds:N`을 단다.
2. **`bounds_in_items`**(`numeric_range`, range 칸 빈 칸): 「다음 각 호의 범위에서 … 조례로 정하는 비율」처럼 숫자가 아래 호에 있는 것. 호 원문으로 사슬을 늘리는 일(`expanded_from_items`)은 아직 안 했다(중앙 법령 전문 HTML 파서 대기).
3. **`range_in_lower_law`**(`other`): 숫자 없이 「대통령령으로 정하는 (기준의) 범위에서 … 조례로」.
4. **`other`**: 숫자 없이 「달리·다르게·따로 정하」「완화하」「강화하」「가감하」「가중하」「경감하」「감경하」「감면하」「적용하지 아니」(「가중될」처럼 「하·할·한」이 안 붙으면 세지 않음).
5. **`matter`**: 그 밖.

## 숫자 적는 법

- 분수는 줄이지 않는다: 「100분의 50」→ `50/100`, 「2분의 1」→ `1/2`, 「4배」→ `4/1`, 「3천만원」→ `30000000/1`, 「1만원」→ `10000/1`, 「10,000원」→ `10000/1`, 「125퍼센트」→ `125/100`.
- 소수는 자릿수대로 분모에 10을 곱한다: 「1천분의 2.3」→ `23/10000`, 「0.5배」→ `5/10`, 「0.4」→ `4/10`.

## `node_note` 표지

| 표지 | 뜻 |
|---|---|
| `item_without_paragraph:<호>` | 「8.」처럼 호로 시작해 어느 항인지 모름 → `upper_node_id` 빈 칸 |
| `subitem_without_paragraph:<목>` | 「나.」「3)」로 시작(항 번호 없는 확장 표지) → 빈 칸 |
| `unreadable_marker` | 「?」·깨진 글자로 시작 → 빈 칸 |
| `bounds_in_items` | 숫자가 아래 호에 있음 |
| `range_in_lower_law` | 범위를 하위 법령에 다시 넘김 |
| `info_missing` / `info_field_missing:<칸>` / `info_bad_*` / `info_unknown_law_kind:<값>` | 법령 정보 파일 없음 / 칸을 못 찾음 / 꼴이 다름 |
| `review:multiple_bounds:N` | 테두리 N개, 첫 것만 씀 |
| `review:weak_bound` | 「60일 이내의 기간」처럼 테두리로 봤지만 사람이 볼 것 |
| `review:upto_bound` | 「100분의 50까지 초과하여」를 `le`로 봄 |
| `review:range_word_unclear` | 숫자 뒤 범위 낱말의 뒤가 테두리·조건 어느 쪽인지 모름(판정에 안 씀) |
| `review:bound_outside_delegating_sentence` | 테두리가 조례·규칙 없는 문장에 있음(판정에 안 씀) |
| `review:truncated` | 문구가 「…」로 끝남(목록 응답) |

`chains_summary.json`의 `review_chains`에 사람이 볼 줄을 모았다.
