//! T2: 본문(부칙 절·꼬리표 제외)에서 기계로 보이는 구조·참조 결함 후보를 모은다.
//! 종류 이름은 `lean/common/LawKr/Kernel/Fault.lean`의 `FaultKind`를 그대로 쓴다.

use crate::doc::{Article, Doc, Num};
use crate::numerals::find_pairs;
use crate::refs::{extract, Level, Scope};
use crate::util::{fnv64, strip_tags, truncate_chars, Pat};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct LawDoc {
    pub root: String,
    pub level: Level,
    pub name: String,
    pub node_id: String,
    pub edition_match: bool,
    pub source_ref: String,
    pub source_sha256: String,
    pub doc: Doc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    DanglingRef,
    RefToInactive,
    WrongLevel,
    DelegationGap,
    DuplicateDesignation,
    DesignationGap,
    FigureSlip,
    MissingList,
    Expired,
    StaleName,
}

impl Kind {
    pub const ALL: [Kind; 10] = [
        Kind::DanglingRef,
        Kind::RefToInactive,
        Kind::WrongLevel,
        Kind::DelegationGap,
        Kind::DuplicateDesignation,
        Kind::DesignationGap,
        Kind::FigureSlip,
        Kind::MissingList,
        Kind::Expired,
        Kind::StaleName,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::DanglingRef => "danglingRef",
            Kind::RefToInactive => "refToInactive",
            Kind::WrongLevel => "wrongLevel",
            Kind::DelegationGap => "delegationGap",
            Kind::DuplicateDesignation => "duplicateDesignation",
            Kind::DesignationGap => "designationGap",
            Kind::FigureSlip => "figureSlip",
            Kind::MissingList => "missingList",
            Kind::Expired => "expired",
            Kind::StaleName => "staleName",
        }
    }

    pub fn family(self) -> &'static str {
        match self {
            Kind::DanglingRef | Kind::RefToInactive | Kind::WrongLevel | Kind::DelegationGap => {
                "reference"
            }
            Kind::DuplicateDesignation | Kind::DesignationGap => "numbering",
            Kind::FigureSlip | Kind::MissingList => "wording",
            Kind::Expired | Kind::StaleName => "outdated",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Cand {
    pub kind: Kind,
    pub law: String,
    pub node: String,
    pub file: String,
    pub source_ref: String,
    pub source_sha256: String,
    pub line: usize,
    pub quote: String,
    pub target: String,
    pub evidence: Value,
}

impl Cand {
    pub fn id(&self) -> String {
        let line = self.line.to_string();
        let h = fnv64(&[
            self.kind.name(),
            &self.file,
            &line,
            &self.quote,
            &self.target,
        ]);
        format!("{}:{}:{}", self.kind.name(), self.node, h)
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id(),
            "kind": self.kind.name(),
            "family": self.kind.family(),
            "law": self.law,
            "node": self.node,
            "file": self.file,
            "source_ref": self.source_ref,
            "source_sha256": self.source_sha256,
            "line": self.line,
            "quote": self.quote,
            "target": self.target,
            "evidence": self.evidence,
            "method": "machine",
            "reviewed": false,
        })
    }
}

#[derive(Clone, Debug)]
pub struct DelegRow {
    pub upper: usize,
    pub upper_node: String,
    pub upper_art: String,
    pub phrase: String,
    pub lower: String,
    pub citing: Vec<String>,
    pub at: String,
}

#[derive(Debug, Default)]
pub struct ScanOut {
    pub cands: Vec<Cand>,
    pub deleg: Vec<DelegRow>,
    pub unresolved: BTreeMap<String, usize>,
    pub cites_total: usize,
    pub figure_pairs: usize,
    pub delegation_lower_missing: usize,
    pub gov_ref: BTreeMap<String, (usize, String)>,
    pub files: usize,
    pub articles: usize,
    pub lines: usize,
    /// staleName 기준 목록과 옛 판 sha(summary.json에 그대로 싣는다).
    pub stale_ref: Value,
    pub node_check: NodeCheck,
}

/// 위임 줄의 하위 법령이 묶음에 없을 때 적는 표시(노드 id가 아님).
pub const LOWER_MISSING: &str = "(묶음에 없음)";

/// 결과에 나온 노드 id를 `spec/ids.md` 정규식으로 센 값.
#[derive(Clone, Copy, Debug, Default)]
pub struct NodeCheck {
    pub checked: usize,
    pub mismatched: usize,
    pub lower_missing_rows: usize,
}

/// (인용한 법령, 인용된 법령) → (인용된 조, 범위 시작, 인용한 조)
type CiteMap = HashMap<(usize, usize), Vec<(Num, Option<Num>, Num)>>;

/// (법령, 조 색인, 위임 말, 하위 단계, 줄 색인)
type DelegHit = (usize, usize, String, Level, usize);

pub fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '·' | '‧' => 'ㆍ',
            _ => c,
        })
        .collect()
}

fn quote_of(s: &str) -> String {
    truncate_chars(s.trim(), 200)
}

fn cand(kind: Kind, law: &LawDoc, idx: usize, target: String, mut evidence: Value) -> Cand {
    let d = &law.doc;
    if let Some(obj) = evidence.as_object_mut() {
        obj.entry("source_ref")
            .or_insert_with(|| json!(law.source_ref));
        obj.entry("source_sha256")
            .or_insert_with(|| json!(law.source_sha256));
    }
    Cand {
        kind,
        law: law.name.clone(),
        node: d.node_path(&law.node_id, idx),
        file: d.rel_path.clone(),
        source_ref: law.source_ref.clone(),
        source_sha256: law.source_sha256.clone(),
        line: idx + 1,
        quote: quote_of(d.line(idx)),
        target,
        evidence,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum PathRes {
    Ok,
    NoArticle,
    Inactive(String),
    Missing(String),
    LevelSlip { said: String, fits: String },
}

/// 인용한 자리(조·항·호)가 대상 법령에 있는지 본다.
pub fn check_path(d: &Doc, art: Num, para: Option<u32>, item: Option<Num>) -> PathRes {
    let Some(a) = d.article(art) else {
        return PathRes::NoArticle;
    };
    if a.deleted {
        return PathRes::Inactive(art.jo());
    }
    match (para, item) {
        (None, None) => PathRes::Ok,
        (Some(pn), it) => match a.paras.iter().find(|x| x.num == pn) {
            Some(pa) => {
                if pa.deleted {
                    return PathRes::Inactive(format!("{}제{}항", art.jo(), pn));
                }
                match it {
                    None => PathRes::Ok,
                    Some(i) => match pa.items.iter().find(|x| x.num == i) {
                        Some(x) if x.deleted => {
                            PathRes::Inactive(format!("{}제{}항{}", art.jo(), pn, i.ho()))
                        }
                        Some(_) => PathRes::Ok,
                        None => PathRes::Missing(format!("{}제{}항{}", art.jo(), pn, i.ho())),
                    },
                }
            }
            None => {
                if a.paras.is_empty()
                    && it.is_none()
                    && a.items.iter().any(|x| x.num == Num::new(pn, 0))
                {
                    PathRes::LevelSlip {
                        said: format!("제{pn}항"),
                        fits: format!("제{pn}호"),
                    }
                } else {
                    PathRes::Missing(format!("{}제{}항", art.jo(), pn))
                }
            }
        },
        (None, Some(i)) => {
            let matching_in_paras: Vec<&crate::doc::Item> = a
                .paras
                .iter()
                .flat_map(|x| x.items.iter())
                .filter(|y| y.num == i)
                .collect();
            if let Some(x) = a.items.iter().find(|x| x.num == i) {
                if x.deleted {
                    PathRes::Inactive(format!("{}{}", art.jo(), i.ho()))
                } else {
                    PathRes::Ok
                }
            } else if !matching_in_paras.is_empty() {
                if matching_in_paras.iter().all(|x| x.deleted) {
                    PathRes::Inactive(format!("{}{}", art.jo(), i.ho()))
                } else {
                    PathRes::Ok
                }
            } else if i.sub == 0 && a.items.is_empty() && a.paras.iter().any(|x| x.num == i.main) {
                PathRes::LevelSlip {
                    said: i.ho(),
                    fits: format!("제{}항", i.main),
                }
            } else {
                PathRes::Missing(format!("{}{}", art.jo(), i.ho()))
            }
        }
    }
}

fn covers(t: Num, from: Option<Num>, x: Num) -> bool {
    match from {
        Some(f) => f <= x && x <= t,
        None => t == x,
    }
}

/// 옛 정부조직법 판 하나.
#[derive(Clone, Debug)]
pub struct OldEdition {
    pub sha: String,
    pub file: String,
    pub mst: String,
    pub prom_date: String,
    pub names: usize,
}

/// 옛 판에만 중앙행정기관으로 있던 이름의 근거(처음 본 판의 줄).
#[derive(Clone, Debug)]
pub struct OldName {
    pub shas: Vec<String>,
    pub file: String,
    pub line: usize,
    pub quote: String,
}

/// staleName 기준: 현행 정부조직법 이름과, 옛 판에만 있던 이름.
#[derive(Clone, Debug, Default)]
pub struct GovRef {
    pub current_file: String,
    pub current: BTreeMap<String, (usize, String)>,
    pub old_only: BTreeMap<String, OldName>,
    pub editions: Vec<OldEdition>,
}

impl GovRef {
    /// `old`는 (판 sha, 문서)이며 이미 차례대로 놓여 있다.
    /// 현행 이름은 「…부장관」 꼴까지 넓게, 옛 이름은 조 제목·「…을 둔다」·「…부」 각 호 줄에서만 모은다.
    pub fn build(p: &Pat, current: &Doc, old: &[(String, Doc)]) -> GovRef {
        let cur = gov_names(p, current, true);
        let mut old_only: BTreeMap<String, OldName> = BTreeMap::new();
        let mut editions = Vec::new();
        for (sha, d) in old {
            let names = gov_names(p, d, false);
            editions.push(OldEdition {
                sha: sha.clone(),
                file: d.rel_path.clone(),
                mst: d.meta.mst.clone(),
                prom_date: d.meta.prom_date.clone(),
                names: names.len(),
            });
            for (n, (line, quote)) in names {
                if cur.contains_key(&n) {
                    continue;
                }
                old_only
                    .entry(n)
                    .or_insert_with(|| OldName {
                        shas: Vec::new(),
                        file: d.rel_path.clone(),
                        line,
                        quote,
                    })
                    .shas
                    .push(sha.clone());
            }
        }
        GovRef {
            current_file: current.rel_path.clone(),
            current: cur,
            old_only,
            editions,
        }
    }

    /// 본문에서 뽑은 이름의 끝을 가장 긴 것부터 맞춘다. 현행 이름이 먼저 맞으면 `None`,
    /// 옛 판에만 있던 이름이 먼저 맞으면 그 이름(「기후에너지환경부」는 현행이 먼저 맞아 「환경부」로 잡지 않는다).
    pub fn stale_match(&self, used: &str) -> Option<&str> {
        let chars: Vec<char> = used.chars().collect();
        if chars.len() < 3 {
            return None;
        }
        for k in 0..=chars.len() - 3 {
            let suf: String = chars[k..].iter().collect();
            if self.current.contains_key(&suf) {
                return None;
            }
            if let Some((key, _)) = self.old_only.get_key_value(&suf) {
                return Some(key.as_str());
            }
        }
        None
    }

    pub fn summary(&self) -> Value {
        let current: Vec<Value> = self
            .current
            .iter()
            .map(|(n, (l, q))| json!({"name": n, "line": l, "quote": q}))
            .collect();
        let editions: Vec<Value> = self
            .editions
            .iter()
            .map(|e| json!({"sha": e.sha, "file": e.file, "mst": e.mst, "promulgated": e.prom_date, "names": e.names}))
            .collect();
        let old_only: Vec<Value> = self
            .old_only
            .iter()
            .map(|(n, o)| json!({"name": n, "shas": o.shas, "file": o.file, "line": o.line, "quote": o.quote}))
            .collect();
        json!({
            "rule": "옛 정부조직법 판(조 제목·「…을 둔다」·「…부」 각 호 줄)에 중앙행정기관으로 있었고 현행 판에 없는 이름만 잡는다. 본문 이름의 끝을 가장 긴 것부터 맞추고 현행 이름이 먼저 맞으면 잡지 않는다.",
            "skipped": self.editions.is_empty(),
            "current_file": self.current_file,
            "current_names": current,
            "old_editions": editions,
            "old_only_names": old_only,
        })
    }
}

/// 「행정각부」와 「…본부」(부서 안 조직)는 기관 이름으로 치지 않는다.
fn is_agency_name(n: &str) -> bool {
    n.chars().count() >= 3 && n != "행정각부" && !n.ends_with("본부")
}

/// 정부조직법 본문에서 중앙행정기관 이름과 근거 줄을 모은다.
/// `minister`가 참이면 「…부장관」 꼴도 넣는다(현행 판 전용).
pub fn gov_names(p: &Pat, g: &Doc, minister: bool) -> BTreeMap<String, (usize, String)> {
    let mut m: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for a in &g.articles {
        if let Some(t) = &a.title {
            if is_agency_name(t) && (t.ends_with('부') || t.ends_with('처') || t.ends_with('청'))
            {
                m.entry(t.clone())
                    .or_insert((a.line, quote_of(g.line(a.line - 1))));
            }
        }
    }
    for (idx, raw) in g
        .lines
        .iter()
        .enumerate()
        .take(g.body_end)
        .skip(g.body_start)
    {
        let clean = strip_tags(p, raw);
        let mut names: Vec<String> = Vec::new();
        let mut res: Vec<&regex::Regex> = vec![&p.gov_set];
        if minister {
            res.push(&p.gov_minister);
        }
        for re in res {
            for c in re.captures_iter(&clean) {
                if let Some(x) = c.get(1) {
                    names.push(x.as_str().to_string());
                }
            }
        }
        if let Some(x) = p.gov_item.captures(clean.trim()).and_then(|c| c.get(1)) {
            names.push(x.as_str().to_string());
        }
        for n in names {
            if is_agency_name(&n) {
                m.entry(n).or_insert((idx + 1, quote_of(raw)));
            }
        }
    }
    m
}

fn ymd(d: (u32, u32, u32)) -> String {
    format!("{:04}-{:02}-{:02}", d.0, d.1, d.2)
}

/// `gov`가 없거나 옛 판이 비어 있으면 staleName을 보지 않는다.
pub fn run(p: &Pat, laws: &[LawDoc], gov: Option<&GovRef>, as_of: (u32, u32, u32)) -> ScanOut {
    let mut out = ScanOut::default();
    let mut by_name: HashMap<String, usize> = HashMap::new();
    for (i, l) in laws.iter().enumerate() {
        by_name.entry(norm(&l.name)).or_insert(i);
        by_name.entry(norm(&l.doc.meta.title)).or_insert(i);
    }
    let find_level =
        |root: &str, lv: Level| laws.iter().position(|l| l.root == root && l.level == lv);
    if let Some(g) = gov {
        out.gov_ref = g.current.clone();
        out.stale_ref = g.summary();
    }
    let gov_file = gov.map(|g| g.current_file.clone()).unwrap_or_default();
    let mut cited: CiteMap = HashMap::new();
    let mut hits: Vec<DelegHit> = Vec::new();
    let mut hit_seen: HashSet<(usize, usize, Level)> = HashSet::new();

    for (li, law) in laws.iter().enumerate() {
        let d = &law.doc;
        out.files += 1;
        out.articles += d.articles.len();
        for (idx, raw) in d
            .lines
            .iter()
            .enumerate()
            .take(d.body_end)
            .skip(d.body_start)
        {
            out.lines += 1;
            let ctx = d.ctx.get(idx).copied().unwrap_or_default();
            let Some(ai) = ctx.art else {
                continue;
            };
            if raw.trim_start().starts_with('#')
                || d.skipped.get(idx).copied().unwrap_or(false)
                || d.in_img.get(idx).copied().unwrap_or(false)
            {
                continue;
            }
            let raw_prose = raw.split("<img").next().unwrap_or(raw);
            let clean = strip_tags(p, raw_prose);
            if clean.trim().is_empty() {
                continue;
            }
            let art = &d.articles[ai];
            let mut seen: HashSet<(Kind, String)> = HashSet::new();

            // 1. 인용: danglingRef · refToInactive · wrongLevel
            // 표 줄(│·┃)은 칸이 끊겨 인용을 풀지 않는다.
            let cites = if raw.contains('│') || raw.contains('┃') {
                Vec::new()
            } else {
                extract(p, &clean, law.level, Some(art.num))
            };
            for ct in cites {
                out.cites_total += 1;
                let ti = match &ct.scope {
                    Scope::Same => Some(li),
                    Scope::Act => find_level(&law.root, Level::Act),
                    Scope::Decree => find_level(&law.root, Level::Decree),
                    Scope::Named(n) => by_name.get(&norm(n)).copied(),
                    Scope::Unresolved(_) => None,
                };
                let (Some(ti), Some(an)) = (ti, ct.art) else {
                    let reason = match &ct.scope {
                        Scope::Unresolved(r) => (*r).to_string(),
                        Scope::Named(_) => "묶음 밖 법령".to_string(),
                        Scope::Act => "상위 법률 묶음 밖".to_string(),
                        Scope::Decree => "상위 시행령 묶음 밖".to_string(),
                        Scope::Same => "조 없음".to_string(),
                    };
                    *out.unresolved.entry(reason).or_insert(0) += 1;
                    continue;
                };
                if laws[ti].doc.articles.is_empty() {
                    *out.unresolved
                        .entry("대상 파일 본문에 조 없음".to_string())
                        .or_insert(0) += 1;
                    continue;
                }
                if ti != li {
                    cited
                        .entry((li, ti))
                        .or_default()
                        .push((an, ct.range_from, art.num));
                }
                let tl = &laws[ti];
                let (kind, result, at, fits) = match check_path(&tl.doc, an, ct.para, ct.item) {
                    PathRes::Ok => continue,
                    PathRes::NoArticle => (Kind::DanglingRef, "noArticle", an.jo(), String::new()),
                    PathRes::Missing(path) => (Kind::DanglingRef, "missing", path, String::new()),
                    PathRes::Inactive(path) => {
                        (Kind::RefToInactive, "inactive", path, String::new())
                    }
                    PathRes::LevelSlip { said, fits } => {
                        (Kind::WrongLevel, "levelSlip", said, fits)
                    }
                };
                let path = format!(
                    "{}{}{}",
                    an.jo(),
                    ct.para.map(|x| format!("제{x}항")).unwrap_or_default(),
                    ct.item.map(|x| x.ho()).unwrap_or_default()
                );
                let target = format!("{} {}", tl.name, path);
                if !seen.insert((kind, target.clone())) {
                    continue;
                }
                let ev = json!({
                    "anchor": ct.anchor,
                    "cited_path": path,
                    "result": result,
                    "at": at,
                    "fits": fits,
                    "target_node": tl.node_id,
                    "cited_node": crate::doc::node_join(&tl.node_id, an, ct.para, ct.item, None),
                    "target_source_ref": tl.source_ref,
                    "target_sha256": tl.source_sha256,
                    "edition_match": law.edition_match && tl.edition_match,
                });
                out.cands.push(cand(kind, law, idx, target, ev));
            }

            // 4. expired: 지나간 기간 범위(`…부터 …까지`), 괄호 안 한시 세율, 과거 요건 한정 구절은 제외한다.
            for c in p
                .date_kr
                .captures_iter(&clean)
                .chain(p.date_dot.captures_iter(&clean))
            {
                let Some(m) = c.get(0) else {
                    continue;
                };
                let g = |i: usize| {
                    c.get(i)
                        .and_then(|x| x.as_str().parse::<u32>().ok())
                        .unwrap_or(0)
                };
                let date = (g(1), g(2), g(3));
                if date >= as_of {
                    continue;
                }
                let before = &clean[..m.start()];
                let after = &clean[m.end()..];
                if is_non_sunset_date(p, before, after) {
                    continue;
                }
                let ds = ymd(date);
                if !seen.insert((Kind::Expired, ds.clone())) {
                    continue;
                }
                let ev = json!({
                    "date": ds,
                    "as_of": ymd(as_of),
                    "said": m.as_str(),
                    "edition_match": law.edition_match,
                });
                out.cands.push(cand(Kind::Expired, law, idx, ds, ev));
            }

            // 5. staleName: 옛 판에만 중앙행정기관으로 있던 이름
            if let Some(g) = gov {
                for c in p.agency_use.captures_iter(&clean) {
                    let (Some(g1), Some(g2)) = (c.get(1), c.get(2)) else {
                        continue;
                    };
                    let Some(first) = g2.as_str().chars().next() else {
                        continue;
                    };
                    let used = format!("{}{}", g1.as_str(), first);
                    let Some(old) = g.stale_match(&used) else {
                        continue;
                    };
                    let name = old.to_string();
                    if !seen.insert((Kind::StaleName, name.clone())) {
                        continue;
                    }
                    let shas: Vec<&str> = g
                        .old_only
                        .get(&name)
                        .map(|o| o.shas.iter().map(String::as_str).collect())
                        .unwrap_or_default();
                    let ev = json!({
                        "name": name,
                        "said": c.get(0).map(|m| m.as_str()).unwrap_or(""),
                        "reference_file": gov_file,
                        "old_edition_shas": shas,
                        "edition_match": law.edition_match,
                    });
                    out.cands.push(cand(Kind::StaleName, law, idx, name, ev));
                }
            }

            // 3. figureSlip
            for pair in find_pairs(p, &clean) {
                out.figure_pairs += 1;
                if pair.matches() {
                    continue;
                }
                let target = format!("{}({})", pair.arabic, pair.korean);
                let kv: Vec<String> = pair
                    .korean_values
                    .iter()
                    .map(|(a, b)| format!("{a}/{b}"))
                    .collect();
                let ev = json!({
                    "arabic": pair.arabic,
                    "korean": pair.korean,
                    "arabic_value": format!("{}/{}", pair.value.0, pair.value.1),
                    "korean_values": kv,
                    "edition_match": law.edition_match,
                });
                out.cands.push(cand(Kind::FigureSlip, law, idx, target, ev));
            }

            // 2. 위임 말 모으기(하위 법령 인용은 모든 파일을 본 뒤 맞춘다)
            if law.level != Level::Rule {
                for c in p.deleg.captures_iter(&clean) {
                    let Some(m) = c.get(0) else {
                        continue;
                    };
                    // `재정경제부령으로 정하는 것을 제외하고는 관세청장이 정하여 고시한다` 같은 보충 제외 절은
                    // 하위 법령에 대한 독립 위임이 아니므로 제외한다.
                    let after = clean[m.end()..].trim_start();
                    let after_adj = after.strip_prefix('는').unwrap_or(after).trim_start();
                    if after_adj.starts_with("것을 제외하고")
                        || after_adj.starts_with("서식을 제외하고")
                        || after_adj.starts_with("사항을 제외하고")
                        || after_adj.starts_with("바를 제외하고")
                    {
                        continue;
                    }
                    let word = c.get(1).map(|m| m.as_str()).unwrap_or("");
                    let lower = if word == "대통령령" {
                        if law.level == Level::Act {
                            Level::Decree
                        } else {
                            continue;
                        }
                    } else {
                        Level::Rule
                    };
                    if hit_seen.insert((li, ai, lower)) {
                        let phrase = m.as_str().to_string();
                        hits.push((li, ai, phrase, lower, idx));
                    }
                }
            }
        }
        numbering(law, &mut out);
        missing_list(law, &mut out);
    }

    for (li, ai, phrase, lower_lv, idx) in hits {
        let law = &laws[li];
        let art = &law.doc.articles[ai];
        let at = format!("{}:{}", law.doc.rel_path, idx + 1);
        // 위임 줄 node: 「대통령령으로 정하」가 나온 그 줄의 가장 깊은 자리.
        let upper_node = law.doc.node_path(&law.node_id, idx);
        let Some(lo) = find_level(&law.root, lower_lv) else {
            out.delegation_lower_missing += 1;
            out.deleg.push(DelegRow {
                upper: li,
                upper_node,
                upper_art: art.num.jo(),
                phrase,
                lower: LOWER_MISSING.to_string(),
                citing: Vec::new(),
                at,
            });
            continue;
        };
        let list = cited.get(&(lo, li));
        let total = list.map(|v| v.len()).unwrap_or(0);
        let mut citing: Vec<Num> = list
            .map(|v| {
                v.iter()
                    .filter(|(t, rf, _)| covers(*t, *rf, art.num))
                    .map(|(_, _, c)| *c)
                    .collect()
            })
            .unwrap_or_default();
        citing.sort_unstable();
        citing.dedup();
        let labels: Vec<String> = citing.iter().map(|n| n.jo()).collect();
        let lower = &laws[lo];
        if labels.is_empty() && !art.deleted {
            let ev = json!({
                "phrase": phrase,
                "upper_article": art.num.jo(),
                "lower_node": lower.node_id,
                "lower_file": lower.doc.rel_path,
                "lower_source_ref": lower.source_ref,
                "lower_sha256": lower.source_sha256,
                "lower_cites_of_this_article": 0,
                "lower_cites_to_upper_total": total,
                "edition_match": law.edition_match && lower.edition_match,
            });
            let target = format!("{} ← {} {}", lower.name, law.name, art.num.jo());
            out.cands
                .push(cand(Kind::DelegationGap, law, idx, target, ev));
        }
        out.deleg.push(DelegRow {
            upper: li,
            upper_node,
            upper_art: art.num.jo(),
            phrase,
            lower: lower.node_id.clone(),
            citing: citing
                .iter()
                .map(|n| crate::doc::node_join(&lower.node_id, *n, None, None, None))
                .collect(),
            at,
        });
    }
    out.node_check = node_check(p, laws, &out);
    out
}

/// 결과에 나온 노드 id(법령 판, 후보 node와 id 속 node, 위임 줄 상위·하위·인용 조)를 모두 센다.
fn node_check(p: &Pat, laws: &[LawDoc], out: &ScanOut) -> NodeCheck {
    let mut nodes: Vec<String> = laws.iter().map(|l| l.node_id.clone()).collect();
    let mut lower_missing_rows = 0usize;
    for c in &out.cands {
        nodes.push(c.node.clone());
        let id = c.id();
        let prefix = format!("{}:", c.kind.name());
        let inner = id
            .strip_prefix(&prefix)
            .and_then(|r| r.rsplit_once(':'))
            .map(|(n, _)| n.to_string())
            .unwrap_or_default();
        nodes.push(inner);
    }
    for r in &out.deleg {
        nodes.push(r.upper_node.clone());
        if r.lower == LOWER_MISSING {
            lower_missing_rows += 1;
        } else {
            nodes.push(r.lower.clone());
        }
        nodes.extend(r.citing.iter().cloned());
    }
    NodeCheck {
        checked: nodes.len(),
        mismatched: nodes
            .iter()
            .filter(|n| !crate::util::node_id_ok(p, n))
            .count(),
        lower_missing_rows,
    }
}

/// 앞 번호 다음에 와야 할 번호와 어긋남 이유.
fn seq_issue(prev: Num, cur: Num) -> Option<(&'static str, Num)> {
    if cur.main == prev.main {
        let expect = if prev.sub == 0 {
            2
        } else {
            prev.sub.saturating_add(1)
        };
        if cur.sub == expect {
            None
        } else if cur.sub > expect {
            Some(("건너뜀", Num::new(cur.main, expect)))
        } else {
            Some(("역순", Num::new(cur.main, expect)))
        }
    } else if cur.main == prev.main.saturating_add(1) {
        if cur.sub == 0 {
            None
        } else {
            Some(("건너뜀", Num::new(cur.main, 0)))
        }
    } else if cur.main > prev.main.saturating_add(1) {
        Some(("건너뜀", Num::new(prev.main.saturating_add(1), 0)))
    } else {
        Some(("역순", Num::new(prev.main.saturating_add(1), 0)))
    }
}

/// 지나간 적용 기한이 아니라 기간 범위(`부터…까지`), 괄호 안 경과 세율, 과거 기준 요건 구절인지 본다.
fn is_non_sunset_date(p: &Pat, before: &str, after: &str) -> bool {
    if p.date_range_before.is_match(before) {
        return true;
    }
    // 괄호·대괄호 안 한시 세율/조건(`(… 2024년 12월 31일까지는 100분의 50)`, `[2024년 12월 31일까지는 …]`).
    let in_paren = before.matches('(').count() > before.matches(')').count();
    let in_bracket = before.matches('[').count() > before.matches(']').count();
    if (in_paren || in_bracket) && after.starts_with('는') {
        return true;
    }
    if let Some(m) = p.expired_past_qual.find(after) {
        let span = m.as_str();
        // 중간에 문장 종결 서술어가 끼면 다른 절로 번진 것이므로 제외하지 않는다.
        if !["한다", "있다", "없다", "아니한다"]
            .iter()
            .any(|v| span.contains(v))
        {
            return true;
        }
    }
    false
}

/// 7. duplicateDesignation · designationGap (조, 항, 호)
fn numbering(law: &LawDoc, out: &mut ScanOut) {
    let d = &law.doc;
    // 폐지령 사본(`제0조` 하나뿐인 판 미일치 파일)은 번호 건너뜀으로 잡지 않는다.
    if !law.edition_match && d.articles.len() == 1 && d.articles[0].num == Num::new(0, 0) {
        return;
    }
    let mut seen: HashSet<Num> = HashSet::new();
    let mut prev = Num::new(0, 0);
    for a in &d.articles {
        let idx = a.line.saturating_sub(1);
        if !seen.insert(a.num) {
            let ev = json!({"dupArticle": a.num.jo(), "level": "조", "edition_match": law.edition_match});
            out.cands
                .push(cand(Kind::DuplicateDesignation, law, idx, a.num.jo(), ev));
        } else if let Some((why, expected)) = seq_issue(prev, a.num) {
            let ev = json!({
                "before": prev.jo(),
                "after": a.num.jo(),
                "expected": expected.jo(),
                "reason": why,
                "level": "조",
                "edition_match": law.edition_match,
            });
            out.cands
                .push(cand(Kind::DesignationGap, law, idx, a.num.jo(), ev));
        }
        prev = a.num;
        if a.deleted {
            continue;
        }
        let paras: Vec<(Num, usize)> = a
            .paras
            .iter()
            .map(|x| (Num::new(x.num, 0), x.line))
            .collect();
        seq_check(law, a, "항", &paras, out);
        let items: Vec<(Num, usize)> = a.items.iter().map(|x| (x.num, x.line)).collect();
        seq_check(law, a, "호", &items, out);
        for pa in &a.paras {
            let items: Vec<(Num, usize)> = pa.items.iter().map(|x| (x.num, x.line)).collect();
            seq_check(law, a, "호", &items, out);
        }
    }
}

fn seq_check(law: &LawDoc, a: &Article, level: &str, seq: &[(Num, usize)], out: &mut ScanOut) {
    let label = |n: Num| {
        if level == "항" {
            format!("제{}항", n.main)
        } else {
            n.ho()
        }
    };
    let mut seen: HashSet<Num> = HashSet::new();
    let mut prev = Num::new(0, 0);
    for &(n, line) in seq {
        let idx = line.saturating_sub(1);
        let target = format!("{}{}", a.num.jo(), label(n));
        if !seen.insert(n) {
            let ev =
                json!({"duplicate": target, "level": level, "edition_match": law.edition_match});
            out.cands
                .push(cand(Kind::DuplicateDesignation, law, idx, target, ev));
        } else if let Some((why, expected)) = seq_issue(prev, n) {
            let ev = json!({
                "before": label(prev),
                "after": label(n),
                "expected": label(expected),
                "reason": why,
                "level": level,
                "edition_match": law.edition_match,
            });
            out.cands
                .push(cand(Kind::DesignationGap, law, idx, target, ev));
        }
        prev = n;
    }
}

/// 6. missingList: 「다음 각 호」라고 했는데 그 항(또는 조) 아래 호가 없음.
fn missing_list(law: &LawDoc, out: &mut ScanOut) {
    for a in &law.doc.articles {
        if a.deleted {
            continue;
        }
        if let Some(l) = a.list_intro {
            if a.items.is_empty() && a.paras.is_empty() {
                let ev = json!({"intro": "다음 각 호", "items_below": 0, "edition_match": law.edition_match});
                out.cands.push(cand(
                    Kind::MissingList,
                    law,
                    l.saturating_sub(1),
                    a.num.jo(),
                    ev,
                ));
            }
        }
        for pa in &a.paras {
            let Some(l) = pa.list_intro else {
                continue;
            };
            if pa.deleted || !pa.items.is_empty() {
                continue;
            }
            let ev = json!({"intro": "다음 각 호", "items_below": 0, "edition_match": law.edition_match});
            let target = format!("{}제{}항", a.num.jo(), pa.num);
            out.cands.push(cand(
                Kind::MissingList,
                law,
                l.saturating_sub(1),
                target,
                ev,
            ));
        }
    }
}
