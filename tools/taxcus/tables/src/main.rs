//! taxcus-tables — 법제처 조문 응답에서 누진 세율표를 읽어 Lean 자료·확인 정리와 결과 JSON을 만든다.
//!
//! 쓰기: `taxcus-tables --spec <spec.json> --src <응답 폴더> --lean-dir <TaxCus 폴더> --json-out <tables.json>
//!        --cand-out <candidates.jsonl>`
//! 표 하나를 못 읽어도 멈추지 않고 그 표를 「읽지 못함」으로 적는다. 입력 파일이 없거나 꼴이 틀리면 종료 2.

#![forbid(unsafe_code)]

mod boxtable;
mod check;
mod lean;
mod money;
mod row;
mod source;

use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Deserialize)]
struct Spec {
    tables: Vec<TableSpec>,
    #[serde(default)]
    pairs: Vec<PairSpec>,
}

#[derive(Deserialize)]
struct TableSpec {
    name: String,
    file: String,
    law_name: String,
    law_id: String,
    kind: String,
    mst: String,
    ef_yd: String,
    article: String,
    path: String,
    table: usize,
    title: String,
    domain: String,
}

#[derive(Deserialize)]
struct PairSpec {
    a: String,
    b: String,
    k: u128,
    why: String,
}

struct Args {
    spec: PathBuf,
    src: PathBuf,
    lean_dir: PathBuf,
    json_out: PathBuf,
    cand_out: PathBuf,
}

fn kv(args: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut m: BTreeMap<String, String> = BTreeMap::new();
    let mut it = args.iter();
    while let Some(k) = it.next() {
        if !k.starts_with("--") {
            return Err(format!("알 수 없는 인자: {k}"));
        }
        let v = it.next().ok_or_else(|| format!("{k} 값 없음"))?;
        m.insert(k.clone(), v.clone());
    }
    Ok(m)
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let m = kv(args)?;
    let get = |k: &str| {
        m.get(k)
            .map(PathBuf::from)
            .ok_or_else(|| format!("{k} 필요"))
    };
    Ok(Args {
        spec: get("--spec")?,
        src: get("--src")?,
        lean_dir: get("--lean-dir")?,
        json_out: get("--json-out")?,
        cand_out: get("--cand-out")?,
    })
}

fn write(path: &Path, data: &str) -> Result<(), String> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)
            .map_err(|e| format!("{}: 폴더 만들기 실패: {e}", p.display()))?;
    }
    std::fs::write(path, data).map_err(|e| format!("{}: 쓰기 실패: {e}", path.display()))
}

fn valid_ident(s: &str) -> bool {
    let mut cs = s.chars();
    matches!(cs.next(), Some(c) if c.is_ascii_alphabetic())
        && cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// 옛 판본 돌리기: `history --spec <spec.json> --src <응답 폴더> --list <목록.tsv> --out <결과.jsonl>`.
/// 목록 한 줄 = 표 이름, 판 이름, 날짜, Markdown 파일 경로(탭 구분). 현재 판(응답)에서 그 표가 조문 안 몇 번째
/// 표인지 세어 옛 판 Markdown의 같은 조 같은 순번 표를 읽고 같은 확인을 한다. 한 줄이 실패해도 다음 줄로 간다.
fn run_history(args: &[String]) -> Result<(), String> {
    let m = kv(args)?;
    let get = |k: &str| {
        m.get(k)
            .map(PathBuf::from)
            .ok_or_else(|| format!("{k} 필요"))
    };
    let (spec_p, src, list_p, out_p) =
        (get("--spec")?, get("--src")?, get("--list")?, get("--out")?);
    let spec: Spec = serde_json::from_slice(
        &std::fs::read(&spec_p).map_err(|e| format!("{}: {e}", spec_p.display()))?,
    )
    .map_err(|e| format!("spec 꼴이 다름: {e}"))?;
    let mut current: BTreeMap<String, (usize, Vec<row::Bracket>, String)> = BTreeMap::new();
    for t in &spec.tables {
        let art = source::load(&src.join(&t.file))?;
        let off = source::table_offset(&art.body, &t.path)? + t.table;
        let rows = source::locate(&art.body, &t.path)
            .and_then(|(text, _)| {
                let ts = boxtable::extract(&text);
                ts.get(t.table)
                    .cloned()
                    .ok_or_else(|| "표 없음".to_string())
            })
            .and_then(|bt| row::read_table(&bt))
            .unwrap_or_default();
        current.insert(t.name.clone(), (off, rows, t.article.clone()));
    }
    let list =
        std::fs::read_to_string(&list_p).map_err(|e| format!("{}: {e}", list_p.display()))?;
    let mut lines = Vec::new();
    let (mut n, mut n_read, mut n_bad) = (0, 0, 0);
    for l in list.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 4 {
            return Err(format!("목록 줄 칸이 4개가 아님: {l}"));
        }
        let (name, version, date, md_path) = (f[0], f[1], f[2], f[3].trim_end_matches('\r'));
        let (off, cur_rows, key) = current
            .get(name)
            .ok_or_else(|| format!("spec에 없는 표: {name}"))?;
        n += 1;
        let mut o = json!({"name": name, "version": version, "date": date, "md": md_path, "article_table_index": off});
        let res = std::fs::read_to_string(md_path)
            .map_err(|e| format!("읽기 실패: {e}"))
            .and_then(|md| source::md_article(&md, key).ok_or_else(|| "조 없음".to_string()))
            .and_then(|txt| {
                let ts = boxtable::extract(&txt);
                ts.get(*off)
                    .cloned()
                    .ok_or_else(|| format!("{}번째 표 없음(표 {}개)", off, ts.len()))
            })
            .and_then(|bt| row::read_table(&bt));
        match res {
            Err(e) => {
                o["read"] = json!(false);
                o["error"] = json!(e);
            }
            Ok(rows) => {
                n_read += 1;
                let (wf, cont, anch) = (
                    check::wf(&rows),
                    check::cont(&rows),
                    check::anchors_ok(&rows),
                );
                if !(wf && cont && anch) {
                    n_bad += 1;
                }
                let same = rows.len() == cur_rows.len()
                    && rows.iter().zip(cur_rows).all(|(a, b)| {
                        (a.lo, a.lo_incl, a.hi, a.hi_incl, a.base, a.rate, a.anchor)
                            == (b.lo, b.lo_incl, b.hi, b.hi_incl, b.base, b.rate, b.anchor)
                    });
                o["read"] = json!(true);
                o["checks"] = json!({"wf": wf, "cont": cont, "cont_bad": check::cont_bad(&rows), "anchors": anch});
                o["same_as_current"] = json!(same);
                o["rows"] = json!(rows);
            }
        }
        lines.push(o.to_string());
    }
    let mut body = lines.join("\n");
    body.push('\n');
    write(&out_p, &body)?;
    println!("history versions={n} read={n_read} failing_checks={n_bad}");
    Ok(())
}

/// 심은 결함 시험: `mutate --spec <spec.json> --src <응답 폴더> --out <결과.json>`.
/// 현재 판 표마다 숫자 하나·경계 말 하나를 일부러 바꾼 표를 만들어, 확인 함수가 그것을 잡는지 센다.
/// 바꾸기: ① 누적 세액 +1만원(둘째 줄부터) → 이어짐 ② 이웃 줄 경계를 두 쪽 다 닫기 → 한쪽 닫힘 ③ 기준 금액 +1천만원 → 기준 맞대기
/// ④ 세율 분자 +1(마지막 줄 빼고, 세율 0 줄 빼고) → 이어짐. 원래 표가 모든 확인을 통과한 표만 쓴다.
fn run_mutate(args: &[String]) -> Result<(), String> {
    let m = kv(args)?;
    let get = |k: &str| {
        m.get(k)
            .map(PathBuf::from)
            .ok_or_else(|| format!("{k} 필요"))
    };
    let (spec_p, src, out_p) = (get("--spec")?, get("--src")?, get("--out")?);
    let spec: Spec = serde_json::from_slice(
        &std::fs::read(&spec_p).map_err(|e| format!("{}: {e}", spec_p.display()))?,
    )
    .map_err(|e| format!("spec 꼴이 다름: {e}"))?;
    let mut per_kind: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut missed: Vec<Value> = Vec::new();
    let mut tables_used = 0;
    for t in &spec.tables {
        let art = source::load(&src.join(&t.file))?;
        let Ok(rows) = source::locate(&art.body, &t.path).and_then(|(text, _)| {
            let ts = boxtable::extract(&text);
            ts.get(t.table)
                .cloned()
                .ok_or_else(|| "표 없음".to_string())
                .and_then(|bt| row::read_table(&bt))
        }) else {
            continue;
        };
        if !(check::wf(&rows) && check::cont(&rows) && check::anchors_ok(&rows)) {
            continue;
        }
        tables_used += 1;
        let mut trial = |kind: &'static str, i: usize, mutated: Vec<row::Bracket>, caught: bool| {
            let e = per_kind.entry(kind).or_insert((0, 0));
            e.0 += 1;
            if caught {
                e.1 += 1;
            } else {
                missed.push(json!({"table": t.name, "kind": kind, "row": i, "rows": mutated}));
            }
        };
        for i in 1..rows.len() {
            let mut r = rows.clone();
            r[i].base += 10_000;
            let caught = !check::cont(&r);
            trial("base_plus_10000", i, r, caught);
        }
        for i in 0..rows.len().saturating_sub(1) {
            let mut r = rows.clone();
            r[i].hi_incl = true;
            r[i + 1].lo_incl = true;
            let caught = !check::wf(&r);
            trial("boundary_both_closed", i, r, caught);
        }
        for i in 0..rows.len() {
            if rows[i].anchor_stated {
                let mut r = rows.clone();
                r[i].anchor += 10_000_000;
                let caught = !check::anchors_ok(&r);
                trial("anchor_plus_1e7", i, r, caught);
            }
        }
        for i in 0..rows.len().saturating_sub(1) {
            if rows[i].rate.num > 0 {
                let mut r = rows.clone();
                r[i].rate.num += 1;
                let caught = !check::cont(&r);
                trial("rate_num_plus_1", i, r, caught);
            }
        }
    }
    let kinds: Value = per_kind
        .iter()
        .map(|(k, (n, c))| (k.to_string(), json!({"trials": n, "caught": c})))
        .collect::<serde_json::Map<_, _>>()
        .into();
    let out = json!({"schema": "law-atlas-pro.taxcus.t1.mutate.v1", "tables_used": tables_used, "kinds": kinds, "missed": missed});
    write(
        &out_p,
        &serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?,
    )?;
    println!(
        "mutate tables={tables_used} {}",
        per_kind
            .iter()
            .map(|(k, (n, c))| format!("{k}={c}/{n}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let a = parse_args(args)?;
    let spec_raw =
        std::fs::read(&a.spec).map_err(|e| format!("{}: 읽기 실패: {e}", a.spec.display()))?;
    let spec: Spec =
        serde_json::from_slice(&spec_raw).map_err(|e| format!("spec 꼴이 다름: {e}"))?;
    let mut results: Vec<Value> = Vec::new();
    let mut cands: Vec<String> = Vec::new();
    let mut read_ok: BTreeMap<String, Vec<row::Bracket>> = BTreeMap::new();
    let mut modules: Vec<String> = Vec::new();

    for t in &spec.tables {
        if !valid_ident(&t.name) {
            return Err(format!("표 이름 {}은 Lean 식별자가 아님", t.name));
        }
        let art = source::load(&a.src.join(&t.file))?;
        let block = source::block_sha256(&art.body);
        let law_kind_ok = matches!(t.kind.as_str(), "act" | "decree" | "rule");
        if !law_kind_ok {
            return Err(format!("{}: kind는 act|decree|rule", t.name));
        }
        let base_node = format!("KR:{}:{}:{}#{}", t.kind, t.law_id, t.ef_yd, t.article);
        let mut entry = json!({
            "name": t.name, "title": t.title, "law_name": t.law_name, "domain": t.domain,
            "law_id": t.law_id, "mst": t.mst, "ef_yd": t.ef_yd, "article": t.article,
            "source_file": format!("src/lawgokr/{}", t.file), "source_sha256": art.file_sha256,
            "block_sha256": block, "path": t.path, "table_index": t.table,
        });
        let outcome = source::locate(&art.body, &t.path).and_then(|(text, suffix)| {
            let tables = boxtable::extract(&text);
            let bt = tables
                .get(t.table)
                .ok_or_else(|| format!("{}번째 표 없음(표 {}개)", t.table, tables.len()))?;
            row::read_table(bt).map(|rows| (rows, suffix))
        });
        match outcome {
            Err(e) => {
                entry["read"] = json!(false);
                entry["error"] = json!(e);
            }
            Ok((rows, suffix)) => {
                let node = format!("{base_node}{suffix}");
                let (wf, cont, anch, mono) = (
                    check::wf(&rows),
                    check::cont(&rows),
                    check::anchors_ok(&rows),
                    check::rates_mono(&rows),
                );
                let header = lean::Header {
                    name: &t.name,
                    title: &t.title,
                    law_id: &t.law_id,
                    mst: &t.mst,
                    ef_yd: &t.ef_yd,
                    article: &t.article,
                    block_sha256: &block,
                    node: &node,
                    source_file: &format!("src/lawgokr/{}", t.file),
                    source_sha256: &art.file_sha256,
                };
                write(
                    &a.lean_dir.join("Tables").join(format!("{}.lean", t.name)),
                    &lean::table_file(&header, &rows),
                )?;
                modules.push(t.name.clone());
                let checks = [
                    ("wf", wf, "①②③ 덮음·겹치지 않음·한쪽 닫힘"),
                    ("cont", cont, "④ 경계에서 이어짐"),
                    ("anchors", anch, "세율 칸 기준 금액 = 줄 아래 경계"),
                ];
                for (k, ok, what) in checks {
                    if !ok {
                        let detail = if k == "cont" {
                            json!(check::cont_bad(&rows))
                        } else {
                            Value::Null
                        };
                        cands.push(
                            json!({"id": format!("t1:{}:{}", t.name, k), "kind": format!("table_{k}"), "what": what,
                                   "law": t.law_name, "node": node, "lean": format!("TaxCus.Tables.{}.{}_fails", t.name, k),
                                   "detail": detail, "quotes": rows.iter().map(|b| format!("{} │ {}", b.cond_text, b.rate_text)).collect::<Vec<_>>(),
                                   "method": "proof", "source_file": format!("src/lawgokr/{}", t.file), "reviewed": false})
                            .to_string(),
                        );
                    }
                }
                entry["read"] = json!(true);
                entry["node"] = json!(node);
                entry["rows"] = json!(rows);
                entry["checks"] = json!({"wf": wf, "cont": cont, "cont_bad": check::cont_bad(&rows), "anchors": anch, "rates_mono": mono});
                read_ok.insert(t.name.clone(), rows);
            }
        }
        results.push(entry);
    }

    let mut pair_out = Vec::new();
    let mut pair_json = Vec::new();
    for p in &spec.pairs {
        let (Some(ta), Some(tb)) = (read_ok.get(&p.a), read_ok.get(&p.b)) else {
            pair_json.push(json!({"a": p.a, "b": p.b, "k": p.k, "why": p.why, "read": false}));
            continue;
        };
        let bad = check::scaled_bad(p.k, ta, tb);
        if bad.is_some() {
            cands.push(
                json!({"id": format!("t1:pair:{}:{}", p.a, p.b), "kind": "table_scaled", "what": "⑤ 두 문서의 같은 표",
                       "law": format!("{} / {}", p.a, p.b), "lean": format!("TaxCus.Tables.Pairs.{}_{}_fails", p.a, p.b),
                       "detail": bad, "why": p.why, "method": "proof", "reviewed": false})
                .to_string(),
            );
        }
        pair_json.push(json!({"a": p.a, "b": p.b, "k": p.k, "why": p.why, "read": true, "scaled_eq": check::scaled_eq(p.k, ta, tb), "first_bad": bad}));
        pair_out.push((
            lean::PairOut {
                a: &p.a,
                b: &p.b,
                k: p.k,
                why: &p.why,
            },
            bad,
        ));
    }
    if !pair_out.is_empty() {
        write(
            &a.lean_dir.join("Tables").join("Pairs.lean"),
            &lean::pairs_file(&pair_out),
        )?;
        modules.push("Pairs".into());
    }
    let mut root = String::from("/- 생성: tools/taxcus/tables (손으로 고치지 않음) -/\n");
    for m in &modules {
        root.push_str(&format!("import TaxCus.Tables.{m}\n"));
    }
    write(&a.lean_dir.join("Tables.lean"), &root)?;
    let out =
        json!({"schema": "law-atlas-pro.taxcus.t1.v1", "tables": results, "pairs": pair_json});
    write(
        &a.json_out,
        &serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?,
    )?;
    let mut c = cands.join("\n");
    if !c.is_empty() {
        c.push('\n');
    }
    write(&a.cand_out, &c)?;
    let n_read = results.iter().filter(|r| r["read"] == json!(true)).count();
    println!(
        "tables={} read={} candidates={} pairs={}",
        results.len(),
        n_read,
        cands.len(),
        pair_json.len()
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("history") => run_history(&args[1..]),
        Some("mutate") => run_mutate(&args[1..]),
        _ => run(&args),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("taxcus-tables: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{kv, valid_ident};

    #[test]
    fn args_errors() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(kv(&s(&["--spec"])).is_err());
        assert!(kv(&s(&["spec", "x"])).is_err());
        assert_eq!(
            kv(&s(&["--a", "1"]))
                .unwrap()
                .get("--a")
                .map(String::as_str),
            Some("1")
        );
    }

    #[test]
    fn idents() {
        assert!(valid_ident("IncomeTax55"));
        assert!(valid_ident("Local_92"));
        assert!(!valid_ident("55Tax"));
        assert!(!valid_ident("소득세"));
        assert!(!valid_ident(""));
    }
}
