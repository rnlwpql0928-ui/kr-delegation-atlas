//! hrefs — 주택 법령 본칙의 구조·인용 결함 「불일치 후보」를 기계로 찾는다.
//! 결과는 원문 근거가 붙은 후보일 뿐 법적 판단이 아니다. 상태 기계 없음(한 번 읽고 한 번 쓴다).

#![forbid(unsafe_code)]

pub mod detect;
pub mod doc;
pub mod scan;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::doc::{art_label, art_path, dash, item_label, item_path, Doc};
use crate::scan::{Ctx, LineCtx, RefLoc};

pub const KINDS: [&str; 6] = [
    "missing_target",
    "deleted_target",
    "orphan_delegation",
    "number_words",
    "stale_agency",
    "stale_date",
];

const USAGE: &str = "쓰임: hrefs --legalize <kr 폴더> --bundle <bundle_counts.json> --out-dir <폴더> [--today YYYYMMDD] [--subset]";

#[derive(Debug)]
pub enum Error {
    Io { path: String, msg: String },
    FrontMatter { path: String, msg: String },
    Bundle(String),
    Family(String),
    Args(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, msg } => write!(f, "파일을 읽거나 쓸 수 없음: {path}: {msg}"),
            Error::FrontMatter { path, msg } => write!(f, "front matter 오류: {path}: {msg}"),
            Error::Bundle(m) => write!(f, "bundle 오류: {m}"),
            Error::Family(m) => write!(f, "법령 묶음 오류: {m}"),
            Error::Args(m) => write!(f, "인자 오류: {m}"),
        }
    }
}

impl std::error::Error for Error {}

fn io_err(p: &Path, e: std::io::Error) -> Error {
    Error::Io {
        path: p.display().to_string(),
        msg: e.to_string(),
    }
}

pub fn read_text(p: &Path) -> Result<String, Error> {
    std::fs::read_to_string(p).map_err(|e| io_err(p, e))
}

/// 법률 하나와 그 하위법령. 열쇠는 `폴더/파일`.
#[derive(Debug, Clone)]
pub struct Family {
    pub name: String,
    pub act: String,
    pub decrees: Vec<String>,
    pub rules: Vec<String>,
}

pub fn family(name: &str, act: &str, decrees: &[&str], rules: &[&str]) -> Family {
    Family {
        name: name.to_string(),
        act: act.to_string(),
        decrees: decrees.iter().map(|s| s.to_string()).collect(),
        rules: rules.iter().map(|s| s.to_string()).collect(),
    }
}

/// 중앙 주택 법령 묶음(오케 발주문의 표 그대로).
pub fn housing_families() -> Vec<Family> {
    let mut v = vec![
        family(
            "주택법",
            "주택법/법률.md",
            &["주택법/시행령.md", "주택건설기준등에관한규정/대통령령.md"],
            &[
                "주택법/시행규칙.md",
                "주택건설기준등에관한규칙/국토교통부령.md",
                "주택공급에관한규칙/국토교통부령.md",
                "공동주택분양가격의산정등에관한규칙/국토교통부령.md",
            ],
        ),
        family(
            "공동주택관리법",
            "공동주택관리법/법률.md",
            &["공동주택관리법/시행령.md"],
            &[
                "공동주택관리법/시행규칙.md",
                "공동주택층간소음의범위와기준에관한규칙/국토교통부령.md",
            ],
        ),
        family(
            "주택임대차보호법",
            "주택임대차보호법/법률.md",
            &["주택임대차보호법/시행령.md"],
            &[],
        ),
    ];
    for f in [
        "도시및주거환경정비법",
        "공인중개사법",
        "부동산거래신고등에관한법률",
        "재건축초과이익환수에관한법률",
        "빈집및소규모주택정비에관한특례법",
        "민간임대주택에관한특별법",
        "공공주택특별법",
    ] {
        let act = format!("{f}/법률.md");
        let dec = format!("{f}/시행령.md");
        let rule = format!("{f}/시행규칙.md");
        v.push(family(f, &act, &[dec.as_str()], &[rule.as_str()]));
    }
    v
}

/// 정부조직법: 시행일자, 본칙 글, 부칙 글.
#[derive(Debug, Clone)]
pub struct Gov {
    pub date: String,
    pub body: String,
    pub buchik: String,
}

#[derive(Debug, Deserialize)]
struct Bundle {
    records: Vec<Record>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Record {
    pub id: String,
    pub folder: String,
    pub file: String,
    #[serde(default)]
    pub articles_total: Option<usize>,
    #[serde(default)]
    pub articles_deleted_list: Vec<String>,
    #[serde(default)]
    pub articles_empty_body_list: Vec<String>,
}

pub struct Corpus {
    pub docs: Vec<Doc>,
    pub records: Vec<Record>,
    pub gov: Gov,
}

/// bundle 목록의 파일과 `<kr>/정부조직법/법률.md`를 읽는다. 하나라도 없으면 그 경로를 담은 오류.
pub fn load(kr: &Path, bundle: &Path) -> Result<Corpus, Error> {
    let text = read_text(bundle)?;
    let b: Bundle = serde_json::from_str(&text)
        .map_err(|e| Error::Bundle(format!("{}: {e}", bundle.display())))?;
    if b.records.is_empty() {
        return Err(Error::Bundle(format!(
            "{}: records가 비어 있음",
            bundle.display()
        )));
    }
    let mut docs = Vec::with_capacity(b.records.len());
    for r in &b.records {
        let p = kr.join(&r.folder).join(&r.file);
        let t = read_text(&p)?;
        docs.push(Doc::parse(&format!("{}/{}", r.folder, r.file), &r.id, &t)?);
    }
    let gp = kr.join("정부조직법").join("법률.md");
    let gt = read_text(&gp)?;
    let (date, body, buchik) = doc::split_body("정부조직법/법률.md", &gt)?;
    Ok(Corpus {
        docs,
        records: b.records,
        gov: Gov { date, body, buchik },
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub cand_id: String,
    pub kind: String,
    pub node_id: String,
    pub file: String,
    pub line: usize,
    pub evidence: String,
    pub target: String,
    pub version_note: String,
    pub method: String,
    pub human_checked: bool,
    pub family: String,
    /// 읽는 사람이 알아야 할 단서(비면 출력하지 않음)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct RefStats {
    pub total: usize,
    pub resolved: usize,
    pub unresolved_abbrev: usize,
    pub external_skipped: usize,
    pub quoted_law: usize,
    pub other_law: usize,
    pub gateun_skipped: usize,
    pub buchik_skipped: usize,
    pub in_quote_skipped: usize,
    pub old_law_skipped: usize,
}

pub struct Report {
    pub candidates: Vec<Candidate>,
    pub summary: serde_json::Value,
}

#[allow(clippy::too_many_arguments)]
fn cand(
    kind: &str,
    node_id: String,
    family: &str,
    file: &str,
    line: usize,
    evidence: String,
    target: String,
    version_note: String,
) -> Candidate {
    Candidate {
        cand_id: format!("{kind}|{node_id}|{target}"),
        kind: kind.to_string(),
        node_id,
        file: file.to_string(),
        line,
        evidence,
        target,
        version_note,
        method: "기계 검사".to_string(),
        human_checked: false,
        family: family.to_string(),
        note: String::new(),
    }
}

/// 원문 줄(앞뒤 공백만 뺌)을 200자 안으로. 길면 찾은 곳 둘레를 그대로 자른다.
pub fn evidence(line: &str, col: usize) -> String {
    let lead = line.chars().take_while(|c| c.is_whitespace()).count();
    let t: Vec<char> = line.trim().chars().collect();
    if t.len() <= 200 {
        return t.iter().collect();
    }
    let col = col.saturating_sub(lead);
    let start = col.saturating_sub(60).min(t.len() - 200);
    t[start..start + 200].iter().collect()
}

fn vnote(citing: &str, target: &str) -> String {
    if citing != target {
        format!("version_lag: {} vs {}", dash(citing), dash(target))
    } else {
        String::new()
    }
}

fn ref_node(t: &Doc, r: &RefLoc) -> String {
    let mut tail = match (r.para, r.item) {
        (Some(p), Some(i)) => format!("-{p}-{}", item_path(i)),
        (Some(p), None) => format!("-{p}"),
        (None, Some(i)) => format!("-0-{}", item_path(i)),
        (None, None) => String::new(),
    };
    if let Some(mk) = r.subitem {
        tail.push('-');
        tail.push(mk);
    }
    format!("{}#{}{}", t.doc_id, art_path(r.art), tail)
}

fn ref_label(r: &RefLoc) -> String {
    let mut s = art_label(r.art);
    if let Some(p) = r.para {
        s.push_str(&format!("제{p}항"));
    }
    if let Some(i) = r.item {
        s.push_str(&item_label(i));
    }
    if let Some(mk) = r.subitem {
        s.push(mk);
        s.push('목');
    }
    s
}

fn norm_art(s: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() {
            cur.push(ch);
        } else if !cur.is_empty() {
            parts.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    parts.join("_")
}

/// 내 조문 수·삭제(본문 없음 포함) 목록을 bundle 숫자와 맞춰 본다(파서 검산).
fn parser_check(docs: &[Doc], records: &[Record]) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    for (d, r) in docs.iter().zip(records) {
        let total = d.articles.len();
        let mine: BTreeSet<String> = d
            .articles
            .iter()
            .filter(|(_, a)| a.deleted)
            .map(|(k, _)| art_path(*k))
            .collect();
        let theirs: BTreeSet<String> = r
            .articles_deleted_list
            .iter()
            .chain(r.articles_empty_body_list.iter())
            .map(|s| norm_art(s))
            .collect();
        let total_ok = r.articles_total.is_none_or(|t| t == total);
        if !total_ok || mine != theirs {
            out.push(json!({
                "file": d.key,
                "articles_total_mine": total,
                "articles_total_bundle": r.articles_total,
                "deleted_only_mine": mine.difference(&theirs).collect::<Vec<_>>(),
                "deleted_only_bundle": theirs.difference(&mine).collect::<Vec<_>>(),
            }));
        }
    }
    out
}

/// `bundle`에 실제 실린 파일만 남긴 묶음 목록(`--subset` 회귀 시험용).
pub fn filter_families(corpus: &Corpus, families: &[Family]) -> Vec<Family> {
    let keys: BTreeSet<&str> = corpus.docs.iter().map(|d| d.key.as_str()).collect();
    let mut out = Vec::new();
    for f in families {
        let has_act = keys.contains(f.act.as_str());
        let decrees: Vec<String> = f
            .decrees
            .iter()
            .filter(|k| keys.contains(k.as_str()))
            .cloned()
            .collect();
        let rules: Vec<String> = f
            .rules
            .iter()
            .filter(|k| keys.contains(k.as_str()))
            .cloned()
            .collect();
        if has_act || !decrees.is_empty() || !rules.is_empty() {
            out.push(Family {
                name: f.name.clone(),
                act: if has_act {
                    f.act.clone()
                } else {
                    String::new()
                },
                decrees,
                rules,
            });
        }
    }
    out
}

/// 줄 안의 `phrase` 위치가 괄호 `(...)` 안의 정의문(`…을 말한다` / `…를 말한다`) 안에 있는지 본다.
fn is_parenthetical_def(line: &str, phrase: &str) -> bool {
    let Some(pos) = line.find(phrase) else {
        return false;
    };
    let mut depth = 0i32;
    let mut open_byte = None;
    for (b, ch) in line.char_indices() {
        if b == pos {
            break;
        }
        match ch {
            '(' => {
                if depth == 0 {
                    open_byte = Some(b);
                }
                depth += 1;
            }
            ')' => {
                depth = (depth - 1).max(0);
                if depth == 0 {
                    open_byte = None;
                }
            }
            _ => {}
        }
    }
    if depth <= 0 {
        return false;
    }
    let Some(ob) = open_byte else { return false };
    let rest = &line[ob..];
    let mut d = 0i32;
    let mut close_byte = rest.len();
    for (b, ch) in rest.char_indices() {
        match ch {
            '(' => d += 1,
            ')' => {
                d -= 1;
                if d == 0 {
                    close_byte = b;
                    break;
                }
            }
            _ => {}
        }
    }
    let inner = &rest[..close_byte];
    inner.contains("을 말한다") || inner.contains("를 말한다")
}

/// 모든 검사를 돌려 후보와 요약을 만든다. `today`는 YYYYMMDD.
pub fn analyze(corpus: &Corpus, families: &[Family], today: u32) -> Result<Report, Error> {
    let docs = &corpus.docs;
    let by_key: BTreeMap<&str, &Doc> = docs.iter().map(|d| (d.key.as_str(), d)).collect();
    let mut fam_of: BTreeMap<&str, &Family> = BTreeMap::new();
    for f in families {
        let act_iter = (!f.act.is_empty()).then_some(&f.act);
        for k in act_iter
            .into_iter()
            .chain(f.decrees.iter())
            .chain(f.rules.iter())
        {
            if !by_key.contains_key(k.as_str()) {
                return Err(Error::Family(format!("{}: bundle에 없는 파일 {k}", f.name)));
            }
            fam_of.insert(k.as_str(), f);
        }
    }
    let titles: BTreeMap<String, String> = docs
        .iter()
        .map(|d| (doc::norm(&d.title), d.key.clone()))
        .collect();
    let gov_now = detect::gov_tokens(&corpus.gov.body);
    let gov_old = detect::gov_tokens(&corpus.gov.buchik);
    let mut stats = RefStats::default();
    let mut found: Vec<Candidate> = Vec::new();
    let mut cited: BTreeSet<(String, (u32, u32), String)> = BTreeSet::new();
    let mut agencies: BTreeMap<String, (&'static str, usize)> = BTreeMap::new();
    let mut unresolved_files: BTreeMap<String, usize> = BTreeMap::new();

    for d in docs {
        let fam = fam_of.get(d.key.as_str()).copied();
        let fam_name = fam.map_or("-", |f| f.name.as_str());
        let defs = doc::definitions(d, &titles);
        let cx = LineCtx {
            defs: &defs,
            titles: &titles,
            family_act: fam.map(|f| f.act.as_str()),
        };
        for (idx, loc) in d.line_loc.iter().enumerate() {
            let Some(loc) = loc else { continue };
            let Some(line) = d.lines.get(idx) else {
                continue;
            };
            let node = d.node_id(*loc);
            for r in scan::scan_line(line, &cx) {
                stats.total += 1;
                let target = match &r.ctx {
                    Ctx::SelfDoc => {
                        stats.resolved += 1;
                        Some(d.key.clone())
                    }
                    Ctx::Abbrev(k) => {
                        stats.resolved += 1;
                        if k != &d.key {
                            cited.insert((k.clone(), r.art, d.key.clone()));
                        }
                        Some(k.clone())
                    }
                    Ctx::Quoted(k) => {
                        stats.external_skipped += 1;
                        stats.quoted_law += 1;
                        if let Some(k) = k {
                            if k != &d.key {
                                cited.insert((k.clone(), r.art, d.key.clone()));
                            }
                        }
                        None
                    }
                    Ctx::OtherLaw => {
                        stats.external_skipped += 1;
                        stats.other_law += 1;
                        None
                    }
                    Ctx::GateunSkip => {
                        stats.external_skipped += 1;
                        stats.gateun_skipped += 1;
                        None
                    }
                    Ctx::Unresolved => {
                        stats.unresolved_abbrev += 1;
                        *unresolved_files.entry(d.key.clone()).or_default() += 1;
                        None
                    }
                    Ctx::Buchik => {
                        stats.buchik_skipped += 1;
                        None
                    }
                    Ctx::InQuote => {
                        stats.in_quote_skipped += 1;
                        None
                    }
                    Ctx::OldLaw => {
                        stats.old_law_skipped += 1;
                        None
                    }
                };
                let Some(tk) = target else { continue };
                let Some(t) = by_key.get(tk.as_str()).copied() else {
                    continue;
                };
                let (kind, unit) = match detect::check_target(t, &r) {
                    detect::Check::Ok => continue,
                    detect::Check::Missing(u) => ("missing_target", u),
                    detect::Check::Deleted(u) => ("deleted_target", u),
                };
                let tgt = format!(
                    "{} 「{}」 {} [{}]",
                    ref_node(t, &r),
                    t.title,
                    ref_label(&r),
                    unit
                );
                let mut cd = cand(
                    kind,
                    node.clone(),
                    fam_name,
                    &d.key,
                    idx + 1,
                    evidence(line, r.col),
                    tgt,
                    vnote(&d.ef_date, &t.ef_date),
                );
                if r.after_external {
                    cd.note = scan::NOTE_AFTER_EXTERNAL.to_string();
                }
                found.push(cd);
            }
            for (col, desc) in detect::number_words(line) {
                found.push(cand(
                    "number_words",
                    node.clone(),
                    fam_name,
                    &d.key,
                    idx + 1,
                    evidence(line, col),
                    desc,
                    String::new(),
                ));
            }
            let stripped = detect::strip_tags(line);
            for (col, date) in detect::stale_dates(&stripped, today) {
                found.push(cand(
                    "stale_date",
                    node.clone(),
                    fam_name,
                    &d.key,
                    idx + 1,
                    evidence(line, col),
                    format!("date:{date}"),
                    String::new(),
                ));
            }
            for (col, name) in detect::agency_tokens(&stripped) {
                let status = detect::agency_status(&name, &gov_now, &gov_old);
                let e = agencies.entry(name.clone()).or_insert((status, 0));
                e.1 += 1;
                if status == "former" || status == "unknown" {
                    let why = if status == "former" {
                        "정부조직법 부칙에만 나옴(옛 이름)"
                    } else {
                        "정부조직법에 없음"
                    };
                    found.push(cand(
                        "stale_agency",
                        node.clone(),
                        fam_name,
                        &d.key,
                        idx + 1,
                        evidence(line, col),
                        format!(
                            "agency:{name} ({why}; 정부조직법 {} 본칙 기준)",
                            dash(&corpus.gov.date)
                        ),
                        vnote(&d.ef_date, &corpus.gov.date),
                    ));
                }
            }
        }
    }

    let mut delegations_checked = 0usize;
    let mut delegations_matched_by_title = 0usize;
    let mut delegations_matched_by_parent_ref = 0usize;
    let mut delegations_parenthetical_skipped = 0usize;
    for f in families {
        let act = (!f.act.is_empty())
            .then(|| by_key.get(f.act.as_str()).copied())
            .flatten();
        let mut checks: Vec<(&Doc, &str, &[String])> = Vec::new();
        if let Some(act_doc) = act {
            checks.push((act_doc, "대통령령", f.decrees.as_slice()));
            checks.push((act_doc, "국토교통부령", f.rules.as_slice()));
        }
        for dk in &f.decrees {
            if let Some(d) = by_key.get(dk.as_str()).copied() {
                checks.push((d, "국토교통부령", f.rules.as_slice()));
            }
        }
        for (src, form, targets) in checks {
            if targets.is_empty() {
                continue;
            }
            let defs = doc::definitions(src, &titles);
            let cx = LineCtx {
                defs: &defs,
                titles: &titles,
                family_act: (!f.act.is_empty()).then_some(f.act.as_str()),
            };
            let tdocs: Vec<&Doc> = targets
                .iter()
                .filter_map(|t| by_key.get(t.as_str()).copied())
                .collect();
            let target_titles: Vec<String> = tdocs
                .iter()
                .flat_map(|td| {
                    td.articles
                        .values()
                        .filter(|a| !a.deleted && !a.title.is_empty())
                        .map(|a| doc::norm_title(&a.title))
                })
                .filter(|t| t.chars().count() >= 3)
                .collect();
            let strict = format!("{form}으로 정하");
            let wide = format!("{form}으로 정한");
            let mut seen: BTreeSet<((u32, u32), u32)> = BTreeSet::new();
            for (idx, loc) in src.line_loc.iter().enumerate() {
                let Some(loc) = loc else { continue };
                let Some(line) = src.lines.get(idx) else {
                    continue;
                };
                let phrase = if line.contains(strict.as_str()) {
                    strict.as_str()
                } else if line.contains(wide.as_str()) {
                    wide.as_str()
                } else {
                    continue;
                };
                if !seen.insert((loc.art, loc.para)) {
                    continue;
                }
                delegations_checked += 1;
                if is_parenthetical_def(line, phrase) {
                    delegations_parenthetical_skipped += 1;
                    continue;
                }
                if targets
                    .iter()
                    .any(|t| cited.contains(&(src.key.clone(), loc.art, t.clone())))
                {
                    continue;
                }
                let src_title = src
                    .articles
                    .get(&loc.art)
                    .map(|a| doc::norm_title(&a.title))
                    .unwrap_or_default();
                let line_norm = doc::norm(line);
                let title_matched = (!src_title.is_empty()
                    && src_title.chars().count() >= 3
                    && target_titles.iter().any(|tt| tt == &src_title))
                    || target_titles
                        .iter()
                        .any(|tt| tt.chars().count() >= 5 && line_norm.contains(tt.as_str()));
                if title_matched {
                    delegations_matched_by_title += 1;
                    continue;
                }
                // 시행령→시행규칙 위임 또는 과태료·벌칙 조항에서 같은 줄에 명시한 법률 조문을 하위 법령이 직접 인용해 채운 경우
                let is_decree_to_rule = src.kind == "decree";
                let is_penalty = src_title.contains("과태료") || src_title.contains("벌칙");
                if (is_decree_to_rule || is_penalty) && !f.act.is_empty() {
                    let parent_cited = scan::scan_line(line, &cx).into_iter().any(|r| {
                        let ref_is_act = match &r.ctx {
                            Ctx::Abbrev(k) => k == &f.act,
                            Ctx::SelfDoc if src.key == f.act && r.art != loc.art => true,
                            _ => false,
                        };
                        ref_is_act
                            && targets
                                .iter()
                                .any(|t| cited.contains(&(f.act.clone(), r.art, t.clone())))
                    });
                    if parent_cited {
                        delegations_matched_by_parent_ref += 1;
                        continue;
                    }
                }
                let ids: Vec<&str> = tdocs.iter().map(|x| x.doc_id.as_str()).collect();
                let lags: Vec<String> = tdocs
                    .iter()
                    .map(|x| vnote(&src.ef_date, &x.ef_date))
                    .filter(|s| !s.is_empty())
                    .collect();
                let col = line.find(phrase).map_or(0, |b| line[..b].chars().count());
                let widened = if phrase == wide.as_str() {
                    " (넓힌 문구)"
                } else {
                    ""
                };
                let tgt = format!(
                    "'{phrase}'{widened} 위임인데 하위법령 본칙에 {} 인용 없음: {}",
                    art_label(loc.art),
                    ids.join(",")
                );
                found.push(cand(
                    "orphan_delegation",
                    src.node_id(*loc),
                    f.name.as_str(),
                    &src.key,
                    idx + 1,
                    evidence(line, col),
                    tgt,
                    lags.join("; "),
                ));
            }
        }
    }

    let mut uniq: BTreeMap<String, Candidate> = BTreeMap::new();
    for c in found {
        uniq.entry(c.cand_id.clone()).or_insert(c);
    }
    let mut list: Vec<Candidate> = uniq.into_values().collect();
    list.sort_by(|a, b| {
        (a.file.as_str(), a.line, a.kind.as_str(), a.cand_id.as_str()).cmp(&(
            b.file.as_str(),
            b.line,
            b.kind.as_str(),
            b.cand_id.as_str(),
        ))
    });

    let mut by_kind: BTreeMap<String, usize> = KINDS.iter().map(|k| (k.to_string(), 0)).collect();
    let mut by_family: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for c in &list {
        *by_kind.entry(c.kind.clone()).or_default() += 1;
        *by_family
            .entry(c.family.clone())
            .or_default()
            .entry(c.kind.clone())
            .or_default() += 1;
    }
    let mut notes_by_kind: BTreeMap<String, usize> = BTreeMap::new();
    for c in list.iter().filter(|c| !c.note.is_empty()) {
        *notes_by_kind.entry(c.kind.clone()).or_default() += 1;
    }
    let agency_list: Vec<serde_json::Value> = agencies
        .iter()
        .map(|(n, (s, cnt))| json!({"name": n, "status": s, "mentions": cnt}))
        .collect();
    let summary = json!({
        "tool": "hrefs",
        "version": env!("CARGO_PKG_VERSION"),
        "method": "기계 검사",
        "today": today,
        "files": docs.len(),
        "candidates_total": list.len(),
        "counts_by_kind": by_kind,
        "candidates_with_note_by_kind": notes_by_kind,
        "counts_by_family": by_family,
        "references": stats,
        "unresolved_abbrev_by_file": unresolved_files,
        "delegations_checked": delegations_checked,
        "delegations_matched_by_title": delegations_matched_by_title,
        "delegations_matched_by_parent_ref": delegations_matched_by_parent_ref,
        "delegations_parenthetical_skipped": delegations_parenthetical_skipped,
        "gov_org_law": {
            "file": "정부조직법/법률.md",
            "시행일자": dash(&corpus.gov.date),
            "body_tokens": gov_now.len(),
        },
        "agency_names_checked": agency_list,
        "parser_check_vs_bundle": parser_check(docs, &corpus.records),
        "notes": [
            "본칙만 본다: `## 부칙` 줄부터 끝까지 뺀다.",
            "references.total은 범위를 펼친 뒤 개수. external_skipped = quoted_law + other_law + gateun_skipped.",
            "「…」 바로 뒤 인용은 missing/deleted 검사에서 뺀다. 다만 묶음 안 법령이면 위임 인용(orphan_delegation)에는 센다.",
            "orphan_delegation은 '정하'(발주 문구)와 '정한'(넓힌 문구, target에 표시)을 모두 본다.",
            "범위(부터…까지) 중간 번호는 없음만 보고 삭제는 보지 않는다.",
            "references.old_law_skipped: `종전의 「…」`·`종전의 제N조` 구와 거기에 및·또는으로 나란히 이어진 맨 인용(옛 법령을 일부러 가리킴). external_skipped에 넣지 않는다.",
            "앞 인용 바로 뒤 괄호 안 인용은 괄호가 닫힌 뒤 앞 인용 목록을 끊지 않는다. `(제M조…에서 준용하는 경우를 포함한다)`는 앞 인용과 같은 법령으로 본다.",
            "note '바깥 법령 뒤 「같은 법」 없이 이어진 인용': 같은 문장 앞에 바깥 법령 인용이 있고 접속어 뒤 맨 `제N조`를 이 문서로 푼 후보. 원문을 사람이 볼 것.",
            "stale_agency: 정부조직법 본칙에 없는 이름. former = 부칙에만 나옴, unknown = 어디에도 없음. 지방·본부·지부·교육청·사무처 꼴, `ㆍ`로 묶은 이름(시ㆍ도경찰청), 구청·경찰청(지방) 꼴은 excluded. 정부조직법 본칙에 있으면 먼저 current. `X부령 제N호`(번호로 가리킨 옛 부령)는 이름으로 세지 않는다.",
            "후보는 기계 검사 결과일 뿐 법적 결론이 아니다(human_checked false)."
        ],
    });
    Ok(Report {
        candidates: list,
        summary,
    })
}

fn write_atomic(path: &Path, content: &str) -> Result<(), Error> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, content).map_err(|e| io_err(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| io_err(path, e))
}

pub fn write_outputs(rep: &Report, out: &Path) -> Result<(PathBuf, PathBuf), Error> {
    std::fs::create_dir_all(out).map_err(|e| io_err(out, e))?;
    let mut jsonl = String::new();
    for c in &rep.candidates {
        let s = serde_json::to_string(c).map_err(|e| Error::Io {
            path: "h2_candidates.jsonl".to_string(),
            msg: e.to_string(),
        })?;
        jsonl.push_str(&s);
        jsonl.push('\n');
    }
    let sum = serde_json::to_string_pretty(&rep.summary).map_err(|e| Error::Io {
        path: "h2_summary.json".to_string(),
        msg: e.to_string(),
    })?;
    let p1 = out.join("h2_candidates.jsonl");
    let p2 = out.join("h2_summary.json");
    write_atomic(&p1, &jsonl)?;
    write_atomic(&p2, &(sum + "\n"))?;
    Ok((p1, p2))
}

pub fn civil_from_days(z: i64) -> u32 {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y * 10_000 + m * 100 + d) as u32
}

/// 한국 시각 기준 오늘(YYYYMMDD).
pub fn today_kst() -> u32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    civil_from_days(((secs + 9 * 3600) / 86_400) as i64)
}

fn parse_day(s: &str) -> Result<u32, Error> {
    let bad = || Error::Args(format!("--today 꼴이 이상함: {s}"));
    if s.len() != 8 || !s.chars().all(|c| c.is_ascii_digit()) {
        return Err(bad());
    }
    let v: u32 = s.parse().map_err(|_| bad())?;
    if !(1..=12).contains(&(v / 100 % 100)) || !(1..=31).contains(&(v % 100)) {
        return Err(bad());
    }
    Ok(v)
}

pub fn cli(args: &[String]) -> Result<String, Error> {
    let mut legalize: Option<PathBuf> = None;
    let mut bundle: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut today: Option<u32> = None;
    let mut subset = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or_else(|| Error::Args(format!("{a} 뒤에 값이 없음")))
        };
        match a.as_str() {
            "--legalize" => legalize = Some(PathBuf::from(value()?)),
            "--bundle" => bundle = Some(PathBuf::from(value()?)),
            "--out-dir" => out = Some(PathBuf::from(value()?)),
            "--today" => today = Some(parse_day(&value()?)?),
            "--subset" => subset = true,
            "-h" | "--help" => return Ok(USAGE.to_string()),
            other => return Err(Error::Args(format!("모르는 인자 {other}\n{USAGE}"))),
        }
    }
    let need =
        |o: Option<PathBuf>, n: &str| o.ok_or_else(|| Error::Args(format!("{n} 필요\n{USAGE}")));
    let legalize = need(legalize, "--legalize")?;
    let bundle = need(bundle, "--bundle")?;
    let out = need(out, "--out-dir")?;
    let corpus = load(&legalize, &bundle)?;
    let all_fams = housing_families();
    let fams = if subset {
        filter_families(&corpus, &all_fams)
    } else {
        all_fams
    };
    let rep = analyze(&corpus, &fams, today.unwrap_or_else(today_kst))?;
    let (p1, p2) = write_outputs(&rep, &out)?;
    Ok(format!(
        "후보 {}건 → {} , {}",
        rep.candidates.len(),
        p1.display(),
        p2.display()
    ))
}
