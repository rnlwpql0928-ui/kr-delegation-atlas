#!/usr/bin/env bash
# rust-exception: platform — shell glue to run fmt/clippy/test and bfscan batch checks; logic lives in the Rust crate
set -u; mkdir -p out; : > out/run.log
{ [ -d out/_fmt ] && mv out/_fmt "_fmt_prev_$(date +%s)"; cargo fmt --check; echo "fmt_exit=$?"; cargo clippy --all-targets -j 4 -- -D warnings; echo "clippy_exit=$?"
  cargo test -j 4; echo "test_exit=$?"; cargo build --release -j 4; echo "build_exit=$?"; } > out/build.log 2>&1
B=target/release/bfscan; T=testdata
for f in bld_decree_bp1 fire_decree_bp2 fire_decree_bp4 fire_decree_bp5 fire_decree_bp7; do
  for c in items ths refs; do "$B" $c $T/$f.txt > out/$f.$c.jsonl 2>> out/run.log; echo "$f $c exit=$?" >> out/run.log; done
  "$B" names $T/$f.txt --renames $T/renames.tsv --as-of 20261211 > out/$f.names.jsonl 2>> out/run.log; echo "$f names exit=$?" >> out/run.log
done
"$B" quotes $T/lean/Tables.lean --doc 별표1=$T/bld_decree_bp1.txt --doc 별표2=$T/fire_decree_bp2.txt --doc 별표1@20230912=$T/old/bld_decree_bp1_20230912.txt > out/quotes_Tables.jsonl 2>> out/run.log; echo "quotes Tables exit=$?" >> out/run.log
"$B" quotes $T/lean/Install.lean --doc 별표4=$T/fire_decree_bp4.txt > out/quotes_Install.jsonl 2>> out/run.log; echo "quotes Install exit=$?" >> out/run.log
wc -l out/*.jsonl >> out/run.log
grep -E 'test result|_exit=|^error|^warning|panicked|FAILED|failed' out/build.log | head -60
cat out/run.log; tail -n 1 out/quotes_*.jsonl
