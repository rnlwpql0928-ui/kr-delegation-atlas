//! `plan`: 위임 목록(`delegation/by_name/*/list.json`) → 위임 조·법령 정보 일감.

use crate::article::{ArticleNo, parse_article_label};
use crate::envelope::tool_payload;
use crate::store::Store;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const LIST_ROOT: &str = "delegation/by_name";
pub const RESULT_DELEGATED: &str = "조례 위임 있음";

/// 목록 응답의 뜻.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListState {
    /// 위임 조 표지들(「제9조(…)」).
    Delegated(Vec<String>),
    /// 위임 없음·조 없음(받은 `결과` 글).
    NotDelegated(String),
}

/// 봉투를 벗긴 목록 응답을 읽는다. 모르는 꼴이면 이유.
pub fn list_state(v: &Value) -> Result<ListState, String> {
    let result = v
        .get("결과")
        .and_then(Value::as_str)
        .ok_or("no_result_field")?;
    match result {
        RESULT_DELEGATED => {
            let arts = v
                .get("조례_위임_조")
                .and_then(Value::as_array)
                .ok_or("no_article_array")?;
            let mut labels = Vec::new();
            for a in arts {
                let l = a
                    .get("조")
                    .and_then(Value::as_str)
                    .ok_or("article_without_label")?;
                labels.push(l.to_string());
            }
            if labels.is_empty() {
                Ok(ListState::NotDelegated("조 없음".to_string()))
            } else {
                Ok(ListState::Delegated(labels))
            }
        }
        "조례 위임 없음" | "조 없음" => Ok(ListState::NotDelegated(result.to_string())),
        other => Err(format!("unknown_result:{other}")),
    }
}

/// 경로 조각으로 써도 되는 법령 이름인가.
pub fn safe_law_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !name.chars().any(char::is_control)
}

pub fn article_path(law: &str, key: &str) -> String {
    format!("{LIST_ROOT}/{law}/articles/{key}.json")
}

pub fn info_path(law: &str) -> String {
    format!("info/by_name/{law}.json")
}

#[derive(Serialize)]
struct DelegArgs<'a> {
    law_name: &'a str,
    no: &'a str,
}

#[derive(Serialize)]
struct DelegJob<'a> {
    key: &'a str,
    job: &'a str,
    source: &'a str,
    tool: &'a str,
    arguments: DelegArgs<'a>,
    path: &'a str,
}

#[derive(Serialize)]
struct InfoArgs<'a> {
    law_name: &'a str,
}

#[derive(Serialize)]
struct InfoJob<'a> {
    key: &'a str,
    job: &'a str,
    source: &'a str,
    tool: &'a str,
    arguments: InfoArgs<'a>,
    path: &'a str,
}

/// 계획한 일감 하나: 열쇠, 경로, JSON 줄.
pub type PlannedJob = (String, String, String);

/// 위임 조 일감 한 줄.
pub fn article_job(law: &str, no: &ArticleNo) -> Result<PlannedJob, String> {
    let n = no.no();
    let key = format!("mcp:get_delegated_ordinances:law_name={law}:no={n}");
    let path = article_path(law, &no.key());
    let job = DelegJob {
        key: &key,
        job: "l2_deleg_article",
        source: "lawmcp",
        tool: "get_delegated_ordinances",
        arguments: DelegArgs {
            law_name: law,
            no: &n,
        },
        path: &path,
    };
    let line = serde_json::to_string(&job).map_err(|e| format!("serialize: {e}"))?;
    Ok((key, path, line))
}

/// 법령 정보 일감 한 줄.
pub fn info_job(law: &str) -> Result<PlannedJob, String> {
    let key = format!("mcp:get_law_info:law_name={law}");
    let path = info_path(law);
    let job = InfoJob {
        key: &key,
        job: "l2_law_info",
        source: "lawmcp",
        tool: "get_law_info",
        arguments: InfoArgs { law_name: law },
        path: &path,
    };
    let line = serde_json::to_string(&job).map_err(|e| format!("serialize: {e}"))?;
    Ok((key, path, line))
}

/// `plan` 결과.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PlanReport {
    /// 열쇠 순 JSON 줄(끝 LF 없음).
    pub lines: Vec<String>,
    pub article_jobs: usize,
    pub info_jobs: usize,
    pub already_have: usize,
    pub listed_articles: usize,
    pub delegated_laws: Vec<String>,
    pub no_delegation: Vec<(String, String)>,
    pub skipped: Vec<(String, String)>,
    /// 폴더 이름과 응답 `법령` 칸이 다른 것.
    pub name_mismatch: Vec<(String, String)>,
}

fn pairs(v: &[(String, String)], a: &str, b: &str) -> Vec<Value> {
    v.iter().map(|(x, y)| json!({a: x, b: y})).collect()
}

impl PlanReport {
    /// 출력 파일 글(줄마다 LF).
    pub fn jsonl(&self) -> String {
        let mut out = String::new();
        for l in &self.lines {
            out.push_str(l);
            out.push('\n');
        }
        out
    }

    pub fn summary_json(&self) -> Value {
        json!({
            "jobs": self.lines.len(),
            "article_jobs": self.article_jobs,
            "info_jobs": self.info_jobs,
            "already_have": self.already_have,
            "listed_articles": self.listed_articles,
            "delegated_laws": self.delegated_laws.len(),
            "no_delegation_laws": pairs(&self.no_delegation, "law_name", "result"),
            "skipped": pairs(&self.skipped, "path", "reason"),
            "name_mismatch": pairs(&self.name_mismatch, "folder", "law_field"),
        })
    }
}

/// 위임 목록 → 일감. 위임 있는 법령마다 위임 조 일감과 `get_law_info` 일감 하나.
/// 이미 있는 `path`는 내지 않는다. 출력은 열쇠 순.
pub fn plan(store: &dyn Store) -> Result<PlanReport, String> {
    let mut rep = PlanReport::default();
    let mut jobs: BTreeMap<String, String> = BTreeMap::new();
    for name in store.list_dirs(LIST_ROOT)? {
        let rel = format!("{LIST_ROOT}/{name}/list.json");
        if !safe_law_name(&name) {
            rep.skipped.push((rel, "unsafe_law_name".to_string()));
            continue;
        }
        let Some(bytes) = store.read(&rel)? else {
            rep.skipped.push((rel, "list_missing".to_string()));
            continue;
        };
        let parsed = tool_payload(&bytes).and_then(|v| list_state(&v).map(|s| (v, s)));
        let (v, state) = match parsed {
            Ok(x) => x,
            Err(e) => {
                rep.skipped.push((rel, e));
                continue;
            }
        };
        if let Some(field) = v.get("법령").and_then(Value::as_str).filter(|f| *f != name) {
            rep.name_mismatch.push((name.clone(), field.to_string()));
        }
        let labels = match state {
            ListState::NotDelegated(r) => {
                rep.no_delegation.push((name.clone(), r));
                continue;
            }
            ListState::Delegated(l) => l,
        };
        rep.delegated_laws.push(name.clone());
        let mut planned: BTreeMap<ArticleNo, PlannedJob> = BTreeMap::new();
        for l in &labels {
            match parse_article_label(l) {
                Some(a) => {
                    planned.insert(a, article_job(&name, &a)?);
                }
                None => rep
                    .skipped
                    .push((rel.clone(), format!("bad_article_label:{l}"))),
            }
        }
        rep.listed_articles += planned.len();
        let mut all: Vec<(bool, PlannedJob)> = planned.into_values().map(|j| (true, j)).collect();
        all.push((false, info_job(&name)?));
        for (is_article, (key, path, line)) in all {
            if store.exists(&path) {
                rep.already_have += 1;
                continue;
            }
            if jobs.insert(key, line).is_none() {
                if is_article {
                    rep.article_jobs += 1;
                } else {
                    rep.info_jobs += 1;
                }
            }
        }
    }
    rep.lines = jobs.into_values().collect();
    Ok(rep)
}
