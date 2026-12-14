//! `plan-ordin`: 고른 class의 사슬에 걸린 자치법규 일련번호 → 본문(`ordinInfoR.do`) 일감.

use crate::csvio;
use crate::envelope::tool_payload;
use crate::judge::Class;
use crate::store::Store;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// 「numeric_range,other」→ class 목록.
pub fn parse_classes(s: &str) -> Result<Vec<Class>, String> {
    let mut out = Vec::new();
    for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let c = Class::parse(part).ok_or_else(|| format!("unknown class {part}"))?;
        if !out.contains(&c) {
            out.push(c);
        }
    }
    if out.is_empty() {
        return Err("no class given".to_string());
    }
    Ok(out)
}

#[derive(Serialize)]
struct OrdinJob<'a> {
    key: &'a str,
    job: &'a str,
    source: &'a str,
    method: &'a str,
    url: &'a str,
    form: &'a str,
    expect: &'a str,
    path: &'a str,
}

pub fn ordin_path(seq: &str) -> String {
    format!("ordin_seq/{seq}/body.html")
}

/// 일감 한 줄.
pub fn ordin_job(seq: &str, class: Class) -> Result<String, String> {
    let key = format!("lsw:ordinInfoR:{seq}");
    let job = format!("l3_ordin:{}", class.as_str());
    let form = format!("ordinSeq={seq}");
    let path = ordin_path(seq);
    let j = OrdinJob {
        key: &key,
        job: &job,
        source: "lsw",
        method: "POST",
        url: "https://www.law.go.kr/LSW/ordinInfoR.do",
        form: &form,
        expect: "ordinId",
        path: &path,
    };
    serde_json::to_string(&j).map_err(|e| format!("serialize: {e}"))
}

/// 결과.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OrdinPlan {
    /// 차례대로(numeric_range → other → matter, linked_count 큰 순, 일련번호 순).
    pub lines: Vec<String>,
    pub by_class: BTreeMap<String, u64>,
    pub already_have: usize,
    pub unique_seqs: usize,
    pub chains_used: usize,
    pub problems: Vec<(String, String)>,
}

impl OrdinPlan {
    pub fn jsonl(&self) -> String {
        let mut out = String::new();
        for l in &self.lines {
            out.push_str(l);
            out.push('\n');
        }
        out
    }

    pub fn summary_json(&self) -> Value {
        let problems: Vec<Value> = self
            .problems
            .iter()
            .map(|(p, r)| json!({"path": p, "reason": r}))
            .collect();
        json!({
            "remaining_jobs": self.lines.len(),
            "by_class": self.by_class,
            "already_have": self.already_have,
            "unique_seqs": self.unique_seqs,
            "chains_used": self.chains_used,
            "problems": problems,
        })
    }
}

fn load_seqs(
    store: &dyn Store,
    rel: &str,
    problems: &mut Vec<(String, String)>,
) -> Result<Vec<u64>, String> {
    let Some(bytes) = store.read(rel)? else {
        problems.push((rel.to_string(), "source_missing".to_string()));
        return Ok(Vec::new());
    };
    let v = match tool_payload(&bytes) {
        Ok(v) => v,
        Err(e) => {
            problems.push((rel.to_string(), e));
            return Ok(Vec::new());
        }
    };
    let empty: Vec<Value> = Vec::new();
    let list = v.get("조례").and_then(Value::as_array).unwrap_or(&empty);
    let mut out = Vec::new();
    for o in list {
        let raw = match o.get("자치법규일련번호") {
            Some(Value::String(s)) => s.trim().to_string(),
            Some(Value::Number(n)) => n.to_string(),
            _ => {
                problems.push((rel.to_string(), "ordinance_without_seq".to_string()));
                continue;
            }
        };
        match raw.parse::<u64>() {
            Ok(n) if raw.chars().all(|c| c.is_ascii_digit()) => out.push(n),
            _ => problems.push((rel.to_string(), format!("bad_seq:{raw}"))),
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

struct Pick {
    class: Class,
    linked: u64,
    chain: String,
    source: String,
}

/// 사슬 CSV → 자치법규 본문 일감. 겹친 일련번호는 먼저(높은 차례) 나온 것 하나만.
pub fn plan_ordin(
    store: &dyn Store,
    chains_csv: &str,
    classes: &[Class],
) -> Result<OrdinPlan, String> {
    let rows = csvio::parse(chains_csv)?;
    let (head, body) = rows.split_first().ok_or("chains csv is empty")?;
    let col = |name: &str| {
        head.iter()
            .position(|h| h == name)
            .ok_or_else(|| format!("chains csv has no column {name}"))
    };
    let (ci, cc, cl, cs) = (
        col("chain_id")?,
        col("class")?,
        col("linked_count")?,
        col("source_path")?,
    );
    let mut picks = Vec::new();
    for (n, r) in body.iter().enumerate() {
        let line_no = n + 2;
        if r.len() != head.len() {
            return Err(format!(
                "chains csv line {line_no} has {} fields, header has {}",
                r.len(),
                head.len()
            ));
        }
        let class = Class::parse(&r[cc])
            .ok_or_else(|| format!("chains csv line {line_no}: bad class {}", r[cc]))?;
        if !classes.contains(&class) {
            continue;
        }
        let linked = if r[cl].is_empty() {
            0
        } else {
            r[cl]
                .parse::<u64>()
                .map_err(|e| format!("chains csv line {line_no}: linked_count {e}"))?
        };
        picks.push(Pick {
            class,
            linked,
            chain: r[ci].clone(),
            source: r[cs].clone(),
        });
    }
    picks.sort_by(|a, b| {
        a.class
            .cmp(&b.class)
            .then(b.linked.cmp(&a.linked))
            .then(a.chain.cmp(&b.chain))
    });
    let mut plan = OrdinPlan {
        chains_used: picks.len(),
        ..OrdinPlan::default()
    };
    let mut cache: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    let mut seen: BTreeSet<u64> = BTreeSet::new();
    for p in &picks {
        let seqs = match cache.get(&p.source) {
            Some(s) => s.clone(),
            None => {
                let s = load_seqs(store, &p.source, &mut plan.problems)?;
                cache.insert(p.source.clone(), s.clone());
                s
            }
        };
        for seq in seqs {
            if !seen.insert(seq) {
                continue;
            }
            let seq_text = seq.to_string();
            if store.exists(&ordin_path(&seq_text)) {
                plan.already_have += 1;
                continue;
            }
            plan.lines.push(ordin_job(&seq_text, p.class)?);
            *plan
                .by_class
                .entry(p.class.as_str().to_string())
                .or_insert(0) += 1;
        }
    }
    plan.unique_seqs = seen.len();
    Ok(plan)
}
