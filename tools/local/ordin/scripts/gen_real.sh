#!/bin/sh
# 실제 자료로 lean-gen: 본보기 조례 둘(광진 2112919·광명 2187433) × 주차장법·시행령·시행규칙(시험 자료 사본,
# upstream/central_web과 바이트 같음), as_of=20261211. 크레이트 뿌리에서 돌린다.
# 쓰는 곳: $1 (기본 gen_real). 출력 꼴은 lean/local과 같다: $1/run1/LawProLocal/Gen/**, $1/run1/LawProLocal.lean.
# 두 번 생성해(run1·run2) 파일마다 SHA-256 목록을 비교한다.
set -eu
B=${BIN:-target/debug/lawpro-ordin}
W=${1:-gen_real}
F=tests/fixtures
P=$(pwd)
rm -rf "$W"
for s in 2112919 2187433; do
  mkdir -p "$W/up/ordin_seq/$s"
  cp "$F/ordin_$s.html" "$W/up/ordin_seq/$s/body.html"
done
"$B" index --upstream "$W/up" --lg-codes "$F/lg_codes.csv" --out "$W/index.jsonl"
{
  printf '{"law_name":"주차장법","law_id":"001814","kind":"act","ef_yd":"20260828","html_path":"%s"}\n' "$P/$F/central_283743_20260828.html"
  printf '{"law_name":"주차장법 시행령","law_id":"004946","kind":"decree","ef_yd":"20260828","html_path":"%s"}\n' "$P/$F/central_288729_20260828.html"
  printf '{"law_name":"주차장법 시행규칙","law_id":"008238","kind":"rule","ef_yd":"20260727","html_path":"%s"}\n' "$P/$F/central_288421_20260727.html"
} > "$W/central_map.jsonl"
"$B" parse --upstream "$W/up" --index "$W/index.jsonl" --out "$W/data" --central "$W/central_map.jsonl" --as-of 20261211
"$B" central --html "$F/central_283743_20260828.html" --kind act --law-id 001814 --ef-yd 20260828 --out "$W/central/act_001814_20260828"
"$B" central --html "$F/central_288729_20260828.html" --kind decree --law-id 004946 --ef-yd 20260828 --out "$W/central/decree_004946_20260828"
"$B" central --html "$F/central_288421_20260727.html" --kind rule --law-id 008238 --ef-yd 20260727 --out "$W/central/rule_008238_20260727"
"$B" cites --data "$W/data" --out "$W/cites.csv"
for r in 1 2; do
  "$B" lean-gen --data "$W/data" --central-data "$W/central" \
    --out "$W/run$r/LawProLocal/Gen" --root "$W/run$r/LawProLocal.lean" > "$W/leangen_run$r.txt"
  (cd "$W/run$r" && find . -type f | LC_ALL=C sort | xargs sha256sum) > "$W/sha_run$r.txt"
done
cat "$W/leangen_run1.txt"
if cmp -s "$W/sha_run1.txt" "$W/sha_run2.txt"; then echo "SAME_BYTES=1 files=$(wc -l < "$W/sha_run1.txt")"; else echo "SAME_BYTES=0"; exit 1; fi
echo "BANNED_LINES=$(grep -rnE 'sorry|admit|axiom|unsafe|native_decide' "$W/run1" --include='*.lean' | wc -l)"
