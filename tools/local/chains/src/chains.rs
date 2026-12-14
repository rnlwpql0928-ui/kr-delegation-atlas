//! `chains`: 위임 조 응답(`articles/*.json`) → 사슬 CSV와 요약 JSON.

use crate::article::{ArticleNo, leading_marker, paragraph_of, parse_article_label};
use crate::csvio;
use crate::envelope::tool_payload;
use crate::judge::judge;
use crate::plan::{
    LIST_ROOT, ListState, RESULT_DELEGATED, article_path, info_path, list_state, safe_law_name,
};
use crate::store::Store;
use crate::{first_chars, sha256_hex};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const HEADER: [&str; 22] = [
    "chain_id",
    "domain",
    "law_name",
    "law_id",
    "ef_yd",
    "law_kind",
    "article",
    "upper_article_id",
    "upper_node_id",
    "node_note",
    "wording",
    "class",
    "range_op",
    "range_lo",
    "range_hi",
    "range_unit",
    "range_text",
    "local_kind",
    "linked_count",
    "linked_lg_estimate",
    "source_path",
    "source_sha256",
];

/// `get_law_info`에서 읽은 법령 정보.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LawInfo {
    pub law_id: String,
    pub ef_yd: String,
    pub law_kind: String,
    pub notes: Vec<String>,
}

impl LawInfo {
    fn missing() -> Self {
        LawInfo {
            notes: vec!["info_missing".to_string()],
            ..LawInfo::default()
        }
    }

    /// `KR:<kind>:<id>:<ef_yd>#<조키>` — 셋이 다 있을 때만.
    pub fn article_id(&self, key: &str) -> Option<String> {
        if self.law_id.is_empty() || self.ef_yd.is_empty() || self.law_kind.is_empty() {
            return None;
        }
        Some(format!(
            "KR:{}:{}:{}#{key}",
            self.law_kind, self.law_id, self.ef_yd
        ))
    }
}

/// 법종구분 → act/decree/rule.
pub fn law_kind_of(raw: &str) -> Option<&'static str> {
    let r = raw.trim();
    if r == "법률" {
        Some("act")
    } else if r == "대통령령" {
        Some("decree")
    } else if r == "총리령" || r.ends_with("부령") {
        Some("rule")
    } else {
        None
    }
}

fn scalar_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn find_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m
            .get(key)
            .or_else(|| m.values().find_map(|x| find_key(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find_key(x, key)),
        _ => None,
    }
}

/// `get_law_info` 결과 → 법령 정보. 칸 이름은 도구 설명(법령ID·법종구분·현행_시행본)을 따랐고
/// 아직 실제 응답으로 확인하지 못했다. 맨 위에 없으면 안쪽까지 찾고, 못 찾은 칸은 `notes`에 적는다.
pub fn parse_info(v: &Value) -> LawInfo {
    let mut info = LawInfo::default();
    match v
        .get("법령ID")
        .or_else(|| find_key(v, "법령ID"))
        .and_then(scalar_text)
    {
        Some(s) if !s.is_empty() && s.len() <= 6 && s.chars().all(|c| c.is_ascii_digit()) => {
            info.law_id = format!("{s:0>6}");
        }
        Some(s) => info.notes.push(format!("info_bad_law_id:{s}")),
        None => info.notes.push("info_field_missing:법령ID".to_string()),
    }
    match v
        .get("법종구분")
        .or_else(|| find_key(v, "법종구분"))
        .and_then(scalar_text)
    {
        Some(raw) => match law_kind_of(&raw) {
            Some(k) => info.law_kind = k.to_string(),
            None => info.notes.push(format!("info_unknown_law_kind:{raw}")),
        },
        None => info.notes.push("info_field_missing:법종구분".to_string()),
    }
    let current = match v.get("현행_시행본") {
        Some(Value::Array(a)) => a.first(),
        other => other,
    };
    match current
        .and_then(|c| c.get("시행일자"))
        .and_then(scalar_text)
    {
        Some(s) => {
            let d: String = s.chars().filter(char::is_ascii_digit).collect();
            if d.len() == 8 {
                info.ef_yd = d;
            } else {
                info.notes.push(format!("info_bad_ef_yd:{s}"));
            }
        }
        None => info
            .notes
            .push("info_field_missing:현행_시행본.시행일자".to_string()),
    }
    info
}

struct Wording {
    text: String,
    count: Option<u64>,
}

fn wordings(v: &Value) -> Result<Vec<Wording>, String> {
    let arr = v
        .get("위임_문구")
        .and_then(Value::as_array)
        .ok_or("no_wording_array")?;
    let mut out = Vec::new();
    for w in arr {
        match w {
            Value::String(s) => out.push(Wording {
                text: s.clone(),
                count: None,
            }),
            Value::Object(_) => {
                let text = w
                    .get("문구")
                    .and_then(Value::as_str)
                    .ok_or("wording_without_text")?;
                out.push(Wording {
                    text: text.to_string(),
                    count: w.get("조례_수").and_then(Value::as_u64),
                });
            }
            _ => return Err("bad_wording_item".to_string()),
        }
    }
    Ok(out)
}

/// 연결 조례 이름 첫 낱말(지자체 이름)의 서로 다른 수.
fn lg_estimate(v: &Value) -> Option<usize> {
    let arr = v.get("조례").and_then(Value::as_array)?;
    let set: BTreeSet<&str> = arr
        .iter()
        .filter_map(|o| o.get("자치법규명").and_then(Value::as_str))
        .filter_map(|n| n.split_whitespace().next())
        .collect();
    Some(set.len())
}

fn name_hash8(name: &str) -> String {
    first_chars(&sha256_hex(name.as_bytes()), 8)
}

fn bump(m: &mut BTreeMap<String, u64>, k: &str) {
    *m.entry(k.to_string()).or_insert(0) += 1;
}

#[derive(Default)]
struct LawTally {
    domain: String,
    listed: usize,
    read: usize,
    chains: u64,
    linked: u64,
}

/// 결과.
pub struct ChainsOutput {
    pub csv: String,
    pub summary: Value,
    pub rows: usize,
}

fn load_info(store: &dyn Store, name: &str, skipped: &mut Vec<Value>) -> Result<LawInfo, String> {
    let rel = info_path(name);
    let Some(bytes) = store.read(&rel)? else {
        return Ok(LawInfo::missing());
    };
    match tool_payload(&bytes) {
        Ok(v) => Ok(parse_info(&v)),
        Err(e) => {
            skipped.push(json!({"path": rel, "reason": e}));
            Ok(LawInfo::missing())
        }
    }
}

fn needs_review(note: &str) -> bool {
    note.starts_with("review:")
        || note == "unreadable_marker"
        || note == "bounds_in_items"
        || note.starts_with("subitem_without_paragraph:")
}

/// 사슬 CSV와 요약을 만든다. 같은 입력이면 같은 바이트(법령 이름 순 → 조 번호 순 → 문구 순).
pub fn build_chains(
    store: &dyn Store,
    domains: &BTreeMap<String, String>,
) -> Result<ChainsOutput, String> {
    let header: Vec<String> = HEADER.iter().map(|s| (*s).to_string()).collect();
    let mut csv = csvio::line(&header);
    let mut by_domain: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_class: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_op: BTreeMap<String, u64> = BTreeMap::new();
    let mut laws: BTreeMap<String, LawTally> = BTreeMap::new();
    let mut no_deleg: Vec<Value> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    let mut missing_articles: Vec<String> = Vec::new();
    let mut info_missing: Vec<String> = Vec::new();
    let mut review: Vec<Value> = Vec::new();
    let mut linked_total: u64 = 0;
    let mut rows = 0usize;

    for name in store.list_dirs(LIST_ROOT)? {
        let list_rel = format!("{LIST_ROOT}/{name}/list.json");
        if !safe_law_name(&name) {
            skipped.push(json!({"path": list_rel, "reason": "unsafe_law_name"}));
            continue;
        }
        let Some(bytes) = store.read(&list_rel)? else {
            skipped.push(json!({"path": list_rel, "reason": "list_missing"}));
            continue;
        };
        let state = match tool_payload(&bytes).and_then(|v| list_state(&v)) {
            Ok(s) => s,
            Err(e) => {
                skipped.push(json!({"path": list_rel, "reason": e}));
                continue;
            }
        };
        let labels = match state {
            ListState::NotDelegated(r) => {
                no_deleg.push(json!({"law_name": name, "result": r}));
                continue;
            }
            ListState::Delegated(l) => l,
        };
        let domain = domains
            .get(&name)
            .cloned()
            .unwrap_or_else(|| "unknown".to_string());
        let info = load_info(store, &name, &mut skipped)?;
        if info.notes.iter().any(|n| n == "info_missing") {
            info_missing.push(name.clone());
        }
        let mut arts: BTreeMap<ArticleNo, String> = BTreeMap::new();
        for l in &labels {
            match parse_article_label(l) {
                Some(a) => {
                    arts.entry(a).or_insert_with(|| l.clone());
                }
                None => skipped
                    .push(json!({"path": list_rel, "reason": format!("bad_article_label:{l}")})),
            }
        }
        let tally = laws.entry(name.clone()).or_default();
        tally.domain = domain.clone();
        tally.listed = arts.len();
        let prefix = if info.law_id.is_empty() {
            name_hash8(&name)
        } else {
            info.law_id.clone()
        };
        for (a, list_label) in arts {
            let akey = a.key();
            let rel = article_path(&name, &akey);
            let Some(abytes) = store.read(&rel)? else {
                missing_articles.push(rel);
                continue;
            };
            let v = match tool_payload(&abytes) {
                Ok(v) => v,
                Err(e) => {
                    skipped.push(json!({"path": rel, "reason": e}));
                    continue;
                }
            };
            let result = v.get("결과").and_then(Value::as_str);
            if let Some(r) = result.filter(|r| *r != RESULT_DELEGATED) {
                skipped.push(json!({"path": rel, "reason": format!("article_result:{r}")}));
                continue;
            }
            let ws = match wordings(&v) {
                Ok(w) => w,
                Err(e) => {
                    skipped.push(json!({"path": rel, "reason": e}));
                    continue;
                }
            };
            let label = v
                .get("조")
                .and_then(Value::as_str)
                .map_or(list_label, str::to_string);
            let lg = lg_estimate(&v).map(|n| n.to_string()).unwrap_or_default();
            let sha = sha256_hex(&abytes);
            let art_id = info.article_id(&akey);
            tally.read += 1;
            for (i, w) in ws.iter().enumerate() {
                let para = paragraph_of(&leading_marker(&w.text));
                let j = judge(&w.text);
                let mut notes: Vec<String> = Vec::new();
                if let Err(n) = &para {
                    notes.push(n.clone());
                }
                notes.extend(info.notes.iter().cloned());
                notes.extend(j.notes.iter().cloned());
                let node_id = match (&art_id, &para) {
                    (Some(a), Ok(p)) => format!("{a}-{p}"),
                    _ => String::new(),
                };
                let chain_id = format!("{prefix}_{akey}_{}", i + 1);
                let (op, lo, hi, unit, rtext) = match &j.range {
                    Some(r) => (
                        r.op.as_str().to_string(),
                        r.lo.clone(),
                        r.hi.clone(),
                        r.unit.clone(),
                        r.text.clone(),
                    ),
                    None => Default::default(),
                };
                let note = notes.join(";");
                if notes.iter().any(|n| needs_review(n)) {
                    review.push(json!({
                        "chain_id": chain_id,
                        "node_note": note,
                        "wording_head": first_chars(&w.text, 60),
                    }));
                }
                bump(&mut by_domain, &domain);
                bump(&mut by_class, j.class.as_str());
                bump(&mut by_op, if op.is_empty() { "none" } else { &op });
                let count = w.count.unwrap_or(0);
                linked_total += count;
                tally.linked += count;
                tally.chains += 1;
                rows += 1;
                let fields = vec![
                    chain_id,
                    domain.clone(),
                    name.clone(),
                    info.law_id.clone(),
                    info.ef_yd.clone(),
                    info.law_kind.clone(),
                    label.clone(),
                    art_id.clone().unwrap_or_default(),
                    node_id,
                    note,
                    w.text.clone(),
                    j.class.as_str().to_string(),
                    op,
                    lo,
                    hi,
                    unit,
                    rtext,
                    j.local_kind.as_str().to_string(),
                    w.count.map(|n| n.to_string()).unwrap_or_default(),
                    lg.clone(),
                    rel.clone(),
                    sha.clone(),
                ];
                csv.push_str(&csvio::line(&fields));
            }
        }
    }
    let laws_json: BTreeMap<String, Value> = laws
        .into_iter()
        .map(|(k, t)| {
            let v = json!({
                "domain": t.domain,
                "delegated_articles_listed": t.listed,
                "article_files_read": t.read,
                "chains": t.chains,
                "linked_count_sum": t.linked,
            });
            (k, v)
        })
        .collect();
    let summary = json!({
        "schema": "lawpro-chains.summary.v1",
        "chains": rows,
        "by_domain": by_domain,
        "by_class": by_class,
        "by_range_op": by_op,
        "laws": laws_json,
        "linked_count_total": linked_total,
        "no_delegation_laws": no_deleg,
        "skipped_files": skipped,
        "missing_article_files": missing_articles,
        "info_missing_laws": info_missing,
        "review_chains": review,
    });
    Ok(ChainsOutput { csv, summary, rows })
}
