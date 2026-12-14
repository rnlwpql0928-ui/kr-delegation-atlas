# 원문 보관 규격 v1 — 로컬 비추적 원문 저장소

정한 날: 2026-12-11. 관리 갈래: 기초·자치법규 갈래. id는 `spec/ids.md`를 따른다.

law-atlas `docs/04_자료규격.md` §1(원문 사본)과 맞물린다. 중앙 법령은 그 꼴을 그대로 쓰고, 이 문서는 행정규칙·자치법규·위임 연결·옛 판본·요청 대기열을 더한다.

## 1. 지키는 것

1. **원 응답을 바이트 그대로** 둔다. JSON-RPC 봉투, HTML, XML 모두 고치지 않는다(줄바꿈·인코딩 포함).
2. 파일마다 받은 기록을 남긴다: 무엇을(도구·주소·인자·방법), 언제(초 단위 `+09:00`), 크기, SHA-256(소문자 16진수), HTTP 상태.
3. 판(시행본)마다 폴더가 따로다. 한 번 다 받은 폴더(`complete: true`)는 고치지 않는다. 새 판은 새 폴더다. 덜 받은 폴더는 이어받기만 한다(이미 있는 파일은 해시가 맞으면 건너뜀).
4. 법제처를 부르는 것은 단일 직렬 수집기(`tools/fetch`) 하나다. 전체 2초에 1회 이하를 강제하며, 429·차단 기미가 보이면 멈추고 10분 쉰 뒤 간격을 두 배로 늘린다.
5. 모든 파서·분석 도구는 이 로컬 사본만 읽기 전용으로 읽는다.

## 2. 출처 셋

| 이름 | 주소 | 인증 | 쓰는 곳 |
|---|---|---|---|
| `lawmcp` | `https://www.law.go.kr/lawmcp` (JSON-RPC `tools/call`, POST, `Accept: application/json, text/event-stream`) | 없음 | 중앙 법령 조문·별표·연혁, 위임 연결, 자치법규 본문·검색 |
| `lsw` | `https://www.law.go.kr/LSW/…` 화면·내부 주소 | 없음 | 자치법규ID(`ordinInfoP.do`), 행정규칙 화면·본문(`admRulInfoP.do`·`admRulLsInfoR.do`), 지자체 코드(`ordinSc.do`·`AreaListR.do`) |
| `drf` | `https://www.law.go.kr/DRF/…` 공개 OpenAPI | `OC` 필요 | 쓰지 않는다. 필요해지면 `BLOCKED: 사용자 승인 필요 OC 발급`으로 둔다 |

`lawmcp` 도구 목록(00:18에 `tools/list`로 확인): `search_ordinances`·`get_ordinance`·`check_ordinance_updates`·`compare_ordinance_with_law`·`get_delegated_ordinances`·`get_three_tier_comparison`·`get_law_hierarchy`·`get_law_as_of_date`·`compare_law_versions`·`get_attached_form`·`get_law_info` 등 24개. 행정규칙 전용 도구는 없어 `lsw`로 받는다.

## 3. 폴더

```
<원문_루트>\
  lawgokr\<법령ID>\<mst>_<ef_yd>\        중앙 법령 판 — law-atlas §1 꼴 그대로(manifest·articles·attached·three_tier·hierarchy)
  asof\<법령ID>\<ef_yd>\                  옛 판 조문 — get_law_as_of_date(date=시행일, no=조) 응답
    manifest.json
    articles\<조>[_<가지>].json
    list.json                              no 없이 부른 조문 목록
  versions\<법령ID>\<from>_<to>.json      compare_law_versions 응답(두 시점 비교) / <date>.json(한 번의 개정)
  info\<법령ID>\<mst>.json                get_law_info(mst) — 제·개정이유가 든 공포본 카드
  delegation\<법령ID>\<mst>\              get_delegated_ordinances
    list.json                              no 없이
    articles\<조>[_<가지>].json            no=조
    region\<lg_code>.json                  region 지정(목록)
  ordin\<lg_code>\<ordinId>\<ordinSeq>_<ef_yd>\   자치법규 판
    manifest.json
    page.html                              lsw ordinInfoP.do?ordinSeq= (ordinId·ordinKndCd 읽는 곳)
    ordinance.json                         lawmcp get_ordinance(mst=ordinSeq) 전체
    articles\<조>[_<가지>].json            get_ordinance(mst, no) — 전체 응답의 「생략」에 든 조만
  ordin_hist\<lg_code>\<ordinId>.html     lsw ordinHstListR.do (POST ordinSeq·ordinId) — 그 자치법규의 모든 판(ordinSeq·시행일·공포번호)
  ordin_reason\<lg_code>\<ordinId>\<ordinSeq>.html   lsw ordinRvsDocInfoR.do — 그 판의 제·개정이유
  admrule_hist\<admRulId>.html            lsw admRulHstListR.do (POST admRulSeq·admRulId) — 행정규칙의 모든 판
  ordin_index\                            자치법규 목록 수집(검색 응답 원본)
    search\<질의 SHA-256 앞 16자>_p<쪽>.json
  admrule\<admRulId>\<admRulSeq>_<ef_yd>\  행정규칙 판
    manifest.json
    page.html                              lsw admRulInfoP.do (admRulId·efYd·prmlYd·prmlNo 읽는 곳)
    body.html                              lsw admRulLsInfoR.do (POST admRulSeq=)
  lg_codes\                               지자체 기관코드 원 응답(raw\)과 받은 기록(fetch_log.jsonl)
  requests\                               도메인별 수집 요청 대기열(§6)
  fetch_ledger.jsonl                      수집기 전체 장부(§5)
```

- 폴더 이름의 `<ef_yd>`·`<ordinSeq>`·`<admRulSeq>`는 법제처가 준 값 그대로다.
- 자치법규 폴더 꼭대기가 `<lg_code>`라 지자체별로 묶인다. `lg_code`를 못 정한 판은 `ordin\_unresolved\<ordinId>\…`에 두고 장부에 적는다.

## 4. `manifest.json` (판 폴더마다 하나)

law-atlas `law-atlas.upstream.v1` 칸을 그대로 두고 아래 칸을 더한다. `schema`는 `law-atlas-pro.upstream.v1`이다.

| 칸 | 꼴 | 뜻 |
|---|---|---|
| `schema` | 글 | `law-atlas-pro.upstream.v1` |
| `doc_id` | 글 | `spec/ids.md`의 판 id(예: `KR:ordin:3040000:2145180:20260227`) |
| `doc_kind` | 글 | `act`·`decree`·`rule`·`admrule`·`ordin` |
| `title` | 글 | 법령명·행정규칙명·자치법규명(받은 그대로) |
| `issuer` | 글 | 소관부처·발령기관·지자체 이름(받은 그대로) |
| `lg_code`·`lg_level` | 글·null | 자치법규만. `lg_codes.csv`의 `lg_code`·`level` |
| `stable_id` | 글 | 법령ID·`admRulId`·`ordinId` |
| `version_key` | 글 | `mst`·`admRulSeq`·`ordinSeq` |
| `mst_list` | 글 배열 | 같은 날 시행 공포본이 여럿일 때 모두(아니면 하나) |
| `subtype` | 글·null | 법종구분·행정규칙 종류·`ordinKndCd`(C0001 조례, C0002 규칙 …) |
| `ef_yd` | 글 | 시행일자 YYYYMMDD |
| `promulgated` | 글·null | 공포일자(행정규칙은 발령일자 `prmlYd`) |
| `promulgation_no` | 글·null | 공포번호(행정규칙은 발령번호 `prmlNo`) |
| `revision_kind` | 글·null | 제정·일부개정·전부개정·타법개정 등 |
| `source_url` | 글 | 사람이 여는 법제처 화면 주소(예: `https://www.law.go.kr/LSW/ordinInfoP.do?ordinSeq=2112919`) |
| `started_at`·`finished_at` | 글 | `YYYY-MM-DDTHH:MM:SS+09:00` |
| `delay_ms` | 수 | 호출 사이 최소 간격 |
| `files` | 배열 | 파일마다 `path`(폴더 안 상대 경로)·`source`(`lawmcp`·`lsw`)·`tool`(lawmcp 도구 이름, lsw는 null)·`url`·`method`·`arguments`(lawmcp 인자 또는 lsw 폼 값)·`http_status`·`sha256`·`bytes`·`fetched_at` |
| `missing` | 배열 | 못 받은 것마다 `tool` 또는 `url`·`arguments`·`reason`(`http_<코드>`·`timeout`·`rpc_error`·`lg_code_unresolved`·`not_found` 등)·`tries` |
| `complete` | 참거짓 | `missing`이 비면 true |

- 시행일·공포일은 응답 글에서 읽은 값이다. 화면에서 읽었으면(`page.html`의 `efYd`) 그 사실을 `files[].path`로 알 수 있게 그 파일이 `files`에 있어야 한다.

## 5. 수집기 장부 `fetch_ledger.jsonl`

호출 한 번에 한 줄, 덧붙이기만 한다.

```json
{"ts":"2026-12-11T00:20:03+09:00","source":"lsw","tool":null,"url":"https://www.law.go.kr/LSW/ordinInfoP.do?ordinSeq=2112919","method":"GET","arguments":null,"http_status":200,"bytes":74287,"sha256":"…","elapsed_ms":812,"path":"ordin/3040000/2145180/2112919_20260227/page.html","outcome":"ok","job":"chain:act001814#9-2"}
```

- `outcome`: `ok`·`skip_have`(이미 있음, 해시 맞음)·`missing`(파일은 두되 다음에 다시: `isError`·`expect` 없음)·`fail`·`retry`·`rejected`(일감 줄이 틀림)·`throttled`(429·403·짧은 차단 화면 → 멈춤)·`lock_takeover`(낡은 잠금 넘겨받음). 실행기 `tools/fetch`(`lawpro-fetch`)와 같다. 실행기가 나오기 전 임시로 받은 줄에는 `runner` 칸(`mini_exec.py`·`central_web.sh`)이 있다.
- `job`: 무엇 때문에 받았는지(`chain:…`·`request:<도메인>:<줄 번호>`·`central:<법령ID>`·`l1_probe`).

## 6. 요청 대기열 `requests\`

- 각 도메인은 `requests\<도메인이름>.jsonl`에 한 줄씩 덧붙인다: `{"ts","kind","id","as_of","why"}`. `kind`는 `law|law_asof|byeolpyo|admrule|ordin|reason|history`.
  - `id`는 `spec/ids.md`의 id나 work id. 아직 id를 모르면 법령명·조례명·`ordinSeq` 글도 받는다(수집기가 id로 바꿔 결과에 적는다).
- 단일 직렬 수집기는 대기열을 순서대로 읽고, 처리한 줄마다 `requests\<도메인이름>.done.jsonl`에 한 줄 덧붙인다.

```json
{"ts":"…","req_line":7,"req_sha256":"<요청 줄 바이트의 SHA-256>","status":"done|failed|duplicate|rejected","doc_id":"KR:…","paths":["<원문_루트>/…/manifest.json"],"sha256":["…"],"reason":null}
```

- `req_line`은 1부터 센 줄 번호, `req_sha256`은 그 줄(줄바꿈 뺌)의 해시다. 같은 해시가 이미 처리됐으면 `duplicate`.
- `rejected`는 꼴이 틀린 줄이다. `reason`에 무엇이 틀렸는지 적는다.

## 7. 해시와 글

- 파일 해시는 받은 바이트 그대로의 SHA-256이다.
- 조문 글 해시(`block_sha256`·`text_sha256`)는 law-atlas §2 규칙을 그대로 쓴다. 자치법규는 법제처가 조를 한 덩어리 글로 주므로, 조 블록 글 = 그 조 `내용`에서 줄 끝 공백만 지운 글이다. 항·호로 나눈 노드의 `text`는 L4 파서가 자른 조각이고, 자른 조각을 순서대로 구분 글자 없이 이으면 조 블록 글과 같아야 한다(파서 시험 조건, 조각 사이 공백도 조각 안에 남긴다).

## 고친 기록

- 2026-12-11 v1 처음 씀.
- 2026-12-14 공개 문서 위생 정리(내부 작업 용어·비공개 규칙 파일명·비추적 로컬 경로 표기 정리).
