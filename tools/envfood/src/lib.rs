#![forbid(unsafe_code)]

pub mod detect;
pub mod html;
pub mod id;
pub mod json;
pub mod scan;
pub mod sha256;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::html::{definitions, norm, norm_title, parse_html_doc_with_family, ArtNo, Doc, ItemNo};
use crate::id::{format_node_id, is_valid_sha256, validate_node_id};
use crate::scan::{scan_line, Ctx, LineCtx, RefLoc};

#[derive(Debug, Clone)]
pub struct ManifestEntry {
    pub key: String,
    pub doc_id: String,
    pub kind: String,
    pub law_id: String,
    pub mst: String,
    pub ef_yd: String,
    pub title: String,
    pub family: String,
    pub rule_form: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct GovDoc {
    pub ef_yd: String,
    pub body: String,
    pub buchik: String,
}

#[derive(Debug, Clone)]
pub struct Corpus {
    pub docs: Vec<Doc>,
    pub gov: GovDoc,
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub id: String,
    pub cand_id: String,
    pub kind: String,
    pub family: String,
    pub node_id: String,
    pub file: String,
    pub line: usize,
    pub source_sha256: String,
    pub evidence: String,
    pub target: String,
    pub target_node_id: Option<String>,
    pub version_note: String,
    pub method: String,
    pub human_checked: bool,
    pub model_reviewed: bool,
}

#[derive(Debug, Default, Clone)]
pub struct RefStats {
    pub total: usize,
    pub resolved: usize,
    pub unresolved_abbrev: usize,
    pub external_skipped: usize,
    pub buchik_skipped: usize,
    pub in_quote_skipped: usize,
    pub old_law_skipped: usize,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub candidates: Vec<Candidate>,
    pub stats: RefStats,
    pub by_kind: BTreeMap<String, usize>,
    pub by_file: BTreeMap<String, usize>,
}

pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create_dir_all {}: {e}", parent.display()))?;
        }
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp_path = PathBuf::from(tmp);
    std::fs::write(&tmp_path, text.as_bytes())
        .map_err(|e| format!("write {}: {e}", tmp_path.display()))?;
    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("rename {} -> {}: {e}", tmp_path.display(), path.display()))?;
    Ok(())
}

pub fn load_manifest(manifest_path: &Path) -> Result<Vec<ManifestEntry>, String> {
    let text = std::fs::read_to_string(manifest_path)
        .map_err(|e| format!("read {}: {e}", manifest_path.display()))?;
    let val = json::parse(&text).map_err(|e| format!("parse {}: {e}", manifest_path.display()))?;
    let base_dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let arr = val
        .get("laws")
        .and_then(|v| v.as_arr())
        .ok_or_else(|| format!("{}: missing 'laws' array", manifest_path.display()))?;
    if arr.is_empty() {
        return Err(format!(
            "{}: 'laws' array is empty",
            manifest_path.display()
        ));
    }
    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let req = |k: &str| -> Result<String, String> {
            item.get(k)
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .ok_or_else(|| format!("manifest laws[{idx}] missing '{k}'"))
        };
        let raw_path = req("path")?;
        let p = PathBuf::from(&raw_path);
        let resolved_path = if p.is_absolute() { p } else { base_dir.join(p) };
        out.push(ManifestEntry {
            key: req("key")?,
            doc_id: req("doc_id")?,
            kind: req("kind")?,
            law_id: req("law_id")?,
            mst: req("mst")?,
            ef_yd: req("ef_yd")?,
            title: req("title")?,
            family: item
                .get("family")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| req("title").unwrap_or_default()),
            rule_form: item
                .get("rule_form")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_default(),
            path: resolved_path,
        });
    }
    Ok(out)
}

pub fn load_gov_html(path: &Path, ef_yd: &str) -> Result<GovDoc, String> {
    let raw = std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let s = String::from_utf8_lossy(&raw);
    let (main_html, buchik_html, _) = html::split_sections(&s);
    let body = html::html_to_clean_lines(main_html).join("\n");
    let buchik = html::html_to_clean_lines(buchik_html).join("\n");
    Ok(GovDoc {
        ef_yd: ef_yd.to_string(),
        body,
        buchik,
    })
}

pub fn load_corpus(entries: &[ManifestEntry], gov: GovDoc) -> Result<Corpus, String> {
    let mut docs = Vec::with_capacity(entries.len());
    for e in entries {
        let bytes =
            std::fs::read(&e.path).map_err(|err| format!("read {}: {err}", e.path.display()))?;
        let doc = parse_html_doc_with_family(
            &e.key,
            &e.doc_id,
            &e.kind,
            &e.law_id,
            &e.mst,
            &e.ef_yd,
            &e.title,
            &e.family,
            &e.rule_form,
            &bytes,
        )?;
        docs.push(doc);
    }
    Ok(Corpus { docs, gov })
}

fn dash_date(ef: &str) -> String {
    if ef.len() == 8 && ef.bytes().all(|b| b.is_ascii_digit()) {
        format!("{}-{}-{}", &ef[0..4], &ef[4..6], &ef[6..8])
    } else {
        ef.to_string()
    }
}

fn vnote(a: &str, b: &str) -> String {
    if a != b {
        format!("version_lag: {} vs {}", dash_date(a), dash_date(b))
    } else {
        String::new()
    }
}

fn art_label(a: ArtNo) -> String {
    if a.1 == 0 {
        format!("제{}조", a.0)
    } else {
        format!("제{}조의{}", a.0, a.1)
    }
}

fn item_label(i: ItemNo) -> String {
    if i.1 == 0 {
        format!("제{}호", i.0)
    } else {
        format!("제{}호의{}", i.0, i.1)
    }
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

pub fn evidence_slice(line: &str, _col: usize) -> String {
    line.trim().to_string()
}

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
    let Some(ob) = open_byte else {
        return false;
    };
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

pub fn analyze(corpus: &Corpus, today: u32, check_delegation: bool) -> Result<Report, String> {
    let by_key: BTreeMap<&str, &Doc> = corpus.docs.iter().map(|d| (d.key.as_str(), d)).collect();
    let mut titles: BTreeMap<String, String> = BTreeMap::new();
    let mut act_by_fam: BTreeMap<String, String> = BTreeMap::new();
    let mut decrees_by_fam: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut rules_by_fam: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut rule_form_by_fam: BTreeMap<String, String> = BTreeMap::new();
    let mut families: BTreeSet<String> = BTreeSet::new();

    for d in &corpus.docs {
        titles.insert(norm(&d.title), d.key.clone());
        families.insert(d.family.clone());
        if !d.rule_form.is_empty() {
            rule_form_by_fam
                .entry(d.family.clone())
                .or_insert_with(|| d.rule_form.clone());
        }
        match d.kind.as_str() {
            "act" => {
                act_by_fam
                    .entry(d.family.clone())
                    .or_insert_with(|| d.key.clone());
            }
            "decree" => decrees_by_fam
                .entry(d.family.clone())
                .or_default()
                .push(d.key.clone()),
            "rule" => rules_by_fam
                .entry(d.family.clone())
                .or_default()
                .push(d.key.clone()),
            _ => {}
        }
    }

    let gov_now = detect::gov_tokens(&corpus.gov.body);
    let gov_old = detect::gov_old_tokens(&corpus.gov.buchik);

    let mut stats = RefStats::default();
    let mut found: Vec<Candidate> = Vec::new();
    let mut cited: BTreeSet<(String, ArtNo, String)> = BTreeSet::new();

    for d in &corpus.docs {
        if !is_valid_sha256(&d.source_sha256) {
            return Err(format!("invalid source_sha256 for {}", d.key));
        }
        let fam_act = act_by_fam.get(&d.family).map(String::as_str);
        let fam_decrees = decrees_by_fam.get(&d.family);
        let mut defs = definitions(d, &titles);
        if d.kind != "act" {
            if let Some(ak) = fam_act {
                defs.entry("법".to_string())
                    .or_insert_with(|| Some(ak.to_string()));
            }
        }
        if d.kind == "rule" {
            if let Some(dk) = fam_decrees.and_then(|v| v.first()) {
                defs.entry("영".to_string())
                    .or_insert_with(|| Some(dk.clone()));
            }
        }
        let cx = LineCtx {
            defs: &defs,
            titles: &titles,
            family_act: fam_act,
        };

        for (idx, loc_opt) in d.line_loc.iter().enumerate() {
            let Some(loc) = loc_opt else { continue };
            let Some(line) = d.lines.get(idx) else {
                continue;
            };
            let node_id = d.node_id(*loc)?;
            let stripped = detect::strip_revision_tags(line);

            for r in scan_line(&stripped, &cx) {
                stats.total += 1;
                let target_key = match &r.ctx {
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
                    Ctx::Quoted(Some(k)) => {
                        stats.resolved += 1;
                        if k != &d.key {
                            cited.insert((k.clone(), r.art, d.key.clone()));
                        }
                        Some(k.clone())
                    }
                    Ctx::Quoted(None) | Ctx::OtherLaw | Ctx::GateunSkip => {
                        stats.external_skipped += 1;
                        None
                    }
                    Ctx::Unresolved => {
                        stats.unresolved_abbrev += 1;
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
                let Some(tk) = target_key else { continue };
                let Some(t) = by_key.get(tk.as_str()).copied() else {
                    continue;
                };
                let (kind, unit) = match detect::check_target(t, &r) {
                    detect::Check::Ok => continue,
                    detect::Check::Missing(u) => ("missing_target", u),
                    detect::Check::Deleted(u) => ("deleted_target", u),
                };
                let t_node = format_node_id(&t.doc_id, r.art, r.para, r.item, r.subitem)?;
                let target_str = format!("{} 「{}」 {} [{}]", t_node, t.title, ref_label(&r), unit);
                found.push(Candidate {
                    id: String::new(),
                    cand_id: format!("{kind}|{node_id}|{target_str}"),
                    kind: kind.to_string(),
                    family: d.family.clone(),
                    node_id: node_id.clone(),
                    file: d.key.clone(),
                    line: idx + 1,
                    source_sha256: d.source_sha256.clone(),
                    evidence: evidence_slice(line, r.col),
                    target: target_str,
                    target_node_id: Some(t_node),
                    version_note: vnote(&d.ef_yd, &t.ef_yd),
                    method: "기계 검사".to_string(),
                    human_checked: false,
                    model_reviewed: false,
                });
            }

            for (col, desc) in detect::malformed_refs(&stripped) {
                found.push(Candidate {
                    id: String::new(),
                    cand_id: format!("malformed_ref|{node_id}|{desc}"),
                    kind: "malformed_ref".to_string(),
                    family: d.family.clone(),
                    node_id: node_id.clone(),
                    file: d.key.clone(),
                    line: idx + 1,
                    source_sha256: d.source_sha256.clone(),
                    evidence: evidence_slice(line, col),
                    target: desc,
                    target_node_id: None,
                    version_note: String::new(),
                    method: "기계 검사".to_string(),
                    human_checked: false,
                    model_reviewed: false,
                });
            }

            for (col, desc) in detect::number_words(&stripped) {
                found.push(Candidate {
                    id: String::new(),
                    cand_id: format!("number_words|{node_id}|{desc}"),
                    kind: "number_words".to_string(),
                    family: d.family.clone(),
                    node_id: node_id.clone(),
                    file: d.key.clone(),
                    line: idx + 1,
                    source_sha256: d.source_sha256.clone(),
                    evidence: evidence_slice(line, col),
                    target: desc,
                    target_node_id: None,
                    version_note: String::new(),
                    method: "기계 검사".to_string(),
                    human_checked: false,
                    model_reviewed: false,
                });
            }

            for (col, date) in detect::stale_dates(&stripped, today) {
                let target_str = format!("date:{date}");
                found.push(Candidate {
                    id: String::new(),
                    cand_id: format!("stale_date|{node_id}|{target_str}"),
                    kind: "stale_date".to_string(),
                    family: d.family.clone(),
                    node_id: node_id.clone(),
                    file: d.key.clone(),
                    line: idx + 1,
                    source_sha256: d.source_sha256.clone(),
                    evidence: evidence_slice(line, col),
                    target: target_str,
                    target_node_id: None,
                    version_note: String::new(),
                    method: "기계 검사".to_string(),
                    human_checked: false,
                    model_reviewed: false,
                });
            }

            let mut emitted_agency_cols: BTreeSet<usize> = BTreeSet::new();
            for (col, name) in detect::agency_tokens(&stripped) {
                let status = detect::agency_status(&name, &gov_now, &gov_old);
                if status == "former" || status == "unknown" {
                    emitted_agency_cols.insert(col);
                    let why = if status == "former" {
                        "정부조직법 부칙에만 나옴(옛 이름)"
                    } else {
                        "정부조직법에 없음"
                    };
                    let target_str = format!(
                        "agency:{name} ({why}; 정부조직법 {} 본칙 기준)",
                        dash_date(&corpus.gov.ef_yd)
                    );
                    found.push(Candidate {
                        id: String::new(),
                        cand_id: format!("stale_agency|{node_id}|{target_str}"),
                        kind: "stale_agency".to_string(),
                        family: d.family.clone(),
                        node_id: node_id.clone(),
                        file: d.key.clone(),
                        line: idx + 1,
                        source_sha256: d.source_sha256.clone(),
                        evidence: evidence_slice(line, col),
                        target: target_str,
                        target_node_id: None,
                        version_note: vnote(&d.ef_yd, &corpus.gov.ef_yd),
                        method: "기계 검사".to_string(),
                        human_checked: false,
                        model_reviewed: false,
                    });
                }
            }

            for (col, name) in detect::bare_former_agencies(&stripped, &gov_now, &gov_old) {
                if !emitted_agency_cols.insert(col) {
                    continue;
                }
                let target_str = format!(
                    "agency:{name} (정부조직법 부칙에만 나옴(옛 이름); 정부조직법 {} 본칙 기준)",
                    dash_date(&corpus.gov.ef_yd)
                );
                found.push(Candidate {
                    id: String::new(),
                    cand_id: format!("stale_agency|{node_id}|{target_str}"),
                    kind: "stale_agency".to_string(),
                    family: d.family.clone(),
                    node_id: node_id.clone(),
                    file: d.key.clone(),
                    line: idx + 1,
                    source_sha256: d.source_sha256.clone(),
                    evidence: evidence_slice(line, col),
                    target: target_str,
                    target_node_id: None,
                    version_note: vnote(&d.ef_yd, &corpus.gov.ef_yd),
                    method: "기계 검사".to_string(),
                    human_checked: false,
                    model_reviewed: false,
                });
            }
        }
    }

    if check_delegation {
        let mut checks: Vec<(&Doc, String, Vec<String>, Option<String>)> = Vec::new();
        for fam in &families {
            let fam_act = act_by_fam.get(fam).cloned();
            let fam_decs = decrees_by_fam.get(fam).cloned().unwrap_or_default();
            let fam_ruls = rules_by_fam.get(fam).cloned().unwrap_or_default();
            let rform = rule_form_by_fam.get(fam).cloned().unwrap_or_default();
            if let Some(ref ak) = fam_act {
                if let Some(act_doc) = by_key.get(ak.as_str()).copied() {
                    if !fam_decs.is_empty() {
                        checks.push((
                            act_doc,
                            "대통령령".to_string(),
                            fam_decs.clone(),
                            fam_act.clone(),
                        ));
                    }
                    if !fam_ruls.is_empty() && !rform.is_empty() {
                        checks.push((act_doc, rform.clone(), fam_ruls.clone(), fam_act.clone()));
                    }
                }
            }
            for dk in &fam_decs {
                if let Some(dec_doc) = by_key.get(dk.as_str()).copied() {
                    if !fam_ruls.is_empty() && !rform.is_empty() {
                        checks.push((dec_doc, rform.clone(), fam_ruls.clone(), fam_act.clone()));
                    }
                }
            }
        }

        for (src, form, targets, fam_act) in checks {
            let mut defs = definitions(src, &titles);
            if src.kind != "act" {
                if let Some(ref ak) = fam_act {
                    defs.entry("법".to_string())
                        .or_insert_with(|| Some(ak.clone()));
                }
            }
            let cx = LineCtx {
                defs: &defs,
                titles: &titles,
                family_act: fam_act.as_deref(),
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
                        .map(|a| norm_title(&a.title))
                })
                .filter(|t| t.chars().count() >= 3)
                .collect();

            let mut art_parent_cited: BTreeSet<ArtNo> = BTreeSet::new();
            if let Some(ref ak) = fam_act {
                for (aidx, aloc_opt) in src.line_loc.iter().enumerate() {
                    let Some(aloc) = aloc_opt else { continue };
                    let Some(aline) = src.lines.get(aidx) else {
                        continue;
                    };
                    let astripped = detect::strip_revision_tags(aline);
                    let has_cited_parent = scan_line(&astripped, &cx).into_iter().any(|r| {
                        let ref_is_act = match &r.ctx {
                            Ctx::Abbrev(k) | Ctx::Quoted(Some(k)) => k == ak,
                            Ctx::SelfDoc if src.key == *ak && r.art != aloc.art => true,
                            _ => false,
                        };
                        ref_is_act
                            && targets
                                .iter()
                                .any(|t| cited.contains(&(ak.clone(), r.art, t.clone())))
                    });
                    if has_cited_parent {
                        art_parent_cited.insert(aloc.art);
                    }
                }
            }

            let strict = format!("{form}으로 정하");
            let wide = format!("{form}으로 정한");
            let mut seen: BTreeSet<(ArtNo, u32)> = BTreeSet::new();

            for (idx, loc_opt) in src.line_loc.iter().enumerate() {
                let Some(loc) = loc_opt else { continue };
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
                if is_parenthetical_def(line, phrase) {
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
                    .map(|a| norm_title(&a.title))
                    .unwrap_or_default();
                let line_norm = norm(line);
                let title_matched = (!src_title.is_empty()
                    && src_title.chars().count() >= 3
                    && target_titles.iter().any(|tt| {
                        tt == &src_title
                            || (src_title.chars().count() >= 5 && tt.contains(src_title.as_str()))
                    }))
                    || target_titles
                        .iter()
                        .any(|tt| tt.chars().count() >= 5 && line_norm.contains(tt.as_str()));
                if title_matched {
                    continue;
                }
                let is_decree_to_rule = src.kind == "decree";
                let is_penalty = src_title.contains("과태료") || src_title.contains("벌칙");
                if (is_decree_to_rule || is_penalty) && art_parent_cited.contains(&loc.art) {
                    continue;
                }
                let node_id = src.node_id(*loc)?;
                let ids: Vec<&str> = tdocs.iter().map(|x| x.doc_id.as_str()).collect();
                let vnotes: Vec<String> = tdocs
                    .iter()
                    .filter_map(|x| {
                        let vn = vnote(&src.ef_yd, &x.ef_yd);
                        if vn.is_empty() {
                            None
                        } else {
                            Some(vn)
                        }
                    })
                    .collect();
                let target_str = format!(
                    "'{phrase}' 위임인데 하위법령 본칙에 {} 인용 없음: {}",
                    art_label(loc.art),
                    ids.join(",")
                );
                found.push(Candidate {
                    id: String::new(),
                    cand_id: format!("orphan_delegation|{node_id}|{target_str}"),
                    kind: "orphan_delegation".to_string(),
                    family: src.family.clone(),
                    node_id,
                    file: src.key.clone(),
                    line: idx + 1,
                    source_sha256: src.source_sha256.clone(),
                    evidence: evidence_slice(line, 0),
                    target: target_str,
                    target_node_id: None,
                    version_note: vnotes.join("; "),
                    method: "기계 검사".to_string(),
                    human_checked: false,
                    model_reviewed: false,
                });
            }
        }
    }

    let mut dedup: BTreeSet<String> = BTreeSet::new();
    found.retain(|c| dedup.insert(c.cand_id.clone()));

    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_file: BTreeMap<String, usize> = BTreeMap::new();
    for (idx, c) in found.iter_mut().enumerate() {
        validate_node_id(&c.node_id)?;
        if let Some(ref tid) = c.target_node_id {
            validate_node_id(tid)?;
        }
        if !is_valid_sha256(&c.source_sha256) {
            return Err(format!(
                "candidate {} missing valid source_sha256",
                c.cand_id
            ));
        }
        c.id = format!("EF-E2-{:03}", idx + 1);
        *by_kind.entry(c.kind.clone()).or_default() += 1;
        *by_file.entry(c.file.clone()).or_default() += 1;
    }

    Ok(Report {
        candidates: found,
        stats,
        by_kind,
        by_file,
    })
}

pub fn render_candidates_jsonl(candidates: &[Candidate]) -> Result<String, String> {
    let mut out = String::new();
    for c in candidates {
        validate_node_id(&c.node_id)?;
        if !is_valid_sha256(&c.source_sha256) {
            return Err(format!("invalid source_sha256 on {}", c.id));
        }
        let quote_sha256 = sha256::sha256_hex(c.evidence.as_bytes());
        let mut o = json::obj()
            .s("id", &c.id)
            .s("cand_id", &c.cand_id)
            .s("kind", &c.kind)
            .s("family", &c.family)
            .s("node_id", &c.node_id)
            .s("file", &c.file)
            .n("line", c.line)
            .s("source_sha256", &c.source_sha256)
            .s("quote_sha256", &quote_sha256)
            .s("evidence", &c.evidence)
            .s("target", &c.target);
        o = match &c.target_node_id {
            Some(tid) => o.s("target_node_id", tid),
            None => o.raw("target_node_id", "null"),
        };
        let line = o
            .s("version_note", &c.version_note)
            .s("method", &c.method)
            .b("human_checked", c.human_checked)
            .b("model_reviewed", c.model_reviewed)
            .end();
        out.push_str(&line);
        out.push('\n');
    }
    Ok(out)
}

pub fn render_candidates_csv(candidates: &[Candidate]) -> String {
    let mut out = String::from(
        "id,kind,family,node_id,file,line,source_sha256,quote_sha256,target,version_note,method,human_checked,model_reviewed,evidence\n",
    );
    for c in candidates {
        let quote_sha256 = sha256::sha256_hex(c.evidence.as_bytes());
        let fields = [
            json::csv_field(&c.id),
            json::csv_field(&c.kind),
            json::csv_field(&c.family),
            json::csv_field(&c.node_id),
            json::csv_field(&c.file),
            c.line.to_string(),
            json::csv_field(&c.source_sha256),
            json::csv_field(&quote_sha256),
            json::csv_field(&c.target),
            json::csv_field(&c.version_note),
            json::csv_field(&c.method),
            c.human_checked.to_string(),
            c.model_reviewed.to_string(),
            json::csv_field(&c.evidence),
        ];
        out.push_str(&fields.join(","));
        out.push('\n');
    }
    out
}

pub fn render_scan_summary(report: &Report, today: u32) -> String {
    let mut bk = json::obj();
    for (k, v) in &report.by_kind {
        bk = bk.n(k, *v);
    }
    let mut bf = json::obj();
    for (k, v) in &report.by_file {
        bf = bf.n(k, *v);
    }
    let stats_json = json::obj()
        .n("total", report.stats.total)
        .n("resolved", report.stats.resolved)
        .n("unresolved_abbrev", report.stats.unresolved_abbrev)
        .n("external_skipped", report.stats.external_skipped)
        .n("buchik_skipped", report.stats.buchik_skipped)
        .n("in_quote_skipped", report.stats.in_quote_skipped)
        .n("old_law_skipped", report.stats.old_law_skipped)
        .end();
    let mut s = json::obj()
        .s("schema", "law-atlas-pro.envfood.scan-summary.v1")
        .n("today", today as usize)
        .n("candidates", report.candidates.len())
        .raw("by_kind", &bk.end())
        .raw("by_file", &bf.end())
        .raw("ref_stats", &stats_json)
        .end();
    s.push('\n');
    s
}

pub fn render_bundle_counts(docs: &[Doc]) -> String {
    let mut total_arts = 0usize;
    let mut total_live = 0usize;
    let mut total_deleted = 0usize;
    let mut total_bps = 0usize;
    let mut rec_strs = Vec::with_capacity(docs.len());

    for d in docs {
        let a_total = d.articles.len();
        let a_deleted = d.articles.values().filter(|a| a.deleted).count();
        let a_live = a_total.saturating_sub(a_deleted);
        let bp_cnt = d.byeolpyo.len();
        total_arts += a_total;
        total_live += a_live;
        total_deleted += a_deleted;
        total_bps += bp_cnt;

        let mut d_decree = 0usize;
        let mut d_rule = 0usize;
        let mut d_notice = 0usize;
        let mut d_ordin = 0usize;
        let mut d_bp = 0usize;
        for line in &d.lines {
            if line.contains("대통령령으로 정하") || line.contains("대통령령으로 정한")
            {
                d_decree += 1;
            }
            if line.contains("기후에너지환경부령으로 정하")
                || line.contains("기후에너지환경부령으로 정한")
                || line.contains("총리령으로 정하")
                || line.contains("총리령으로 정한")
                || line.contains("환경부령으로 정하")
                || line.contains("환경부령으로 정한")
            {
                d_rule += 1;
            }
            if line.contains("정하여 고시") || line.contains("고시하") {
                d_notice += 1;
            }
            if line.contains("조례로 정하") {
                d_ordin += 1;
            }
            if line.contains("별표 ") {
                d_bp += 1;
            }
        }
        let deleg = json::obj()
            .n("대통령령", d_decree)
            .n("부령_총리령", d_rule)
            .n("고시", d_notice)
            .n("조례", d_ordin)
            .n("별표", d_bp)
            .end();

        let rec = json::obj()
            .s("key", &d.key)
            .s("doc_id", &d.doc_id)
            .s("kind", &d.kind)
            .s("law_id", &d.law_id)
            .s("mst", &d.mst)
            .s("ef_yd", &d.ef_yd)
            .s("title", &d.title)
            .s("family", &d.family)
            .s("source_sha256", &d.source_sha256)
            .n("articles_total", a_total)
            .n("articles_live", a_live)
            .n("articles_deleted", a_deleted)
            .n("byeolpyo_count", bp_cnt)
            .raw("delegation_lines", &deleg)
            .end();
        rec_strs.push(rec);
    }

    let totals = json::obj()
        .n("files", docs.len())
        .n("articles_total", total_arts)
        .n("articles_live", total_live)
        .n("articles_deleted", total_deleted)
        .n("byeolpyo_count", total_bps)
        .end();
    let arr = format!("[{}]", rec_strs.join(","));
    let mut s = json::obj()
        .s("schema", "law-atlas-pro.envfood.bundle-counts.v1")
        .raw("totals", &totals)
        .raw("records", &arr)
        .end();
    s.push('\n');
    s
}
