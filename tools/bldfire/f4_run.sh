#!/usr/bin/env bash
# rust-exception: platform — pcompute glue for the F4 regression run; all judging logic is in bfscan and the run-folder summary
set -u; B=target/release/bfscan; T=testdata; O=out/f4; mkdir -p "$O"; : > "$O/run.log"
cargo build --release -j 4 > "$O/build.log" 2>&1; echo "build_exit=$?" >> "$O/run.log"
while IFS=$'\t' read -r id day prev; do
  [ -z "$id" ] && continue
  "$B" names --text-json "$T/f4/$id.old.json" --renames "$T/renames.tsv" --as-of "$day" > "$O/$id.old_at_fix.jsonl" 2>> "$O/run.log"; echo "$id old_at_fix exit=$?" >> "$O/run.log"
  "$B" names --text-json "$T/f4/$id.new.json" --renames "$T/renames.tsv" --as-of "$day" > "$O/$id.new_at_fix.jsonl" 2>> "$O/run.log"; echo "$id new_at_fix exit=$?" >> "$O/run.log"
  "$B" names --text-json "$T/f4/$id.old.json" --renames "$T/renames.tsv" --as-of "$prev" > "$O/$id.old_before.jsonl" 2>> "$O/run.log"; echo "$id old_before exit=$?" >> "$O/run.log"
  "$B" cites --text-json "$T/f4/$id.old.json" --known "$T/known_laws_20261211.txt" > "$O/$id.old_cites.jsonl" 2>> "$O/run.log"; echo "$id old_cites exit=$?" >> "$O/run.log"
  "$B" cites --text-json "$T/f4/$id.new.json" --known "$T/known_laws_20261211.txt" > "$O/$id.new_cites.jsonl" 2>> "$O/run.log"; echo "$id new_cites exit=$?" >> "$O/run.log"
  "$B" organs --text-json "$T/f4/$id.old.json" --rules "$T/organ_rules.tsv" --as-of "$day" > "$O/$id.old_organs.jsonl" 2>> "$O/run.log"; echo "$id old_organs exit=$?" >> "$O/run.log"
  "$B" organs --text-json "$T/f4/$id.new.json" --rules "$T/organ_rules.tsv" --as-of "$day" > "$O/$id.new_organs.jsonl" 2>> "$O/run.log"; echo "$id new_organs exit=$?" >> "$O/run.log"
  "$B" organs --text-json "$T/f4/$id.old.json" --rules "$T/organ_rules.tsv" --as-of "$prev" > "$O/$id.old_organs_before.jsonl" 2>> "$O/run.log"; echo "$id old_organs_before exit=$?" >> "$O/run.log"
  "$B" dates --text-json "$T/f4/$id.old.json" --as-of "$day" > "$O/$id.old_dates.jsonl" 2>> "$O/run.log"; echo "$id old_dates exit=$?" >> "$O/run.log"
  "$B" dates --text-json "$T/f4/$id.new.json" --as-of "$day" > "$O/$id.new_dates.jsonl" 2>> "$O/run.log"; echo "$id new_dates exit=$?" >> "$O/run.log"
done < "$T/f4/asof.tsv"
wc -l "$O"/*.jsonl >> "$O/run.log"; cat "$O/run.log"
