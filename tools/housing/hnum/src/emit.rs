//! Lean 파일(`Gen/Brackets*.lean`·`Gen/Ranges*.lean`)과 JSONL을 만든다.
//! 정리마다 Rust 거울(`bracket`)로 주장을 다시 확인하고, 다르면 오류로 끝낸다.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::{json, Value};

use crate::bracket::{hits, tiles_from, Analysis, Group, Status};
use crate::doc::article_label;
use crate::num::Cmp;
use crate::range::{Evidence, RStatus, RangeCheck};

/// Lean 파일 한 개의 줄 수 상한(넘으면 `Brackets2.lean`처럼 나눈다).
pub const MAX_LINES: usize = 2400;

#[derive(Debug, Default)]
pub struct Counts {
    pub a_status: BTreeMap<String, usize>,
    pub a_unit: BTreeMap<String, usize>,
    pub b_status: BTreeMap<String, usize>,
    pub candidates: usize,
}

#[derive(Debug, Default)]
pub struct Emitted {
    pub lean_files: Vec<(String, String)>,
    pub groups_jsonl: String,
    pub candidates_jsonl: String,
    pub counts: Counts,
}

const BRACKETS_BODY: &str = "`tools/housing/hnum`이 legalize-kr 본문(본칙, 부칙 제외)에서 기계로 뽑아 만든 파일이다. 손으로 고치지 말고 생성기를 다시 돌린다.

- `def g_N`: 같은 항의 이웃한 호(또는 같은 호 아래 목, 표의 한 열)가 모두 같은 단위의 수 조건으로 시작하는 묶음. 칸 조건은 원문 비교말 그대로다(「이내」는 `.le`로 읽는다).
- 모든 칸의 위가 막혀 있으면 생성기가 「그 밖」 칸 `[(.ge, e)]`(e = 가장 큰 위 끝)을 덧붙인다. 원문에 없는 칸이라 주석에 따로 적는다.
- `Cond.tilesFrom`은 칸 순서를 보므로 `def` 칸은 구간 아래 끝 순으로 늘어놓고, 원문 순서는 주석에 남긴다.
- 정리는 칸 목록의 성질(빈틈·겹침)만 말한다. 법적 결론이 아니라 원문 대조용 불일치 후보다.
- `tiles`: `Cond.tilesFrom s` 참. `gap`: 그 수를 담는 칸이 0개. `overlap`: 2칸 이상. `cumulative`: 모든 칸이 「N 이상」 하나뿐인 누적 목록(겹침은 설계).";

const RANGES_BODY: &str = "`tools/housing/hnum`이 만든 위임 범위 검사다. 위 법령의 「N단위 이내(이하)의 범위에서 대통령령(국토교통부령)으로 정하는 X」와, 같은 조·항을 인용하며 「…으로 정하는 X」를 되받는 아래 법령 항의 같은 단위 수를 견준다.

- `r_N_cap`: 위 법령의 상한, `r_N_low`: 아래 법령의 값(각각 원문 줄을 주석에 둔다).
- `r_N_within`: 아래 값이 상한 이하. `r_N_exceeds`: 상한을 넘음(불일치 후보, 사람 확인 전).
- 기계가 위임된 수라고 가리지 못한 값은 여기 넣지 않고 `results/housing/h1_groups.jsonl`에 `unclear`로만 남긴다.";

/// Lean 주석이 닫히거나 겹쳐 열리지 않게 `-/`·`/-`만 띄운다.
pub fn lean_safe(s: &str) -> String {
    s.replace("-/", "- /").replace("/-", "/ -")
}

/// 칸 하나의 Lean 글: `[(.ge, 100), (.lt, 1000)]`.
pub fn cond_lean(c: &[(Cmp, u64)]) -> String {
    let parts: Vec<String> = c
        .iter()
        .map(|(k, t)| format!("({}, {t})", k.lean()))
        .collect();
    format!("[{}]", parts.join(", "))
}

fn clip(s: &str) -> String {
    s.trim().chars().take(200).collect()
}

fn ev_json(e: &Evidence) -> Value {
    json!({ "file": e.rel, "line": e.line, "node_id": e.node_id, "text": clip(&e.text) })
}

fn place(g: &Group) -> String {
    let art = g
        .article
        .as_deref()
        .map(article_label)
        .unwrap_or_else(|| "(조 밖)".to_string());
    if g.para > 0 {
        format!("{} {art} 제{}항", g.title, g.para)
    } else {
        format!("{} {art}", g.title)
    }
}

/// 상태에 맞는 정리 (이름, Lean 줄). 못 읽은 묶음은 없음.
pub fn theorem_of(name: &str, a: &Analysis) -> Option<(String, String)> {
    let s = a.s;
    match &a.status {
        Status::Tiles => Some((
            format!("{name}_tiles"),
            format!("theorem {name}_tiles : Cond.tilesFrom {s} {name} = true := by decide\n"),
        )),
        Status::Gap(x) => Some((
            format!("{name}_gap"),
            format!("theorem {name}_gap : Cond.hits {name} {x} = 0 := by decide\n"),
        )),
        Status::Overlap(x, h) | Status::Cumulative(x, h) => Some((
            format!("{name}_overlap"),
            format!("theorem {name}_overlap : Cond.hits {name} {x} = {h} := by decide\n"),
        )),
        Status::NotTiles => Some((
            format!("{name}_not_tiles"),
            format!("theorem {name}_not_tiles : Cond.tilesFrom {s} {name} = false := by decide\n"),
        )),
        Status::Unparsed(_) => None,
    }
}

/// 정리 주장을 Rust 거울로 다시 본다.
pub fn verify(a: &Analysis) -> bool {
    match &a.status {
        Status::Tiles => tiles_from(a.s, &a.rows),
        Status::Gap(x) => hits(&a.rows, *x) == 0,
        Status::Overlap(x, h) | Status::Cumulative(x, h) => *h >= 2 && hits(&a.rows, *x) == *h,
        Status::NotTiles => !tiles_from(a.s, &a.rows),
        Status::Unparsed(_) => true,
    }
}

fn status_line(name: &str, a: &Analysis) -> String {
    match &a.status {
        Status::Tiles => format!(
            "tiles — {} 이상의 모든 수가 정확히 한 칸에 든다(`Cond.tilesFrom {} {name}`).",
            a.s, a.s
        ),
        Status::Gap(x) => {
            format!("gap@{x} — 이 수를 담는 칸이 없다. 불일치 후보(기계 검사, 사람 확인 전).")
        }
        Status::Overlap(x, h) => format!(
            "overlap@{x} — 이 수가 {h}칸에 함께 든다. 불일치 후보(기계 검사, 사람 확인 전)."
        ),
        Status::Cumulative(x, h) => format!(
            "cumulative — 모든 칸이 「N 이상」 하나뿐인 누적 목록이다. {x}에서 {h}칸이 겹치지만 설계로 보아 후보로 내지 않는다."
        ),
        Status::NotTiles => {
            "not_tiles — 비어 있는 칸이 있어 차례 나눔이 아니다. 불일치 후보(기계 검사, 사람 확인 전).".to_string()
        }
        Status::Unparsed(w) => format!("unparsed — {w}"),
    }
}

fn group_block(name: &str, g: &Group, a: &Analysis, thm: &str) -> String {
    let mut s = String::new();
    let first = g.rows.first().map(|r| r.line).unwrap_or(0);
    let _ = writeln!(
        s,
        "/-- {} — 이웃한 {} {}칸 (단위 {})",
        place(g),
        g.origin.label(),
        g.rows.len(),
        g.unit
    );
    let _ = writeln!(s, "@source file={} line={first} id={}", g.rel, g.node_id);
    let _ = writeln!(s, "원문 줄:");
    for r in &g.rows {
        for (k, piece) in r.raw.lines().enumerate() {
            let _ = writeln!(s, "- line {}: 「{}」", r.line + k, lean_safe(piece));
        }
    }
    let texts: Vec<String> = a.text_rows.iter().map(|c| cond_lean(c)).collect();
    let _ = writeln!(s, "읽은 칸(원문 순서): {}", texts.join(" / "));
    if a.order.iter().enumerate().any(|(i, &k)| i != k) {
        let ord: Vec<String> = a.order.iter().map(|k| (k + 1).to_string()).collect();
        let _ = writeln!(
            s,
            "칸 순서: `def`는 구간 아래 끝 순으로 늘어놓았다(원문 칸 번호 {}).",
            ord.join(",")
        );
    }
    if let Some(e) = a.sentinel {
        let _ = writeln!(
            s,
            "덧붙인 칸: 모든 칸의 위가 막혀 있어 생성기가 「그 밖」 칸 `[(.ge, {e})]`을 끝에 덧붙였다(원문에 없는 칸)."
        );
    }
    if a.scale_exp > 0 {
        let _ = writeln!(
            s,
            "배율: 원문 수에 10^{}을 곱해 자연수로 옮겼다.",
            a.scale_exp
        );
    }
    let _ = writeln!(s, "상태: {}", status_line(name, a));
    s.push_str("-/\n");
    let rows: Vec<String> = a.rows.iter().map(|c| cond_lean(c)).collect();
    let _ = writeln!(
        s,
        "def {name} : List Cond :=\n  [ {} ]\n",
        rows.join(",\n    ")
    );
    s.push_str(thm);
    s.push('\n');
    s
}

fn range_block(name: &str, r: &RangeCheck, v: u64, ev: &Evidence, thm: &str) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "/-- 위임 상한(위 법령): 「{}」 — 단위 {}, 배율 10^{}",
        lean_safe(&r.phrase),
        r.unit,
        r.scale_exp
    );
    let _ = writeln!(
        s,
        "@source file={} line={} id={}",
        r.cap_ev.rel, r.cap_ev.line, r.cap_ev.node_id
    );
    let _ = writeln!(s, "원문 줄: 「{}」", lean_safe(&r.cap_ev.text));
    s.push_str("-/\n");
    let _ = writeln!(s, "def {name}_cap : Nat := {}\n", r.cap_scaled);
    let shown = r.value.map(|d| d.show()).unwrap_or_default();
    let noun = r.noun.as_deref().unwrap_or("");
    let _ = writeln!(
        s,
        "/-- 아래 법령의 값: {shown}{} — 「{}으로 정하는 {noun}」을 되받는 항(기계 판정)",
        r.unit, r.delegate
    );
    let _ = writeln!(
        s,
        "@source file={} line={} id={}",
        ev.rel, ev.line, ev.node_id
    );
    let _ = writeln!(s, "원문 줄: 「{}」", lean_safe(&ev.text));
    s.push_str("-/\n");
    let _ = writeln!(s, "def {name}_low : Nat := {v}\n");
    if r.status == RStatus::Within {
        let _ = writeln!(s, "/-- 아래 값이 위임 상한 안에 있다(기계 검사). -/");
        let _ = writeln!(s, "theorem {thm} : {name}_low ≤ {name}_cap := by decide\n");
    } else {
        let _ = writeln!(
            s,
            "/-- 아래 값이 위임 상한을 넘는다. 불일치 후보(기계 검사, 사람 확인 전). -/"
        );
        let _ = writeln!(s, "theorem {thm} : {name}_cap < {name}_low := by decide\n");
    }
    s
}

fn header(title: &str, body: &str) -> String {
    format!(
        "import Housing.Core.Bracket\n\n/-!\n# {title}\n\n{body}\n-/\n\nnamespace Housing.Gen\n\nopen Housing\n\n"
    )
}

/// 줄 수 상한에 맞춰 파일로 나눈다. (파일들, 블록마다 들어간 파일 번호).
fn pack(prefix: &str, head: &str, blocks: &[String]) -> (Vec<(String, String)>, Vec<usize>) {
    let head_lines = head.lines().count();
    let mut files: Vec<String> = Vec::new();
    let mut cur = head.to_string();
    let mut lines = head_lines;
    let mut idx = Vec::with_capacity(blocks.len());
    for b in blocks {
        let n = b.lines().count();
        if lines + n + 1 > MAX_LINES && lines > head_lines {
            cur.push_str("end Housing.Gen\n");
            files.push(std::mem::replace(&mut cur, head.to_string()));
            lines = head_lines;
        }
        cur.push_str(b);
        lines += n;
        idx.push(files.len());
    }
    cur.push_str("end Housing.Gen\n");
    files.push(cur);
    let named = files
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            let n = if i == 0 {
                format!("{prefix}.lean")
            } else {
                format!("{prefix}{}.lean", i + 1)
            };
            (n, c)
        })
        .collect();
    (named, idx)
}

fn jline(v: &Value) -> Result<String, String> {
    serde_json::to_string(v)
        .map(|s| s + "\n")
        .map_err(|e| format!("JSON을 만들지 못했다: {e}"))
}

fn bump(m: &mut BTreeMap<String, usize>, k: &str) {
    *m.entry(k.to_string()).or_insert(0) += 1;
}

fn file_of(files: &[(String, String)], idx: &[usize], block: usize) -> Option<String> {
    idx.get(block)
        .and_then(|k| files.get(*k))
        .map(|(n, _)| format!("Housing/Gen/{n}"))
}

/// 모든 결과를 Lean·JSONL 글로 만든다.
pub fn emit_all(groups: &[(Group, Analysis)], ranges: &[RangeCheck]) -> Result<Emitted, String> {
    let mut em = Emitted::default();

    // A: 구간 묶음.
    let mut blocks = Vec::new();
    let mut block_of: Vec<Option<(usize, String)>> = Vec::new();
    for (i, (g, a)) in groups.iter().enumerate() {
        let name = format!("g_{}", i + 1);
        if !verify(a) {
            return Err(format!(
                "{name}({}:{}): Rust 거울 검사가 정리 주장과 다르다",
                g.rel,
                g.rows.first().map(|r| r.line).unwrap_or(0)
            ));
        }
        match theorem_of(&name, a) {
            Some((thm_name, thm)) => {
                block_of.push(Some((blocks.len(), thm_name)));
                blocks.push(group_block(&name, g, a, &thm));
            }
            None => block_of.push(None),
        }
    }
    let (bfiles, bidx) = pack(
        "Brackets",
        &header("생성: 법령 본문의 수 문턱 묶음 (hnum)", BRACKETS_BODY),
        &blocks,
    );
    for (i, (g, a)) in groups.iter().enumerate() {
        let name = format!("g_{}", i + 1);
        let first = g.rows.first().map(|r| r.line).unwrap_or(0);
        let (lean, lean_file, theorem) = match block_of.get(i).cloned().flatten() {
            Some((b, thm)) => (
                Some(format!("Housing.Gen.{name}")),
                file_of(&bfiles, &bidx, b),
                Some(format!("Housing.Gen.{thm}")),
            ),
            None => (None, None, None),
        };
        let why = match &a.status {
            Status::Unparsed(w) => Some(w.clone()),
            _ => None,
        };
        let reordered = a.order.iter().enumerate().any(|(i, &k)| i != k);
        let rows_json: Vec<Value> = g
            .rows
            .iter()
            .map(|r| {
                let conds: Vec<Value> = r
                    .bounds
                    .iter()
                    .map(|b| {
                        json!({
                            "word": b.word,
                            "cmp": b.cmp.code(),
                            "written": format!("{}{}", b.value.show(), b.unit),
                            "value": b.value.scaled(a.scale_exp),
                        })
                    })
                    .collect();
                json!({ "line": r.line, "cell": r.cell, "conds": conds })
            })
            .collect();
        let scale = 10u64.checked_pow(a.scale_exp);
        let rec = json!({
            "id": name,
            "kind": "A",
            "status": a.status.name(),
            "at": a.status.at(),
            "hits": a.status.hit_count(),
            "why": why,
            "unit": g.unit,
            "scale": scale,
            "s": a.s,
            "sentinel": a.sentinel,
            "reordered": reordered,
            "origin": g.origin.label(),
            "place": place(g),
            "rows": rows_json,
            "source": { "file": g.rel, "line": first, "node_id": g.node_id },
            "lean": lean,
            "lean_file": lean_file,
            "theorem": theorem,
        });
        em.groups_jsonl.push_str(&jline(&rec)?);
        bump(&mut em.counts.a_status, a.status.name());
        bump(&mut em.counts.a_unit, g.unit);
        if a.status.is_candidate() {
            let summary = match &a.status {
                Status::Gap(x) => format!(
                    "{} 이웃한 {} {}칸을 원문 비교말대로 읽으면 {x}(배율 10^{} 반영, 단위 {})를 담는 칸이 없다",
                    place(g), g.origin.label(), g.rows.len(), a.scale_exp, g.unit
                ),
                Status::Overlap(x, h) => format!(
                    "{} 이웃한 {} {}칸을 원문 비교말대로 읽으면 {x}(배율 10^{} 반영, 단위 {})가 {h}칸에 함께 든다",
                    place(g), g.origin.label(), g.rows.len(), a.scale_exp, g.unit
                ),
                _ => format!(
                    "{} 이웃한 {} {}칸 가운데 조건을 만족하는 수가 없는 칸이 있다",
                    place(g), g.origin.label(), g.rows.len()
                ),
            };
            let evidence: Vec<Value> = g
                .rows
                .iter()
                .flat_map(|r| {
                    r.raw.lines().enumerate().map(move |(k, piece)| {
                        json!({ "file": g.rel, "line": r.line + k, "node_id": g.node_id, "text": clip(piece) })
                    })
                })
                .collect();
            let c = json!({
                "id": name,
                "kind": "A",
                "status": a.status.name(),
                "at": a.status.at(),
                "hits": a.status.hit_count(),
                "unit": g.unit,
                "scale": scale,
                "summary": summary,
                "evidence": evidence,
                "lean": rec.get("lean"),
                "theorem": rec.get("theorem"),
                "method": "기계 검사",
                "human_checked": false,
            });
            em.candidates_jsonl.push_str(&jline(&c)?);
            em.counts.candidates += 1;
        }
    }

    // B: 위임 범위.
    let mut rblocks = Vec::new();
    let mut rmeta: Vec<(String, Option<(usize, String)>)> = Vec::new();
    let (mut k_check, mut k_other) = (0usize, 0usize);
    for r in ranges {
        if r.status.is_check() {
            k_check += 1;
            let name = format!("r_{k_check}");
            let (Some(v), Some(ev)) = (r.value_scaled, r.value_ev.as_ref()) else {
                return Err(format!(
                    "{name}: 검사에 아래 값이 없다({}:{})",
                    r.cap_ev.rel, r.cap_ev.line
                ));
            };
            let ok = match r.status {
                RStatus::Within => v <= r.cap_scaled,
                _ => r.cap_scaled < v,
            };
            if !ok {
                return Err(format!(
                    "{name}: 비교 주장이 값과 다르다({}:{})",
                    r.cap_ev.rel, r.cap_ev.line
                ));
            }
            let thm = if r.status == RStatus::Within {
                format!("{name}_within")
            } else {
                format!("{name}_exceeds")
            };
            rmeta.push((name.clone(), Some((rblocks.len(), thm.clone()))));
            rblocks.push(range_block(&name, r, v, ev, &thm));
        } else {
            k_other += 1;
            rmeta.push((format!("b_{k_other}"), None));
        }
    }
    let (rfiles, ridx) = pack(
        "Ranges",
        &header("생성: 위임 범위 검사 (hnum)", RANGES_BODY),
        &rblocks,
    );
    for (r, (id, meta)) in ranges.iter().zip(rmeta.iter()) {
        let (lean, lean_file, theorem) = match meta {
            Some((b, thm)) => (
                Some(format!("Housing.Gen.{id}_low")),
                file_of(&rfiles, &ridx, *b),
                Some(format!("Housing.Gen.{thm}")),
            ),
            None => (None, None, None),
        };
        let rec = json!({
            "id": id,
            "kind": "B",
            "status": r.status.name(),
            "why": r.why,
            "unit": r.unit,
            "scale": 10u64.checked_pow(r.scale_exp),
            "cap_written": format!("{}{}", r.cap.show(), r.unit),
            "cap": r.cap_scaled,
            "value_written": r.value.map(|d| format!("{}{}", d.show(), r.unit)),
            "value": r.value_scaled,
            "delegate": r.delegate,
            "noun": r.noun,
            "phrase": r.phrase,
            "cap_source": ev_json(&r.cap_ev),
            "value_source": r.value_ev.as_ref().map(ev_json),
            "lean": lean,
            "lean_file": lean_file,
            "theorem": theorem,
        });
        em.groups_jsonl.push_str(&jline(&rec)?);
        bump(&mut em.counts.b_status, r.status.name());
        if r.status == RStatus::Exceeds {
            let mut evidence = vec![ev_json(&r.cap_ev)];
            if let Some(e) = &r.value_ev {
                evidence.push(ev_json(e));
            }
            let c = json!({
                "id": id,
                "kind": "B",
                "status": "exceeds",
                "unit": r.unit,
                "summary": format!(
                    "위 법령은 「{}」 {}으로 정하게 했는데, 그 조를 인용하는 아래 법령 항에 {}이 있다",
                    r.phrase, r.delegate,
                    r.value.map(|d| format!("{}{}", d.show(), r.unit)).unwrap_or_default()
                ),
                "evidence": evidence,
                "lean": rec.get("lean"),
                "theorem": rec.get("theorem"),
                "method": "기계 검사",
                "human_checked": false,
            });
            em.candidates_jsonl.push_str(&jline(&c)?);
            em.counts.candidates += 1;
        }
    }
    em.lean_files = bfiles.into_iter().chain(rfiles).collect();
    Ok(em)
}
