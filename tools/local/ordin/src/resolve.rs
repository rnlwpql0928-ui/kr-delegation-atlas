//! 인용 풀기(순수 함수): 줄임말 → 법령 이름, 법령 이름 → 중앙 판(기준일 `as_of` 이하에서 시행일이 가장 늦은 판),
//! 조·항·호·목 자리가 있고 시행 중인지(삭제·이동 표시면 시행 중 아님).
use crate::cite::{AliasDef, LawRef, Mention, Path, is_ordinance_name};
use crate::mark::korean_letter;
use crate::ordin::Frag;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeState {
    InForce,
    Deleted,
    Moved,
}

pub type NodeMap = BTreeMap<String, NodeState>;
/// 줄임말·같은 법 풀기 결과: 법령 이름, 또는 (resolve_reason, note).
pub type NameResult = std::result::Result<String, (&'static str, Option<&'static str>)>;

/// 노드 줄 → 자리별 상태. `status`가 `"moved"`면 `Moved`, `deleted`가 참이거나 `status`가 `"deleted"`면 `Deleted`.
pub fn node_states(nodes: &[Value]) -> NodeMap {
    nodes
        .iter()
        .filter_map(|n| {
            let id = n["id"].as_str()?;
            let status = n["status"].as_str().unwrap_or("");
            let state = if status == "moved" {
                NodeState::Moved
            } else if n["deleted"] == true || status == "deleted" {
                NodeState::Deleted
            } else {
                NodeState::InForce
            };
            Some((id.to_owned(), state))
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapRow {
    pub law_name: String,
    pub law_id: String,
    pub kind: String,
    pub ef_yd: String,
    pub html_path: String,
}

/// 이름이 같은 줄 가운데 시행일이 기준일 `as_of` 이하인 가장 늦은 판(그날 시행 중인 판).
/// 현행 조례 검사는 오늘(KST)을, 옛 판 회귀 시험은 옛 날짜를 준다. 시행일이 같으면 law_id가 작은 쪽.
pub fn pick<'a>(rows: &'a [MapRow], name: &str, as_of: &str) -> Option<&'a MapRow> {
    rows.iter()
        .filter(|r| r.law_name == name && r.ef_yd.as_str() <= as_of)
        .max_by(|a, b| a.ef_yd.cmp(&b.ef_yd).then_with(|| b.law_id.cmp(&a.law_id)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Central {
    Fetched { doc_id: String, nodes: NodeMap },
    NotFetched(&'static str),
}

/// [조, 항(호가 있고 항이 없으면 0), 호, 목]
pub fn path_parts(p: &Path) -> Vec<String> {
    let mut v = vec![p.article.clone().unwrap_or_else(|| "?".to_owned())];
    let para = p
        .para
        .clone()
        .or_else(|| p.item.as_ref().map(|_| "0".to_owned()));
    v.extend(para);
    v.extend(p.item.clone());
    v.extend(p.sub.clone());
    v
}

pub fn path_id(doc: &str, p: &Path) -> String {
    format!("{doc}#{}", path_parts(p).join("-"))
}

fn branch_label(n: &str, unit: char) -> String {
    match n.split_once('_') {
        Some((a, b)) => format!("제{a}{unit}의{b}"),
        None => format!("제{n}{unit}"),
    }
}

/// 사람이 읽는 자리: 「제8조의2제1항제3호가목 각 호 외의 부분」.
pub fn path_label(p: &Path) -> String {
    let mut s = String::new();
    if let Some(a) = &p.article {
        s.push_str(&branch_label(a, '조'));
    }
    if let Some(x) = &p.para
        && x != "0"
    {
        s.push_str(&format!("제{x}항"));
    }
    if let Some(x) = &p.item {
        s.push_str(&branch_label(x, '호'));
    }
    match (&p.sub_label, &p.sub) {
        (Some(l), _) => s.push_str(l),
        (None, Some(n)) => {
            let letter = n
                .parse::<usize>()
                .ok()
                .and_then(korean_letter)
                .map_or_else(|| n.clone(), String::from);
            s.push_str(&format!("{letter}목"));
        }
        (None, None) => {}
    }
    if let Some(q) = &p.qualifier {
        s.push(' ');
        s.push_str(q);
    }
    s
}

/// (풀림, resolve_reason, 가리킨 id). 조가 없으면 no_article, 조 아래 자리가 없으면 no_subpath, 삭제면 deleted, 이동이면 moved.
pub fn check(doc: &str, p: &Path, nodes: &NodeMap) -> (bool, &'static str, String) {
    let full = path_id(doc, p);
    let parts = path_parts(p);
    let mut id = doc.to_owned();
    for (k, part) in parts.iter().enumerate() {
        id = if k == 0 {
            format!("{id}#{part}")
        } else {
            format!("{id}-{part}")
        };
        match nodes.get(&id) {
            None if k == 0 => return (false, "no_article", full),
            None => return (false, "no_subpath", full),
            Some(NodeState::Deleted) => return (false, "deleted", full),
            Some(NodeState::Moved) => return (false, "moved", full),
            Some(NodeState::InForce) => {}
        }
    }
    (true, "ok", full)
}

/// 줄임말 풀기. 다르게 두 번 이상 정의되면 ambiguous_alias, 정의가 쓰인 자리보다 뒤에만 있으면 unknown_law_name.
pub fn resolve_alias(token: &str, at: (usize, usize), defs: &[AliasDef]) -> NameResult {
    let mine: Vec<&AliasDef> = defs.iter().filter(|d| d.alias == token).collect();
    let names: BTreeSet<&str> = mine.iter().map(|d| d.law.as_str()).collect();
    if names.len() > 1 {
        return Err(("ambiguous_alias", None));
    }
    match mine.iter().find(|d| (d.frag, d.offset) <= at) {
        Some(d) => Ok(d.law.clone()),
        None if mine.is_empty() => Err(("unknown_law_name", Some("alias_not_defined"))),
        None => Err(("unknown_law_name", Some("alias_defined_later"))),
    }
}

/// 중앙 법령 이름이 필요한 인용이면 그 이름(또는 못 푼 이유). 같은 자치법규·다른 자치법규 인용이면 None.
pub fn law_name(m: &Mention, defs: &[AliasDef]) -> Option<NameResult> {
    match &m.law {
        LawRef::Internal | LawRef::Ordinance(_) => None,
        LawRef::Named(n) => Some(Ok(n.clone())),
        LawRef::Alias(t) => Some(resolve_alias(t, (m.frag, m.start), defs)),
        LawRef::Unknown(_) => Some(Err(("unknown_law_name", Some("no_context")))),
    }
}

pub struct Own<'a> {
    pub doc_id: &'a str,
    pub title: &'a str,
    pub nodes: &'a NodeMap,
}

struct EdgeOut {
    to: String,
    kind: &'static str,
    resolved: bool,
    reason: &'static str,
    label: String,
    law: Option<String>,
    note: Option<&'static str>,
}

fn unresolved(to: String, kind: &'static str, reason: &'static str, label: String) -> EdgeOut {
    EdgeOut {
        to,
        kind,
        resolved: false,
        reason,
        label,
        law: None,
        note: None,
    }
}

fn edge_for(
    m: &Mention,
    from: &str,
    defs: &[AliasDef],
    own: &Own,
    central: &BTreeMap<String, Central>,
) -> Value {
    let label = path_label(&m.path);
    let tail = path_parts(&m.path).join("-");
    let e = match &m.law {
        LawRef::Internal => {
            let (ok, reason, to) = check(own.doc_id, &m.path, own.nodes);
            EdgeOut {
                to,
                kind: "internal",
                resolved: ok,
                reason,
                label: format!("{} {label}", own.title),
                law: Some(own.title.to_owned()),
                note: None,
            }
        }
        LawRef::Ordinance(n) => EdgeOut {
            law: Some(n.clone()),
            ..unresolved(
                format!("KR:?:{n}#{tail}"),
                "external_ordinance",
                "other_ordinance",
                format!("{n} {label}"),
            )
        },
        LawRef::Named(shown) | LawRef::Alias(shown) | LawRef::Unknown(shown) => {
            match law_name(m, defs) {
                Some(Ok(name)) if is_ordinance_name(&name) => EdgeOut {
                    law: Some(name.clone()),
                    ..unresolved(
                        format!("KR:?:{name}#{tail}"),
                        "external_ordinance",
                        "other_ordinance",
                        format!("{name} {label}"),
                    )
                },
                Some(Ok(name)) => match central.get(&name) {
                    Some(Central::Fetched { doc_id, nodes }) => {
                        let (ok, reason, to) = check(doc_id, &m.path, nodes);
                        EdgeOut {
                            to,
                            kind: "ordinance_basis",
                            resolved: ok,
                            reason,
                            label: format!("{name} {label}"),
                            law: Some(name.clone()),
                            note: None,
                        }
                    }
                    other => EdgeOut {
                        law: Some(name.clone()),
                        note: Some(match other {
                            Some(Central::NotFetched(note)) => *note,
                            _ => "not_looked_up",
                        }),
                        ..unresolved(
                            format!("KR:?:{name}#{tail}"),
                            "ordinance_basis",
                            "central_not_fetched",
                            format!("{name} {label}"),
                        )
                    },
                },
                Some(Err((reason, note))) => EdgeOut {
                    note,
                    ..unresolved(
                        format!("KR:?:{shown}#{tail}"),
                        "ordinance_basis",
                        reason,
                        format!("{shown} {label}"),
                    )
                },
                None => unresolved(
                    format!("KR:?:{shown}#{tail}"),
                    "ordinance_basis",
                    "unknown_law_name",
                    format!("{shown} {label}"),
                ),
            }
        }
    };
    json!({"from":from,"to":e.to,"kind":e.kind,"evidence":m.evidence,"evidence_context":m.evidence_context,"resolved":e.resolved,
        "resolve_reason":e.reason,"target_label":e.label,"law_name":e.law,"note":e.note})
}

fn edge_key(v: &Value) -> (String, String, String, String) {
    (
        crate::sv(v, "from"),
        crate::sv(v, "to"),
        crate::sv(v, "evidence"),
        crate::sv(v, "kind"),
    )
}

/// 인용 → 선. id 순으로 정렬하고 같은 줄은 하나만 둔다.
pub fn build_edges(
    frags: &[Frag],
    mentions: &[Mention],
    defs: &[AliasDef],
    own: &Own,
    central: &BTreeMap<String, Central>,
) -> Vec<Value> {
    let mut rows: Vec<Value> = mentions
        .iter()
        .filter_map(|m| {
            let from = &frags.get(m.frag)?.node;
            Some(edge_for(m, from, defs, own, central))
        })
        .collect();
    rows.sort_by_key(edge_key);
    rows.dedup();
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(a: &str, para: Option<&str>, item: Option<&str>) -> Path {
        Path {
            article: Some(a.into()),
            para: para.map(Into::into),
            item: item.map(Into::into),
            ..Path::default()
        }
    }

    #[test]
    fn check_paths() {
        use NodeState::*;
        let n: NodeMap = [
            ("D#3", InForce),
            ("D#3-1", InForce),
            ("D#3-2", Deleted),
            ("D#7", Deleted),
            ("D#2", InForce),
            ("D#2-0", InForce),
            ("D#2-0-22", InForce),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
        assert_eq!(
            check("D", &p("3", None, None), &n),
            (true, "ok", "D#3".into())
        );
        assert_eq!(
            check("D", &p("3", Some("1"), None), &n),
            (true, "ok", "D#3-1".into())
        );
        assert_eq!(
            check("D", &p("3", Some("2"), None), &n),
            (false, "deleted", "D#3-2".into())
        );
        assert_eq!(
            check("D", &p("3", Some("5"), None), &n),
            (false, "no_subpath", "D#3-5".into())
        );
        assert_eq!(
            check("D", &p("7", None, None), &n),
            (false, "deleted", "D#7".into())
        );
        assert_eq!(
            check("D", &p("99", None, None), &n),
            (false, "no_article", "D#99".into())
        );
        assert_eq!(
            check("D", &p("2", None, Some("22")), &n),
            (true, "ok", "D#2-0-22".into())
        );
    }

    #[test]
    fn moved_vs_deleted_states_preserved() {
        let rows = vec![
            json!({"id": "D#52_3", "status": "moved", "deleted": false}),
            json!({"id": "D#71_2", "status": "deleted", "deleted": true}),
            json!({"id": "D#73_8", "status": "inForce", "deleted": false}),
        ];
        let n = node_states(&rows);
        assert_eq!(n.get("D#52_3"), Some(&NodeState::Moved));
        assert_eq!(n.get("D#71_2"), Some(&NodeState::Deleted));
        assert_eq!(n.get("D#73_8"), Some(&NodeState::InForce));
        assert_eq!(
            check("D", &p("52_3", None, None), &n),
            (false, "moved", "D#52_3".into())
        );
        assert_eq!(
            check("D", &p("52_3", Some("1"), None), &n),
            (false, "moved", "D#52_3-1".into())
        );
        assert_eq!(
            check("D", &p("71_2", Some("1"), None), &n),
            (false, "deleted", "D#71_2-1".into())
        );
        assert_eq!(
            check("D", &p("73_8", None, None), &n),
            (true, "ok", "D#73_8".into())
        );
    }

    #[test]
    fn f4_build_edges_distinguishes_moved_from_deleted_with_context() {
        use crate::cite::{extract, find_alias_defs};
        let frags = vec![
            Frag {
                node: "O#1".into(),
                article: "1".into(),
                para: Some("1".into()),
                text: "① 「지방세징수법 시행규칙」(이하 “규칙”이라 한다) 제52조의3에 따른 수수료를 청구할 수 있다.".into(),
            },
            Frag {
                node: "O#2".into(),
                article: "2".into(),
                para: Some("1".into()),
                text: "① 규칙 제52조의4에 따른 문서를 제출한다.".into(),
            },
        ];
        let defs = find_alias_defs(&frags);
        let mentions = extract(&frags, &defs);
        let own_nodes = NodeMap::new();
        let own = Own {
            doc_id: "O",
            title: "시험 조례",
            nodes: &own_nodes,
        };
        let central_nodes = node_states(&[
            json!({"id": "C#52_3", "status": "moved", "deleted": false}),
            json!({"id": "C#52_4", "status": "deleted", "deleted": true}),
        ]);
        let mut central = BTreeMap::new();
        central.insert(
            "지방세징수법 시행규칙".into(),
            Central::Fetched {
                doc_id: "C".into(),
                nodes: central_nodes,
            },
        );
        let edges = build_edges(&frags, &mentions, &defs, &own, &central);
        assert_eq!(edges.len(), 2);
        assert_eq!(edges[0]["resolve_reason"], "moved");
        assert!(
            edges[0]["evidence_context"]
                .as_str()
                .unwrap_or("")
                .contains("제52조의3에 따른 수수료")
        );
        assert_eq!(edges[1]["resolve_reason"], "deleted");
        assert!(
            edges[1]["evidence_context"]
                .as_str()
                .unwrap_or("")
                .contains("규칙 제52조의4에 따른 문서")
        );
    }

    #[test]
    fn pick_latest_version_on_or_before_as_of() {
        let row = |ef: &str| MapRow {
            law_name: "주차장법".into(),
            law_id: "001814".into(),
            kind: "act".into(),
            ef_yd: ef.into(),
            html_path: String::new(),
        };
        let rows = vec![row("20190101"), row("20200101"), row("20270101")];
        assert_eq!(
            pick(&rows, "주차장법", "20260227").map(|r| r.ef_yd.as_str()),
            Some("20200101")
        );
        assert_eq!(
            pick(&rows, "주차장법", "20200101").map(|r| r.ef_yd.as_str()),
            Some("20200101")
        );
        assert_eq!(pick(&rows, "주차장법", "20180101"), None);
        assert_eq!(pick(&rows, "도로법", "20260227"), None);
        // 같은 이름·같은 판 목록에서 기준일만 바꾸면 고른 판이 달라진다.
        assert_eq!(
            pick(&rows, "주차장법", "20261211").map(|r| r.ef_yd.as_str()),
            Some("20200101")
        );
        assert_eq!(
            pick(&rows, "주차장법", "20270101").map(|r| r.ef_yd.as_str()),
            Some("20270101")
        );
        assert_eq!(
            pick(&rows, "주차장법", "20191231").map(|r| r.ef_yd.as_str()),
            Some("20190101")
        );
        let mut tie = rows.clone();
        tie.push(MapRow {
            law_id: "000001".into(),
            ..row("20200101")
        });
        assert_eq!(
            pick(&tie, "주차장법", "20261211").map(|r| r.law_id.as_str()),
            Some("000001")
        );
    }

    #[test]
    fn labels() {
        let mut q = p("8_2", Some("1"), None);
        q.qualifier = Some("각 호 외의 부분".into());
        assert_eq!(path_label(&q), "제8조의2제1항 각 호 외의 부분");
        let mut r = p("4", Some("0"), Some("3_2"));
        r.sub = Some("2".into());
        assert_eq!(path_label(&r), "제4조제3호의2나목");
        assert_eq!(path_id("D", &r), "D#4-0-3_2-2");
    }
}
