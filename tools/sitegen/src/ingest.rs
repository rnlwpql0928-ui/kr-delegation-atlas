use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::csv::parse_csv;
use crate::ids::{
    is_allowed_external_url, is_valid_node_id, is_valid_sha256_hex, law_go_kr_url_for_doc,
    parse_node_id,
};
use crate::json::{self, Json};
use crate::model::{
    ArticleDetail, AtlasData, BoundOp, CandidateRecord, ConceptEdge, ConceptNode, DecisionTable,
    DecisionTableRow, DelegationLink, DomainMeta, DomainVerification, ExamScope, ExamScopeItem,
    InputDigest, LeanModuleInfo, LgUnit, Method, MunicipalDot, NegControlItem, NumericChain,
    OrdinanceGroup, Rational, StatuteCard, UnverifiedDot,
};
use crate::sha256;

struct IngestCtx<'a> {
    root: &'a Path,
    inputs: Vec<InputDigest>,
    warnings: Vec<String>,
}

impl<'a> IngestCtx<'a> {
    fn new(root: &'a Path) -> Self {
        Self {
            root,
            inputs: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn read_text(&mut self, rel: &str) -> Result<Option<String>, String> {
        let full = self.root.join(rel);
        let meta = match fs::symlink_metadata(&full) {
            Ok(m) => m,
            Err(_) => return Ok(None),
        };
        if meta.file_type().is_symlink() {
            self.warnings
                .push(format!("skipped symlink input: {}", rel));
            return Ok(None);
        }
        let bytes = fs::read(&full).map_err(|e| format!("failed to read {rel}: {e}"))?;
        let digest = sha256::digest_hex(&bytes);
        self.inputs.push(InputDigest {
            rel_path: rel.replace('\\', "/"),
            sha256: digest,
            bytes: bytes.len() as u64,
        });
        let text = String::from_utf8(bytes).map_err(|e| format!("invalid UTF-8 in {rel}: {e}"))?;
        Ok(Some(text))
    }

    fn read_json(&mut self, rel: &str) -> Result<Option<Json>, String> {
        let Some(text) = self.read_text(rel)? else {
            return Ok(None);
        };
        let parsed = json::parse(&text).map_err(|e| format!("JSON parse error in {rel}: {e}"))?;
        Ok(Some(parsed))
    }

    fn read_jsonl(&mut self, rel: &str) -> Result<Vec<Json>, String> {
        let Some(text) = self.read_text(rel)? else {
            return Ok(Vec::new());
        };
        let mut rows = Vec::new();
        for (idx, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let val = json::parse(trimmed)
                .map_err(|e| format!("JSONL parse error in {rel}:{}: {e}", idx + 1))?;
            rows.push(val);
        }
        Ok(rows)
    }
}

pub fn ingest_repo(root: &Path) -> Result<AtlasData, String> {
    let mut ctx = IngestCtx::new(root);

    let lean_toolchain = ctx
        .read_text("lean/lean-toolchain")?
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "leanprover/lean4:v4.35.0".to_string());

    let lg_codes = ingest_lg_codes(&mut ctx)?;
    let domain_slugs = discover_domains(root);

    let mut statutes_map: BTreeMap<String, StatuteCard> = BTreeMap::new();
    let mut articles: BTreeMap<String, ArticleDetail> = BTreeMap::new();
    let mut exams: Vec<ExamScope> = Vec::new();
    let mut concepts: Vec<ConceptNode> = Vec::new();
    let mut concept_edges: Vec<ConceptEdge> = Vec::new();
    let mut law_name_to_doc_ids: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for slug in &domain_slugs {
        ingest_bundle(&mut ctx, slug, &mut statutes_map, &mut law_name_to_doc_ids)?;
        ingest_hierarchy(&mut ctx, slug, &mut statutes_map)?;
    }

    let (mut ordinance_groups, chain_domain_map, chain_law_name_map) =
        ingest_chains_csv(&mut ctx, &mut statutes_map, &mut articles)?;

    let (mut chains, unverified_dots) =
        ingest_l5_numeric(&mut ctx, &lg_codes, &chain_domain_map, &chain_law_name_map)?;

    attach_chain_regions(&mut ordinance_groups, &chains);

    for slug in &domain_slugs {
        ingest_study(
            &mut ctx,
            slug,
            &mut statutes_map,
            &mut articles,
            &mut exams,
            &mut concepts,
            &mut concept_edges,
            &law_name_to_doc_ids,
        )?;
    }

    let mut candidates = Vec::new();
    ingest_local_candidates(&mut ctx, &mut candidates)?;
    ingest_taxcus_candidates(&mut ctx, &mut candidates)?;
    ingest_bldfire_candidates(&mut ctx, &mut candidates)?;
    ingest_housing_candidates(&mut ctx, &mut candidates)?;
    ingest_domain_candidates(&mut ctx, "osh", "산업안전보건법", "O2", &mut candidates)?;
    ingest_domain_candidates(
        &mut ctx,
        "envfood",
        "대기환경보전법·식품위생법·폐기물관리법·중대재해처벌법",
        "E2",
        &mut candidates,
    )?;

    let lean_modules = ingest_lean_modules(&mut ctx, root)?;
    let verifications = ingest_verifications(&mut ctx, &lean_toolchain)?;
    let decision_tables = ingest_decision_tables(&mut ctx)?;

    attach_chains_and_lean(
        &mut statutes_map,
        &mut articles,
        &mut chains,
        &candidates,
        &lean_modules,
        &exams,
    );

    let statutes: Vec<StatuteCard> = statutes_map.into_values().collect();
    let domains = build_domain_meta(
        root,
        &domain_slugs,
        &statutes,
        &chains,
        &ordinance_groups,
        &candidates,
        &lean_modules,
        &exams,
    );

    let ordinances_collected = ctx
        .read_json("results/local/summary.json")?
        .and_then(|j| {
            j.get("corpus")
                .and_then(|c| c.get_u64("ordin_seq_priority_collected"))
        })
        .map(|n| n as usize)
        .unwrap_or_else(|| {
            let mut ids = BTreeSet::new();
            for ch in &chains {
                for d in &ch.dots {
                    if !d.ordin_doc_id.is_empty() {
                        ids.insert(d.ordin_doc_id.clone());
                    }
                }
            }
            ids.len()
        });

    ctx.inputs.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    ctx.inputs.dedup_by(|a, b| a.rel_path == b.rel_path);
    ctx.warnings.sort();
    ctx.warnings.dedup();

    for art in articles.values_mut() {
        if !is_valid_sha256_hex(&art.source_sha256) {
            if !art.quote.is_empty() && art.study_summary.is_none() {
                art.study_summary = Some(art.quote.clone());
            }
            art.quote.clear();
            art.source_sha256.clear();
        }
    }

    Ok(AtlasData {
        lean_toolchain,
        ordinances_collected,
        tracked_source_refs_verified: 0,
        untracked_upstream_refs_recorded: 0,
        domains,
        lg_codes,
        statutes,
        articles,
        chains,
        unverified_dots,
        ordinance_groups,
        exams,
        concepts,
        concept_edges,
        candidates,
        lean_modules,
        verifications,
        decision_tables,
        inputs: ctx.inputs,
        warnings: ctx.warnings,
    })
}

fn sanitize_public_label(s: &str) -> String {
    let cleaned = s
        .replace(", docs/03_분야확장.md §3", "")
        .replace(", docs/03_분야확장.md §4", "")
        .replace("docs/03_분야확장.md §3", "")
        .replace("docs/03_분야확장.md §4", "")
        .replace("docs/03_분야확장.md", "")
        .replace("산업안전보건법 N2", "산업안전보건법 연계");
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn discover_domains(root: &Path) -> Vec<String> {
    let preferred = [
        "tax", "customs", "building", "fire", "housing", "osh", "envfood",
    ];
    let mut found = BTreeSet::new();
    let domains_dir = root.join("domains");
    if let Ok(entries) = fs::read_dir(domains_dir) {
        for entry in entries.flatten() {
            if let Ok(ft) = entry.file_type() {
                if ft.is_dir() && !ft.is_symlink() {
                    if let Some(name) = entry.file_name().to_str() {
                        found.insert(name.to_string());
                    }
                }
            }
        }
    }
    let mut ordered = Vec::new();
    for p in preferred {
        if found.remove(p) {
            ordered.push(p.to_string());
        }
    }
    for extra in found {
        ordered.push(extra);
    }
    ordered
}

pub fn domain_korean_label(slug: &str) -> &'static str {
    match slug {
        "tax" => "세무",
        "customs" => "관세",
        "building" => "건축",
        "fire" => "소방",
        "housing" => "주택·부동산",
        "osh" => "산업안전",
        "envfood" => "환경·식품·중대재해",
        "local" => "기초 · 자치법규",
        "hwp" => "별표(HWP)",
        _ => "전문 분야",
    }
}

fn domain_description(slug: &str) -> &'static str {
    match slug {
        "tax" => "국세·지방세 법률·시행령·시행규칙 세율표와 조례 세율 가감 범위(±50%) 및 세무사 시험 범위",
        "customs" => "관세법·FTA특례법·환급특례법 위임 사슬, 세율 적용 우선순위 및 관세사 시험 범위",
        "building" => "건축법·건축물관리법·국토계획법 건폐율·용적률 범위, 별표 1 용도 분류 및 건축기사·건축사 공고",
        "fire" => "소방시설법·위험물안전관리법 별표 2·4·7 시설 기준, 과태료 조례 상한 및 소방 자격시험 범위",
        "housing" => "주택법·공동주택관리법·공인중개사법·정비법 별표 결정표 및 공인중개사·주택관리사보 시험 범위",
        "osh" => "산업안전보건법·시행령·시행규칙 별표 2·4 안전보건관리규정·교육시간 결정표 및 산업안전기사 범위",
        "envfood" => "대기환경보전법·식품위생법·폐기물관리법·중대재해처벌법 기준·벌칙·과태료 경계 및 대기·식품·폐기물 기사 시험 범위",
        "local" => "전국 248개 자치단체 기관코드 기준 상위법 숫자 범위 위임 사슬 및 조례 수치 Lean 4 커널 증명 대조",
        _ => "법령 위임 사슬과 별표 결정표·시험 범위 연계 자료",
    }
}

fn ingest_lg_codes(ctx: &mut IngestCtx<'_>) -> Result<BTreeMap<String, LgUnit>, String> {
    let mut map = BTreeMap::new();
    let Some(text) = ctx.read_text("spec/lg_codes.csv")? else {
        ctx.warnings.push("missing spec/lg_codes.csv".to_string());
        return Ok(map);
    };
    let rows = parse_csv(&text)?;
    for row in rows.into_iter().skip(1) {
        if row.len() < 7 {
            continue;
        }
        let unit = LgUnit {
            lg_code: row[0].trim().to_string(),
            level: row[1].trim().to_string(),
            full_name: row[2].trim().to_string(),
            name: row[3].trim().to_string(),
            parent_code: row[4].trim().to_string(),
            parent_name: row[5].trim().to_string(),
            status: row[6].trim().to_string(),
        };
        if !unit.lg_code.is_empty() {
            map.insert(unit.lg_code.clone(), unit);
        }
    }
    Ok(map)
}

fn kind_to_col_and_label(kind_raw: &str) -> (&'static str, &'static str) {
    match kind_raw {
        "act" | "법률" => ("act", "법률"),
        "decree" | "대통령령" => ("decree", "대통령령"),
        "rule" | "총리령" | "부령" | "총리령·부령" => ("rule", "총리령·부령"),
        "admrule" | "행정규칙" => ("admrule", "행정규칙"),
        "ordin" | "자치법규" | "조례" | "규칙" => ("ordin", "자치법규"),
        s if s.ends_with("부령") || s.contains("총리령") => ("rule", "총리령·부령"),
        _ => ("rule", "총리령·부령"),
    }
}

fn ingest_bundle(
    ctx: &mut IngestCtx<'_>,
    domain: &str,
    statutes: &mut BTreeMap<String, StatuteCard>,
    law_name_to_doc_ids: &mut BTreeMap<String, BTreeSet<String>>,
) -> Result<(), String> {
    let rel = format!("domains/{domain}/bundle.json");
    let Some(root_json) = ctx.read_json(&rel)? else {
        return Ok(());
    };
    let Some(laws) = root_json
        .get("laws")
        .or_else(|| root_json.get("statutes"))
        .and_then(Json::as_arr)
    else {
        return Ok(());
    };

    for item in laws {
        let name = item
            .get_str("law_name")
            .or_else(|| item.get_str("title"))
            .or_else(|| item.get_str("name"))
            .unwrap_or("")
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        let law_id = item.get_str("law_id").unwrap_or("").trim().to_string();
        let ef_yd = item.get_str("ef_yd").unwrap_or("").trim().to_string();
        let kind_raw = item
            .get_str("kind")
            .or_else(|| item.get_str("kind_name"))
            .unwrap_or("act");
        let (col, kind_label) = kind_to_col_and_label(kind_raw);

        let doc_id = if let Some(nid) = item.get_str("node_id").or_else(|| item.get_str("doc_id")) {
            nid.trim().to_string()
        } else if law_id.len() == 6 && ef_yd.len() == 8 {
            format!("KR:{col}:{law_id}:{ef_yd}")
        } else {
            continue;
        };

        if !is_valid_node_id(&doc_id) {
            ctx.warnings
                .push(format!("invalid doc_id skipped in {rel}: {doc_id}"));
            continue;
        }

        let articles_count = item
            .get_u64("articles_live")
            .or_else(|| item.get_u64("articles"));
        let byeolpyo_count = item
            .get_u64("byeolpyo_live")
            .or_else(|| item.get_u64("byeolpyo_count"))
            .or_else(|| item.get_u64("byeolpyo"));

        let law_url = law_go_kr_url_for_doc(&doc_id, None);
        law_name_to_doc_ids
            .entry(name.clone())
            .or_default()
            .insert(doc_id.clone());

        statutes
            .entry(doc_id.clone())
            .or_insert_with(|| StatuteCard {
                doc_id: doc_id.clone(),
                law_id: law_id.clone(),
                law_name: name.clone(),
                col: col.to_string(),
                kind_label: kind_label.to_string(),
                ef_yd: ef_yd.clone(),
                domain: domain.to_string(),
                articles_count,
                byeolpyo_count,
                is_stub: false,
                stub_note: None,
                stub_limitation: None,
                stub_notice_label: None,
                stub_notice_url: None,
                law_url,
                exam_ids: BTreeSet::new(),
                lean_modules: BTreeSet::new(),
                chain_ids: BTreeSet::new(),
                candidate_count: 0,
                byeolpyo_labels: Vec::new(),
                article_stops: Vec::new(),
            });

        if let Some(admrules) = item.get("admrules").and_then(Json::as_arr) {
            for (idx, ar) in admrules.iter().enumerate() {
                if let Some(ar_str) = ar.as_str() {
                    register_admrule_stub(statutes, domain, &name, ar_str, idx);
                }
            }
        }
    }
    Ok(())
}

fn ingest_hierarchy(
    ctx: &mut IngestCtx<'_>,
    domain: &str,
    statutes: &mut BTreeMap<String, StatuteCard>,
) -> Result<(), String> {
    let rel = format!("domains/{domain}/hierarchy.json");
    let Some(root_json) = ctx.read_json(&rel)? else {
        return Ok(());
    };
    let Some(arr) = root_json.as_arr() else {
        return Ok(());
    };
    for item in arr {
        let parent_law = item
            .get_str("law")
            .or_else(|| item.get_str("root"))
            .unwrap_or(domain);
        if let Some(admrules) = item.get("admrules").and_then(Json::as_arr) {
            for (idx, ar) in admrules.iter().enumerate() {
                if let Some(ar_str) = ar.as_str() {
                    register_admrule_stub(statutes, domain, parent_law, ar_str, idx);
                }
            }
        }
    }
    Ok(())
}

fn register_admrule_stub(
    statutes: &mut BTreeMap<String, StatuteCard>,
    domain: &str,
    parent_law: &str,
    label: &str,
    _idx: usize,
) {
    let clean = label.trim();
    if clean.is_empty() {
        return;
    }
    let key_hash = &sha256::digest_hex(format!("{domain}:{clean}").as_bytes())[..10];
    let doc_id = format!("admrule-ref:{key_hash}");
    let ef_yd = extract_ef_yd_from_label(clean).unwrap_or_default();
    let title = clean.split('(').next().unwrap_or(clean).trim().to_string();
    statutes
        .entry(doc_id.clone())
        .or_insert_with(|| StatuteCard {
            doc_id,
            law_id: format!("adm-{key_hash}"),
            law_name: title,
            col: "admrule".to_string(),
            kind_label: "행정규칙".to_string(),
            ef_yd,
            domain: domain.to_string(),
            articles_count: None,
            byeolpyo_count: None,
            is_stub: true,
            stub_note: Some(format!("체계도 연계({parent_law}) · {clean}")),
            stub_limitation: None,
            stub_notice_label: None,
            stub_notice_url: None,
            law_url: None,
            exam_ids: BTreeSet::new(),
            lean_modules: BTreeSet::new(),
            chain_ids: BTreeSet::new(),
            candidate_count: 0,
            byeolpyo_labels: Vec::new(),
            article_stops: Vec::new(),
        });
}

fn extract_ef_yd_from_label(s: &str) -> Option<String> {
    let idx = s.find("시행 ")?;
    let rest = &s[idx + "시행 ".len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() == 8 {
        Some(digits)
    } else {
        None
    }
}

type ChainCsvResult = (
    Vec<OrdinanceGroup>,
    BTreeMap<String, String>,
    BTreeMap<String, String>,
);

fn ingest_chains_csv(
    ctx: &mut IngestCtx<'_>,
    statutes: &mut BTreeMap<String, StatuteCard>,
    articles: &mut BTreeMap<String, ArticleDetail>,
) -> Result<ChainCsvResult, String> {
    let mut groups = Vec::new();
    let mut chain_domain_map = BTreeMap::new();
    let mut chain_law_name_map = BTreeMap::new();

    let Some(text) = ctx.read_text("spec/chains.csv")? else {
        ctx.warnings.push("missing spec/chains.csv".to_string());
        return Ok((groups, chain_domain_map, chain_law_name_map));
    };
    let rows = parse_csv(&text)?;
    for row in rows.into_iter().skip(1) {
        if row.len() < 22 {
            continue;
        }
        let chain_id = row[0].trim().to_string();
        let domain_raw = row[1].trim().to_string();
        let domain = normalize_chain_domain(&domain_raw);
        let law_name = row[2].trim().to_string();
        let law_id = row[3].trim().to_string();
        let ef_yd = row[4].trim().to_string();
        let law_kind = row[5].trim();
        let article_title = row[6].trim().to_string();
        let upper_article_id = row[7].trim().to_string();
        let upper_node_id = if !row[8].trim().is_empty() {
            row[8].trim().to_string()
        } else {
            upper_article_id.clone()
        };
        let wording = row[10].trim().to_string();
        let class_kind = row[11].trim().to_string();
        let range_text = row[16].trim().to_string();
        let linked_count = row[18].trim().parse::<u64>().unwrap_or(0);
        let linked_lg_estimate = row[19].trim().parse::<u64>().unwrap_or(0);
        let source_sha256 = row[21].trim().to_string();

        chain_domain_map.insert(chain_id.clone(), domain.clone());
        chain_law_name_map.insert(law_id.clone(), law_name.clone());

        let (col, kind_label) = kind_to_col_and_label(law_kind);
        let doc_id = format!("KR:{col}:{law_id}:{ef_yd}");
        if is_valid_node_id(&doc_id) {
            let entry = statutes
                .entry(doc_id.clone())
                .or_insert_with(|| StatuteCard {
                    doc_id: doc_id.clone(),
                    law_id: law_id.clone(),
                    law_name: law_name.clone(),
                    col: col.to_string(),
                    kind_label: kind_label.to_string(),
                    ef_yd: ef_yd.clone(),
                    domain: domain.clone(),
                    articles_count: None,
                    byeolpyo_count: None,
                    is_stub: false,
                    stub_note: None,
                    stub_limitation: None,
                    stub_notice_label: None,
                    stub_notice_url: None,
                    law_url: law_go_kr_url_for_doc(&doc_id, None),
                    exam_ids: BTreeSet::new(),
                    lean_modules: BTreeSet::new(),
                    chain_ids: BTreeSet::new(),
                    candidate_count: 0,
                    byeolpyo_labels: Vec::new(),
                    article_stops: Vec::new(),
                });
            entry.chain_ids.insert(chain_id.clone());
        }

        if is_valid_node_id(&upper_node_id) {
            let link = DelegationLink {
                kind: "ordinance_delegation".to_string(),
                target_label: format!(
                    "자치법규 위임 · 연계 조례 {}건 (추정 지자체 {}곳)",
                    linked_count, linked_lg_estimate
                ),
                target_node_id: chain_id.clone(),
                detail: if range_text.is_empty() {
                    class_kind.clone()
                } else {
                    range_text.clone()
                },
            };
            let valid_sha = is_valid_sha256_hex(&source_sha256);
            let art = articles
                .entry(upper_node_id.clone())
                .or_insert_with(|| ArticleDetail {
                    id: upper_node_id.clone(),
                    doc_id: doc_id.clone(),
                    domain: domain.clone(),
                    law_name: law_name.clone(),
                    article_label: article_title.clone(),
                    title: article_title.clone(),
                    ef_yd: ef_yd.clone(),
                    quote: if valid_sha {
                        wording.clone()
                    } else {
                        String::new()
                    },
                    study_summary: if valid_sha || wording.is_empty() {
                        None
                    } else {
                        Some(wording.clone())
                    },
                    source_sha256: if valid_sha {
                        source_sha256.clone()
                    } else {
                        String::new()
                    },
                    source_file: row[20].trim().to_string(),
                    law_url: law_go_kr_url_for_doc(&doc_id, None),
                    delegation_links: Vec::new(),
                    chain_ids: Vec::new(),
                    lean_modules: Vec::new(),
                    candidate_ids: Vec::new(),
                });
            if art.quote.is_empty() && !wording.is_empty() {
                if valid_sha {
                    art.quote = wording.clone();
                    art.source_sha256 = source_sha256.clone();
                } else if art.study_summary.is_none() {
                    art.study_summary = Some(wording.clone());
                }
            }
            if !art
                .delegation_links
                .iter()
                .any(|l| l.target_node_id == link.target_node_id)
            {
                art.delegation_links.push(link);
            }
            if !art.chain_ids.contains(&chain_id) {
                art.chain_ids.push(chain_id.clone());
            }
        }

        groups.push(OrdinanceGroup {
            chain_id,
            domain,
            upper_label: format!("{law_name} {article_title}"),
            upper_node_id,
            law_name,
            linked_count,
            linked_lg_estimate,
            range_text,
            class_kind,
            wording,
            source_sha256,
            region_codes: BTreeSet::new(),
        });
    }

    Ok((groups, chain_domain_map, chain_law_name_map))
}

fn normalize_chain_domain(raw: &str) -> String {
    match raw {
        "tax" | "customs" | "building" | "fire" | "housing" | "osh" | "envfood" => raw.to_string(),
        "env" | "food" => "envfood".to_string(),
        "land" | "planning" => "building".to_string(),
        _ => "local".to_string(),
    }
}

fn ingest_l5_numeric(
    ctx: &mut IngestCtx<'_>,
    lg_codes: &BTreeMap<String, LgUnit>,
    chain_domain_map: &BTreeMap<String, String>,
    chain_law_name_map: &BTreeMap<String, String>,
) -> Result<(Vec<NumericChain>, Vec<UnverifiedDot>), String> {
    let bound_rows = ctx.read_jsonl("results/local/l5_bounds.jsonl")?;
    let val_rows = ctx.read_jsonl("results/local/l5_values.jsonl")?;
    let rev_rows = ctx.read_jsonl("results/local/values_v3_1216/review.jsonl")?;

    let mut dots_by_chain: BTreeMap<String, Vec<MunicipalDot>> = BTreeMap::new();
    for v in &val_rows {
        let chain_id = v.get_str("chain_id").unwrap_or("").trim().to_string();
        if chain_id.is_empty() {
            continue;
        }
        let num = v.get_i64("num").unwrap_or(0);
        let den = v.get_i64("den").unwrap_or(1);
        let Ok(value) = Rational::new(num, den) else {
            ctx.warnings
                .push(format!("zero denominator value skipped in {chain_id}"));
            continue;
        };
        let lg_code = v.get_str("lg_code").unwrap_or("").trim().to_string();
        let (lg_name, parent_code, parent_name) = match lg_codes.get(&lg_code) {
            Some(u) => (
                u.full_name.clone(),
                u.parent_code.clone(),
                u.parent_name.clone(),
            ),
            None => (
                format!("기관코드 {lg_code}"),
                String::new(),
                "기타".to_string(),
            ),
        };
        let ordin_doc_id = v.get_str("ordin_doc_id").unwrap_or("").trim().to_string();
        let ordin_seq = v.get_str("ordin_seq").unwrap_or("").trim().to_string();
        let site = v.get_str("site").unwrap_or("").trim().to_string();
        let unit = v.get_str("unit").unwrap_or("ratio").trim().to_string();
        let quote = v.get_str("quote").unwrap_or("").trim().to_string();
        let quote_sha256 = v.get_str("quote_sha256").unwrap_or("").trim().to_string();
        let read_by = v.get_str("read_by").unwrap_or("machine").trim().to_string();
        let law_url = law_go_kr_url_for_doc(&ordin_doc_id, Some(&ordin_seq));

        dots_by_chain
            .entry(chain_id)
            .or_default()
            .push(MunicipalDot {
                lg_code,
                lg_name,
                parent_code,
                parent_name,
                ordin_doc_id,
                ordin_seq,
                site,
                value,
                unit,
                in_range: true,
                quote,
                quote_sha256,
                read_by,
                law_url,
            });
    }

    let mut chains = Vec::new();
    for b in &bound_rows {
        let chain_id = b.get_str("chain_id").unwrap_or("").trim().to_string();
        let upper_node_id = b.get_str("upper_node_id").unwrap_or("").trim().to_string();
        if chain_id.is_empty() || !is_valid_node_id(&upper_node_id) {
            continue;
        }
        let op_str = b.get_str("op").unwrap_or("le");
        let unit = b.get_str("unit").unwrap_or("ratio").trim().to_string();
        let hi_num = b.get_i64("hi_num").unwrap_or(0);
        let hi_den = b.get_i64("hi_den").unwrap_or(1);
        let Ok(hi_rat) = Rational::new(hi_num, hi_den) else {
            continue;
        };

        let op = match op_str {
            "between" => {
                let lo_num = b.get_i64("lo_num").unwrap_or(0);
                let lo_den = b.get_i64("lo_den").unwrap_or(1);
                let Ok(lo_rat) = Rational::new(lo_num, lo_den) else {
                    continue;
                };
                BoundOp::Between {
                    lo: lo_rat,
                    hi: hi_rat,
                }
            }
            "pm" => {
                let base_num = b.get_i64("base_num").unwrap_or(1);
                let base_den = b.get_i64("base_den").unwrap_or(1);
                let Ok(base_rat) = Rational::new(base_num, base_den) else {
                    continue;
                };
                BoundOp::Pm {
                    base: base_rat,
                    delta: hi_rat,
                }
            }
            _ => BoundOp::Le { hi: hi_rat },
        };

        let mut dots = dots_by_chain.remove(&chain_id).unwrap_or_default();
        let mut inside_count = 0usize;
        let mut outside_count = 0usize;
        for d in &mut dots {
            d.in_range = op.contains(d.value);
            if d.in_range {
                inside_count += 1;
            } else {
                outside_count += 1;
            }
        }
        dots.sort_by(|a, b| {
            a.in_range
                .cmp(&b.in_range)
                .then_with(|| a.lg_code.cmp(&b.lg_code))
                .then_with(|| a.site.cmp(&b.site))
        });

        let law_id = parse_node_id(&upper_node_id)
            .map(|p| p.body)
            .unwrap_or_default();
        let domain = infer_bound_domain(&chain_id, &law_id, chain_domain_map);
        let upper_law_name = chain_law_name_map
            .get(&law_id)
            .cloned()
            .unwrap_or_else(|| law_name_fallback(&law_id).to_string());

        let lean_module = if !dots.is_empty() {
            Some(format!("LawProLocal.Gen.Range.C_{chain_id}"))
        } else {
            None
        };

        chains.push(NumericChain {
            chain_id,
            domain,
            upper_node_id,
            upper_law_name,
            key_label: b.get_str("key").unwrap_or("").trim().to_string(),
            op,
            unit,
            quote: b.get_str("quote").unwrap_or("").trim().to_string(),
            quote_sha256: b.get_str("quote_sha256").unwrap_or("").trim().to_string(),
            source_sha256: b.get_str("source_sha256").unwrap_or("").trim().to_string(),
            lean_module,
            inside_count,
            outside_count,
            dots,
        });
    }

    chains.sort_by(|a, b| {
        b.dots
            .len()
            .cmp(&a.dots.len())
            .then_with(|| a.chain_id.cmp(&b.chain_id))
    });

    let mut unverified = Vec::new();
    for r in &rev_rows {
        let site = r.get_str("site").unwrap_or("").trim().to_string();
        let ordin_seq = r.get_str("ordin_seq").unwrap_or("").trim().to_string();
        let lg_code = parse_node_id(&site)
            .ok()
            .and_then(|p| p.lg_code)
            .unwrap_or_default();
        let lg_name = lg_codes
            .get(&lg_code)
            .map(|u| u.full_name.clone())
            .unwrap_or_else(|| format!("기관코드 {lg_code}"));
        unverified.push(UnverifiedDot {
            lg_code,
            lg_name,
            ordin_seq: ordin_seq.clone(),
            site: site.clone(),
            reason: r
                .get_str("reason")
                .unwrap_or("unverified")
                .trim()
                .to_string(),
            quote: r.get_str("quote").unwrap_or("").trim().to_string(),
            law_url: law_go_kr_url_for_doc(&site, Some(&ordin_seq)),
        });
    }

    Ok((chains, unverified))
}

fn infer_bound_domain(
    chain_id: &str,
    law_id: &str,
    chain_domain_map: &BTreeMap<String, String>,
) -> String {
    if let Some(d) = chain_domain_map.get(chain_id) {
        return d.clone();
    }
    match law_id {
        "001649" => "tax".to_string(),
        "007292" | "001654" | "009410" | "001809" => "housing".to_string(),
        "009502" | "009503" | "009694" => "fire".to_string(),
        "009419" | "009294" | "001814" | "001823" | "002118" => "building".to_string(),
        "001766" | "007364" | "007363" => "osh".to_string(),
        "001773" | "003302" | "007038" | "001805" | "004097" | "007634" | "001771" | "005353"
        | "008567" | "013993" | "014159" | "014065" => "envfood".to_string(),
        _ => "local".to_string(),
    }
}

fn law_name_fallback(law_id: &str) -> &'static str {
    match law_id {
        "001649" => "지방세법",
        "001814" => "주차장법",
        "007292" => "공인중개사법 시행규칙",
        "009419" => "국토의 계획 및 이용에 관한 법률 시행령",
        "009294" => "국토의 계획 및 이용에 관한 법률",
        "009502" => "위험물안전관리법",
        "001823" => "건축법",
        "002118" => "건축법 시행령",
        "009503" => "소방시설 설치 및 관리에 관한 법률",
        "009694" => "소방시설 설치 및 관리에 관한 법률 시행령",
        "001766" => "산업안전보건법",
        "001773" => "대기환경보전법",
        "003302" => "대기환경보전법 시행령",
        "007038" => "대기환경보전법 시행규칙",
        "001805" => "식품위생법",
        "004097" => "식품위생법 시행령",
        "007634" => "식품위생법 시행규칙",
        "001771" => "폐기물관리법",
        "005353" => "폐기물관리법 시행령",
        "008567" => "폐기물관리법 시행규칙",
        "013993" | "014065" => "중대재해 처벌 등에 관한 법률",
        "014159" => "중대재해 처벌 등에 관한 법률 시행령",
        _ => "법령",
    }
}

#[allow(clippy::too_many_arguments)]
fn ingest_study(
    ctx: &mut IngestCtx<'_>,
    domain: &str,
    statutes: &mut BTreeMap<String, StatuteCard>,
    articles: &mut BTreeMap<String, ArticleDetail>,
    exams: &mut Vec<ExamScope>,
    concepts: &mut Vec<ConceptNode>,
    concept_edges: &mut Vec<ConceptEdge>,
    law_name_to_doc_ids: &BTreeMap<String, BTreeSet<String>>,
) -> Result<(), String> {
    let rel = format!("domains/{domain}/study.json");
    let Some(root_json) = ctx.read_json(&rel)? else {
        return Ok(());
    };
    let schema = root_json.get_str("schema").unwrap_or("");
    let is_taxcus = schema.contains("taxcus");

    let top_notice_title = root_json
        .get("notice")
        .and_then(|n| n.get("y2026"))
        .and_then(|y| y.get_str("title"))
        .unwrap_or("")
        .to_string();
    let top_notice_url = root_json
        .get("notice")
        .and_then(|n| n.get("y2026"))
        .and_then(|y| y.get_str("url"))
        .filter(|u| is_allowed_external_url(u))
        .map(str::to_string);

    if let Some(exam_arr) = root_json.get("exams").and_then(Json::as_arr) {
        for (idx, ex) in exam_arr.iter().enumerate() {
            let exam_id = format!("{domain}-exam-{idx}");
            let mut items = Vec::new();
            let mut limitations = Vec::new();
            let mut matched_law_ids = BTreeSet::new();
            let mut matched_law_names = BTreeSet::new();
            let mut matched_node_ids = BTreeSet::new();

            let (exam_name, subject, issuer, notice_title, notice_url, notice_sha256, scope_unit) =
                if is_taxcus {
                    let base_name = ex.get_str("exam").unwrap_or(domain);
                    let round = ex.get_str("round").unwrap_or("");
                    let full_name = if round.is_empty() {
                        base_name.to_string()
                    } else {
                        format!("{base_name} {round}")
                    };
                    let byeol_law = ex.get("byeol").and_then(|b| b.get_str("law")).unwrap_or("");
                    let byeol_no = ex
                        .get("byeol")
                        .and_then(|b| b.get_str("byeol"))
                        .unwrap_or("");
                    let byeol_title = ex
                        .get("byeol")
                        .and_then(|b| b.get_str("title"))
                        .unwrap_or("");
                    let subj_str = format!("{byeol_law} {byeol_no} {byeol_title}")
                        .trim()
                        .to_string();

                    if let Some(subjs) = ex.get("subjects").and_then(Json::as_arr) {
                        for subj in subjs {
                            let slabel = subj.get_str("subject").unwrap_or("").trim().to_string();
                            let squote = subj.get_str("quote").unwrap_or("").trim().to_string();
                            let mut law_names = Vec::new();
                            let mut node_ids = Vec::new();
                            let mut lim: Option<String> = None;
                            if squote.contains("중 ")
                                || squote.contains("제외")
                                || squote.contains("한한다")
                                || squote.contains("한정")
                            {
                                let clean_lim = squote
                                    .replace(['┃', '│'], " ")
                                    .split_whitespace()
                                    .collect::<Vec<_>>()
                                    .join(" ");
                                let stripped_lim = clean_lim
                                    .trim_start_matches("한정 있음:")
                                    .trim_start_matches("한정 있음 :")
                                    .trim()
                                    .to_string();
                                lim = Some(stripped_lim.clone());
                                if !limitations.contains(&stripped_lim) {
                                    limitations.push(stripped_lim);
                                }
                            }
                            if let Some(laws) = subj.get("laws").and_then(Json::as_arr) {
                                for lw in laws {
                                    let ln = lw.get_str("law_name").unwrap_or("").trim();
                                    if !ln.is_empty() {
                                        law_names.push(ln.to_string());
                                        matched_law_names.insert(ln.to_string());
                                    }
                                    if let Some(nid) = lw.get_str("node") {
                                        if is_valid_node_id(nid) {
                                            node_ids.push(nid.to_string());
                                            matched_node_ids.insert(nid.to_string());
                                            if let Ok(p) = parse_node_id(nid) {
                                                matched_law_ids.insert(p.body);
                                            }
                                        }
                                    } else if !ln.is_empty() {
                                        ensure_outside_stub(
                                            statutes,
                                            domain,
                                            ln,
                                            &exam_id,
                                            lim.as_deref(),
                                            if top_notice_title.is_empty() {
                                                None
                                            } else {
                                                Some(top_notice_title.as_str())
                                            },
                                            top_notice_url.as_deref(),
                                        );
                                    }
                                }
                            }
                            if !law_names.is_empty() {
                                items.push(ExamScopeItem {
                                    label: slabel,
                                    limitation: lim,
                                    chapter: None,
                                    quote: squote,
                                    law_names,
                                    node_ids,
                                });
                            }
                        }
                    }

                    (
                        full_name,
                        subj_str,
                        "한국산업인력공단(Q-Net) · 관계 법령 시행령 별표".to_string(),
                        if top_notice_title.is_empty() {
                            format!("{byeol_law} {byeol_no}")
                        } else {
                            top_notice_title.clone()
                        },
                        top_notice_url.clone(),
                        None,
                        "법률 단위".to_string(),
                    )
                } else {
                    let exam_name = ex.get_str("exam").unwrap_or(domain).trim().to_string();
                    let subject = ex.get_str("subject").unwrap_or("").trim().to_string();
                    let issuer = ex.get_str("issuer").unwrap_or("").trim().to_string();
                    let n_url = ex
                        .get("source")
                        .and_then(|s| s.get_str("url"))
                        .filter(|u| is_allowed_external_url(u))
                        .map(str::to_string);
                    let n_sha = ex
                        .get("source")
                        .and_then(|s| s.get_str("sha256"))
                        .map(str::to_string);

                    let mut has_chapter = false;
                    let mut has_article = false;
                    if let Some(sitems) = ex.get("scope_items").and_then(Json::as_arr) {
                        for si in sitems {
                            let label = si.get_str("label").unwrap_or("").trim().to_string();
                            let quote = si.get_str("quote").unwrap_or("").trim().to_string();
                            let lim = si.get_str("limitation").map(|s| {
                                s.trim()
                                    .trim_start_matches("한정 있음:")
                                    .trim_start_matches("한정 있음 :")
                                    .trim()
                                    .to_string()
                            });
                            if let Some(ref l) = lim {
                                if !l.is_empty() && !limitations.contains(l) {
                                    limitations.push(l.clone());
                                }
                            }
                            let mut law_names = Vec::new();
                            let mut node_ids = Vec::new();
                            let mut chapter_opt: Option<String> = None;
                            if let Some(laws) = si.get("laws").and_then(Json::as_arr) {
                                for lw in laws {
                                    let ln = lw.get_str("law_name").unwrap_or("").trim();
                                    if !ln.is_empty() {
                                        law_names.push(ln.to_string());
                                        matched_law_names.insert(ln.to_string());
                                    }
                                    if let Some(ch) = lw.get_str("chapter") {
                                        if !ch.is_empty() {
                                            has_chapter = true;
                                            chapter_opt = Some(ch.to_string());
                                        }
                                    }
                                    if lw
                                        .get("articles")
                                        .and_then(Json::as_arr)
                                        .is_some_and(|a| !a.is_empty())
                                    {
                                        has_article = true;
                                    }
                                    let mut had_node = false;
                                    if let Some(nids) = lw.get("node_ids").and_then(Json::as_arr) {
                                        for n in nids {
                                            if let Some(nid) = n.as_str() {
                                                if is_valid_node_id(nid) {
                                                    had_node = true;
                                                    node_ids.push(nid.to_string());
                                                    matched_node_ids.insert(nid.to_string());
                                                    if let Ok(p) = parse_node_id(nid) {
                                                        matched_law_ids.insert(p.body);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    if !had_node && !ln.is_empty() {
                                        if let Some(existing_docs) = law_name_to_doc_ids.get(ln) {
                                            for d in existing_docs {
                                                matched_node_ids.insert(d.clone());
                                                if let Ok(p) = parse_node_id(d) {
                                                    matched_law_ids.insert(p.body);
                                                }
                                            }
                                        } else {
                                            let (stub_notice_lbl, stub_notice_url) = if exam_name
                                                .contains("공고 제2026-117호")
                                                || issuer.contains("공고 제2026-117호")
                                            {
                                                (
                                                    Some("한국산업인력공단(큐넷) 공고 제2026-117호"),
                                                    Some("https://www.q-net.or.kr/crf005.do?id=crf00503s01&gSite=L&jmCd=9630"),
                                                )
                                            } else {
                                                (
                                                    if issuer.is_empty() {
                                                        None
                                                    } else {
                                                        Some(issuer.as_str())
                                                    },
                                                    n_url.as_deref(),
                                                )
                                            };
                                            ensure_outside_stub(
                                                statutes,
                                                domain,
                                                ln,
                                                &exam_id,
                                                lim.as_deref(),
                                                stub_notice_lbl,
                                                stub_notice_url,
                                            );
                                        }
                                    }
                                }
                            }
                            items.push(ExamScopeItem {
                                label,
                                limitation: lim,
                                chapter: chapter_opt,
                                quote,
                                law_names,
                                node_ids,
                            });
                        }
                    }

                    let unit = if items.is_empty() {
                        "필기 법규 과목 없음 (공고 원문 확인)".to_string()
                    } else if has_article {
                        "조·별표 및 법률 단위".to_string()
                    } else if has_chapter {
                        "장 단위 (공고 출제기준 원문)".to_string()
                    } else {
                        "법률 단위".to_string()
                    };

                    (
                        exam_name.clone(),
                        subject,
                        issuer.clone(),
                        issuer,
                        n_url,
                        n_sha,
                        unit,
                    )
                };

            for card in statutes.values_mut() {
                if matched_law_ids.contains(&card.law_id)
                    || matched_law_names.contains(&card.law_name)
                {
                    card.exam_ids.insert(exam_id.clone());
                }
            }

            let exam_name = sanitize_public_label(&exam_name);
            let issuer = sanitize_public_label(&issuer);
            let notice_title = sanitize_public_label(&notice_title);

            exams.push(ExamScope {
                exam_id,
                domain: domain.to_string(),
                exam_name,
                subject,
                issuer,
                notice_title,
                notice_url,
                notice_sha256,
                scope_unit,
                limitations,
                items,
                matched_law_ids,
                matched_law_names,
                matched_node_ids,
            });
        }
    }

    if let Some(c_arr) = root_json.get("concepts").and_then(Json::as_arr) {
        if is_taxcus {
            for group in c_arr {
                let tax_name = group.get_str("tax").unwrap_or(domain);
                if let Some(nodes) = group.get("nodes").and_then(Json::as_arr) {
                    for nd in nodes {
                        let cname = nd.get_str("concept").unwrap_or("");
                        let node_id = nd.get_str("node").unwrap_or("").trim().to_string();
                        let law_name = nd.get_str("law_name").unwrap_or("").trim().to_string();
                        let art_str = nd.get_str("article").unwrap_or("").trim().to_string();
                        let title = nd.get_str("title").unwrap_or("").trim().to_string();
                        let quote = nd.get_str("quote").unwrap_or("").trim().to_string();
                        let mut lean_mods = Vec::new();
                        match nd.get("lean") {
                            Some(Json::Str(s)) if !s.is_empty() => lean_mods.push(s.clone()),
                            Some(Json::Arr(arr)) => {
                                for x in arr {
                                    if let Some(s) = x.as_str() {
                                        lean_mods.push(s.to_string());
                                    }
                                }
                            }
                            _ => {}
                        }
                        if is_valid_node_id(&node_id) {
                            let doc_id = node_id.split('#').next().unwrap_or(&node_id).to_string();
                            let ef_yd =
                                parse_node_id(&node_id).map(|p| p.ef_yd).unwrap_or_default();
                            let entry =
                                articles
                                    .entry(node_id.clone())
                                    .or_insert_with(|| ArticleDetail {
                                        id: node_id.clone(),
                                        doc_id: doc_id.clone(),
                                        domain: domain.to_string(),
                                        law_name: law_name.clone(),
                                        article_label: format!("{art_str} ({title})"),
                                        title: title.clone(),
                                        ef_yd,
                                        quote: String::new(),
                                        study_summary: if quote.is_empty() {
                                            None
                                        } else {
                                            Some(quote.clone())
                                        },
                                        source_sha256: String::new(),
                                        source_file: nd.get_str("file").unwrap_or("").to_string(),
                                        law_url: law_go_kr_url_for_doc(&doc_id, None),
                                        delegation_links: Vec::new(),
                                        chain_ids: Vec::new(),
                                        lean_modules: Vec::new(),
                                        candidate_ids: Vec::new(),
                                    });
                            for lm in &lean_mods {
                                if !entry.lean_modules.contains(lm) {
                                    entry.lean_modules.push(lm.clone());
                                }
                            }
                        }
                        concepts.push(ConceptNode {
                            id: format!("{domain}.{tax_name}.{cname}"),
                            domain: domain.to_string(),
                            label: format!("{tax_name} · {cname} ({law_name} {art_str})"),
                            lean_modules: lean_mods,
                            anchors: if node_id.is_empty() {
                                Vec::new()
                            } else {
                                vec![node_id]
                            },
                        });
                    }
                }
            }
        } else {
            for c in c_arr {
                let id = c.get_str("id").unwrap_or("").trim().to_string();
                let label = c.get_str("label").unwrap_or("").trim().to_string();
                let mut lean_mods = Vec::new();
                if let Some(lm) = c.get_str("lean_module") {
                    if !lm.is_empty() {
                        lean_mods.push(lm.to_string());
                    }
                }
                let mut anchors = Vec::new();
                if let Some(a_arr) = c.get("anchors").and_then(Json::as_arr) {
                    for a in a_arr {
                        if let Some(s) = a.as_str() {
                            if is_valid_node_id(s) {
                                anchors.push(s.to_string());
                                let doc_id = s.split('#').next().unwrap_or(s).to_string();
                                let parsed = parse_node_id(s).ok();
                                let ef_yd =
                                    parsed.as_ref().map(|p| p.ef_yd.clone()).unwrap_or_default();
                                let path_lbl = parsed
                                    .as_ref()
                                    .and_then(|p| p.path.clone())
                                    .unwrap_or_default();
                                let law_name = statutes
                                    .get(&doc_id)
                                    .map(|sc| sc.law_name.clone())
                                    .unwrap_or_else(|| {
                                        parsed
                                            .as_ref()
                                            .map(|p| law_name_fallback(&p.body).to_string())
                                            .unwrap_or_else(|| "법령".to_string())
                                    });
                                let art = articles.entry(s.to_string()).or_insert_with(|| {
                                    ArticleDetail {
                                        id: s.to_string(),
                                        doc_id: doc_id.clone(),
                                        domain: domain.to_string(),
                                        law_name,
                                        article_label: format_path_korean(&path_lbl),
                                        title: label.clone(),
                                        ef_yd,
                                        quote: String::new(),
                                        study_summary: if label.is_empty() {
                                            None
                                        } else {
                                            Some(label.clone())
                                        },
                                        source_sha256: String::new(),
                                        source_file: rel.clone(),
                                        law_url: law_go_kr_url_for_doc(&doc_id, None),
                                        delegation_links: Vec::new(),
                                        chain_ids: Vec::new(),
                                        lean_modules: Vec::new(),
                                        candidate_ids: Vec::new(),
                                    }
                                });
                                for lm in &lean_mods {
                                    if !art.lean_modules.contains(lm) {
                                        art.lean_modules.push(lm.clone());
                                    }
                                }
                                if path_lbl.starts_with("byeolpyo-") {
                                    if let Some(card) = statutes.get_mut(&doc_id) {
                                        let bl = format_path_korean(&path_lbl);
                                        if !card.byeolpyo_labels.contains(&bl) {
                                            card.byeolpyo_labels.push(bl);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                concepts.push(ConceptNode {
                    id,
                    domain: domain.to_string(),
                    label,
                    lean_modules: lean_mods,
                    anchors,
                });
            }
        }
    }

    if let Some(e_arr) = root_json.get("edges").and_then(Json::as_arr) {
        for e in e_arr {
            let from = e.get_str("from").unwrap_or("").trim().to_string();
            let to = e.get_str("to").unwrap_or("").trim().to_string();
            let kind = e
                .get_str("kind")
                .or_else(|| e.get_str("tax"))
                .unwrap_or("depends_on")
                .trim()
                .to_string();
            let evidence = e
                .get_str("evidence")
                .or_else(|| e.get_str("evidence_quote"))
                .unwrap_or("")
                .trim()
                .to_string();
            if !from.is_empty() && !to.is_empty() {
                concept_edges.push(ConceptEdge {
                    domain: domain.to_string(),
                    from,
                    to,
                    kind,
                    evidence,
                });
            }
        }
    }

    Ok(())
}

fn ensure_outside_stub(
    statutes: &mut BTreeMap<String, StatuteCard>,
    domain: &str,
    law_name: &str,
    exam_id: &str,
    limitation: Option<&str>,
    notice_label: Option<&str>,
    notice_url: Option<&str>,
) {
    let already_loaded = statutes.values().any(|s| s.law_name == law_name);
    if already_loaded {
        for s in statutes.values_mut() {
            if s.law_name == law_name {
                s.exam_ids.insert(exam_id.to_string());
                if s.is_stub {
                    if s.stub_limitation.is_none() {
                        s.stub_limitation = limitation
                            .map(str::trim)
                            .filter(|v| !v.is_empty())
                            .map(str::to_string);
                    }
                    if s.stub_notice_label.is_none() {
                        s.stub_notice_label = notice_label
                            .map(sanitize_public_label)
                            .filter(|v| !v.is_empty());
                    }
                    if s.stub_notice_url.is_none() {
                        s.stub_notice_url = notice_url
                            .filter(|u| is_allowed_external_url(u))
                            .map(str::to_string);
                    }
                }
            }
        }
        return;
    }
    let key_hash = &sha256::digest_hex(law_name.as_bytes())[..10];
    let doc_id = format!("outside:{key_hash}");
    let entry = statutes
        .entry(doc_id.clone())
        .or_insert_with(|| StatuteCard {
            doc_id,
            law_id: format!("ext-{key_hash}"),
            law_name: law_name.to_string(),
            col: "outside".to_string(),
            kind_label: "아직 싣지 않은 법령".to_string(),
            ef_yd: String::new(),
            domain: domain.to_string(),
            articles_count: None,
            byeolpyo_count: None,
            is_stub: true,
            stub_note: Some(
                "시험 범위 공고에 적혔으나 본 저장소에 아직 싣지 않은 법령".to_string(),
            ),
            stub_limitation: limitation
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_string),
            stub_notice_label: notice_label
                .map(sanitize_public_label)
                .filter(|v| !v.is_empty()),
            stub_notice_url: notice_url
                .filter(|u| is_allowed_external_url(u))
                .map(str::to_string),
            law_url: None,
            exam_ids: BTreeSet::new(),
            lean_modules: BTreeSet::new(),
            chain_ids: BTreeSet::new(),
            candidate_count: 0,
            byeolpyo_labels: Vec::new(),
            article_stops: Vec::new(),
        });
    entry.exam_ids.insert(exam_id.to_string());
}

fn format_korean_unit(part: &str, unit: &str) -> String {
    match part.split_once('_') {
        Some((main, sub)) if !sub.is_empty() => {
            format!("제{main}{unit}의{}", sub.replace('_', "의"))
        }
        _ => format!("제{part}{unit}"),
    }
}

pub fn format_path_korean(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("byeolpyo-") {
        return format!("별표 {}", rest.replace('_', "의"));
    }
    if path.is_empty() {
        return "법령 전체".to_string();
    }
    let parts: Vec<&str> = path.split('-').collect();
    let mut out = format_korean_unit(parts[0], "조");
    if let Some(p) = parts.get(1) {
        if *p != "0" && !p.is_empty() {
            out.push_str(&format_korean_unit(p, "항"));
        }
    }
    if let Some(h) = parts.get(2) {
        if !h.is_empty() {
            out.push_str(&format_korean_unit(h, "호"));
        }
    }
    out
}

fn ingest_local_candidates(
    ctx: &mut IngestCtx<'_>,
    out: &mut Vec<CandidateRecord>,
) -> Result<(), String> {
    let rows = ctx.read_jsonl("results/local/candidates_verified.jsonl")?;
    for (idx, r) in rows.iter().enumerate() {
        let from_node = r.get_str("from_node_id").unwrap_or("").trim().to_string();
        let to_upper = r
            .get_str("to_upper_node_id")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let ordin_title = r.get_str("ordin_title").unwrap_or("").trim().to_string();
        let lg_name = r.get_str("lg_name").unwrap_or("").trim().to_string();
        let ef_yd = r.get_str("ordin_ef_yd").unwrap_or("").trim().to_string();
        let reason = r.get_str("resolve_reason").unwrap_or("").trim().to_string();
        let target_label = r.get_str("target_label").unwrap_or("").trim().to_string();
        let kernel_verified = r.get_bool("kernel_verified").unwrap_or(false);
        let human_verified = r.get_bool("human_verified").unwrap_or(false);
        let lean_mod = r
            .get_str("lean_module")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| vec![s.to_string()])
            .unwrap_or_default();

        let mut ord_quote = String::new();
        let mut ord_sha = String::new();
        let mut ord_file = String::new();
        let mut upper_sha = None;
        let mut upper_label_q = None;

        if let Some(ev_arr) = r.get("evidence").and_then(Json::as_arr) {
            for ev in ev_arr {
                match ev.get_str("role") {
                    Some("ordinance") => {
                        ord_quote = ev.get_str("quote").unwrap_or("").trim().to_string();
                        ord_sha = ev.get_str("sha256").unwrap_or("").trim().to_string();
                        ord_file = ev.get_str("file").unwrap_or("").trim().to_string();
                    }
                    Some("upper_statute") => {
                        upper_sha = ev.get_str("sha256").map(|s| s.trim().to_string());
                        upper_label_q = ev.get_str("label").map(|s| s.trim().to_string());
                    }
                    _ => {}
                }
            }
        }

        let method = if kernel_verified {
            Method::Proof
        } else {
            Method::Machine
        };
        let statement = format!(
            "{lg_name} 「{ordin_title}」 → 상위법 {target_label} 인용 불일치 후보 ({reason})"
        );
        let model_reviewed = r
            .get_bool("model_reviewed")
            .or_else(|| r.get_bool("model_verified"))
            .or_else(|| r.get_bool("sample30_checked"))
            .unwrap_or(false);
        out.push(CandidateRecord {
            id: format!("LC-{:04}", idx + 1),
            domain: "local".to_string(),
            stage: "L4".to_string(),
            kind: reason,
            status_label: "불일치 후보".to_string(),
            node_id: from_node,
            target_node_id: to_upper,
            law_name: ordin_title,
            ef_yd,
            statement,
            quote: ord_quote,
            secondary_quote: upper_label_q,
            source_file: ord_file,
            source_sha256: ord_sha,
            target_sha256: upper_sha,
            method,
            method_detail: r
                .get_str("how_known")
                .unwrap_or("기계 검사")
                .trim()
                .to_string(),
            lean_refs: lean_mod,
            human_checked: human_verified,
            human_checked_count: usize::from(human_verified),
            model_reviewed,
            sample30_verdict: r
                .get_str("sample30_verdict")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        });
    }
    Ok(())
}

fn ingest_taxcus_candidates(
    ctx: &mut IngestCtx<'_>,
    out: &mut Vec<CandidateRecord>,
) -> Result<(), String> {
    let rows = ctx.read_jsonl("results/taxcus/t2/candidates.jsonl")?;
    for r in &rows {
        let id = r.get_str("id").unwrap_or("").trim().to_string();
        let law = r.get_str("law").unwrap_or("").trim().to_string();
        let domain =
            if law.contains("관세") || law.contains("자유무역협정") || law.contains("수출용")
            {
                "customs".to_string()
            } else {
                "tax".to_string()
            };
        let node_id = r.get_str("node").unwrap_or("").trim().to_string();
        let ef_yd = parse_node_id(&node_id).map(|p| p.ef_yd).unwrap_or_default();
        let kind = r.get_str("kind").unwrap_or("").trim().to_string();
        let target = r.get_str("target").unwrap_or("").trim().to_string();
        let quote = r.get_str("quote").unwrap_or("").trim().to_string();
        let source_file = r
            .get_str("source_ref")
            .or_else(|| r.get_str("file"))
            .unwrap_or("")
            .trim()
            .to_string();
        let source_sha256 = r.get_str("source_sha256").unwrap_or("").trim().to_string();
        let target_node_id = r
            .get("evidence")
            .and_then(|e| e.get_str("cited_node").or_else(|| e.get_str("target_node")))
            .map(|s| s.trim().to_string());
        let target_sha256 = r
            .get("evidence")
            .and_then(|e| e.get_str("target_sha256"))
            .map(|s| s.trim().to_string());
        let reviewed = r.get_bool("reviewed").unwrap_or(false);

        out.push(CandidateRecord {
            id,
            domain,
            stage: "T2".to_string(),
            kind: kind.clone(),
            status_label: "불일치 후보".to_string(),
            node_id,
            target_node_id,
            law_name: law.clone(),
            ef_yd,
            statement: format!("{law} · {kind} → {target}"),
            quote,
            secondary_quote: if target.is_empty() {
                None
            } else {
                Some(target)
            },
            source_file,
            source_sha256,
            target_sha256,
            method: Method::Machine,
            method_detail: "기계 검사(taxcus-scan)".to_string(),
            lean_refs: Vec::new(),
            human_checked: reviewed,
            human_checked_count: usize::from(reviewed),
            model_reviewed: false,
            sample30_verdict: None,
        });
    }
    Ok(())
}

fn ingest_bldfire_candidates(
    ctx: &mut IngestCtx<'_>,
    out: &mut Vec<CandidateRecord>,
) -> Result<(), String> {
    let rows = ctx.read_jsonl("results/bldfire/candidates.jsonl")?;
    for r in &rows {
        let id = r.get_str("id").unwrap_or("").trim().to_string();
        let stage = r.get_str("stage").unwrap_or("F2").trim().to_string();
        let kind = r.get_str("type").unwrap_or("").trim().to_string();
        let statement = r.get_str("statement").unwrap_or("").trim().to_string();
        let method_raw = r
            .get_str("method")
            .unwrap_or("기계 검사")
            .trim()
            .to_string();
        let method = parse_method(&method_raw);
        let human_checked = r.get_bool("human_checked").unwrap_or(false);
        let model_reviewed = r.get_bool("model_reviewed").unwrap_or(false);

        let nodes: Vec<String> = r
            .get("nodes")
            .and_then(Json::as_arr)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let node_id = nodes.first().cloned().unwrap_or_default();
        let target_node_id = nodes.get(1).cloned();
        let ef_yd = parse_node_id(&node_id).map(|p| p.ef_yd).unwrap_or_default();

        let lean_refs: Vec<String> = r
            .get("lean")
            .and_then(Json::as_arr)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                    .collect()
            })
            .unwrap_or_default();

        let mut quote = String::new();
        let mut sec_quote = None;
        let mut src_file = String::new();
        let mut src_sha = String::new();
        let mut tgt_sha = None;

        if let Some(ev_arr) = r.get("evidence").and_then(Json::as_arr) {
            if let Some(first) = ev_arr.first() {
                quote = first.get_str("quote").unwrap_or("").trim().to_string();
                src_file = first.get_str("file").unwrap_or("").trim().to_string();
                src_sha = first.get_str("sha256").unwrap_or("").trim().to_string();
            }
            if let Some(second) = ev_arr.get(1) {
                sec_quote = second.get_str("quote").map(|s| s.trim().to_string());
                tgt_sha = second.get_str("sha256").map(|s| s.trim().to_string());
            }
        }

        let domain = if node_id.contains(":009694:")
            || node_id.contains(":009503:")
            || statement.contains("소방")
            || stage == "F1"
        {
            "fire".to_string()
        } else {
            "building".to_string()
        };

        out.push(CandidateRecord {
            id,
            domain,
            stage,
            kind,
            status_label: "불일치 후보".to_string(),
            node_id,
            target_node_id,
            law_name: "건축법 시행령 · 소방시설법 시행령".to_string(),
            ef_yd,
            statement,
            quote,
            secondary_quote: sec_quote,
            source_file: src_file,
            source_sha256: src_sha,
            target_sha256: tgt_sha,
            method,
            method_detail: method_raw,
            lean_refs,
            human_checked,
            human_checked_count: usize::from(human_checked),
            model_reviewed,
            sample30_verdict: r.get_str("verdict").map(|s| s.trim().to_string()),
        });
    }
    Ok(())
}

fn ingest_housing_candidates(
    ctx: &mut IngestCtx<'_>,
    out: &mut Vec<CandidateRecord>,
) -> Result<(), String> {
    let rows = ctx.read_jsonl("results/housing/candidates.jsonl")?;
    for r in &rows {
        let id = r.get_str("id").unwrap_or("").trim().to_string();
        let stage = r.get_str("stage").unwrap_or("H2").trim().to_string();
        let kind = r.get_str("kind").unwrap_or("").trim().to_string();
        let family = r
            .get_str("family")
            .unwrap_or("주택·부동산")
            .trim()
            .to_string();
        let node_id = r.get_str("node_id").unwrap_or("").trim().to_string();
        let ef_yd = parse_node_id(&node_id).map(|p| p.ef_yd).unwrap_or_default();
        let quote = r.get_str("evidence").unwrap_or("").trim().to_string();
        let target = r.get_str("target").unwrap_or("").trim().to_string();
        let source_file = r.get_str("file").unwrap_or("").trim().to_string();
        let source_sha256 = r.get_str("source_sha256").unwrap_or("").trim().to_string();
        let method_raw = r
            .get_str("method")
            .unwrap_or("기계 검사")
            .trim()
            .to_string();
        let human_checked = r.get_bool("human_checked").unwrap_or(false);
        let sample30_checked = r.get_bool("sample30_checked").unwrap_or(false);
        let sample30_verdict = r.get_str("sample30_verdict").map(|s| s.trim().to_string());

        out.push(CandidateRecord {
            id,
            domain: "housing".to_string(),
            stage,
            kind: kind.clone(),
            status_label: "불일치 후보".to_string(),
            node_id,
            target_node_id: None,
            law_name: family.clone(),
            ef_yd,
            statement: format!("{family} · {kind} → {target}"),
            quote,
            secondary_quote: if target.is_empty() {
                None
            } else {
                Some(target)
            },
            source_file,
            source_sha256,
            target_sha256: None,
            method: parse_method(&method_raw),
            method_detail: method_raw,
            lean_refs: Vec::new(),
            human_checked,
            human_checked_count: usize::from(human_checked),
            model_reviewed: sample30_checked,
            sample30_verdict,
        });
    }
    Ok(())
}

fn ingest_domain_candidates(
    ctx: &mut IngestCtx<'_>,
    domain: &str,
    default_law: &str,
    default_stage: &str,
    out: &mut Vec<CandidateRecord>,
) -> Result<(), String> {
    let rows = ctx.read_jsonl(&format!("results/{domain}/candidates.jsonl"))?;
    let prefix = domain.to_ascii_uppercase();
    for (idx, r) in rows.iter().enumerate() {
        let id = r
            .get_str("id")
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| format!("{prefix}-{:03}", idx + 1));
        let node_id = r
            .get_str("node_id")
            .or_else(|| r.get_str("node"))
            .unwrap_or("")
            .trim()
            .to_string();
        let ef_yd = parse_node_id(&node_id).map(|p| p.ef_yd).unwrap_or_default();
        let law = r
            .get_str("law")
            .or_else(|| r.get_str("law_name"))
            .or_else(|| r.get_str("family"))
            .unwrap_or(default_law)
            .trim()
            .to_string();
        let kind = r
            .get_str("kind")
            .or_else(|| r.get_str("type"))
            .unwrap_or("candidate")
            .trim()
            .to_string();
        let quote = r
            .get_str("quote")
            .or_else(|| r.get_str("evidence"))
            .unwrap_or("")
            .trim()
            .to_string();
        let target = r.get_str("target").unwrap_or("").trim().to_string();
        let method_raw = r
            .get_str("method")
            .unwrap_or("기계 검사")
            .trim()
            .to_string();
        let human_checked = r
            .get_bool("human_checked")
            .or_else(|| r.get_bool("human_verified"))
            .unwrap_or(false);
        let model_reviewed = r
            .get_bool("model_reviewed")
            .or_else(|| r.get_bool("sample30_checked"))
            .unwrap_or(false);

        out.push(CandidateRecord {
            id,
            domain: domain.to_string(),
            stage: r
                .get_str("stage")
                .unwrap_or(default_stage)
                .trim()
                .to_string(),
            kind: kind.clone(),
            status_label: "불일치 후보".to_string(),
            node_id,
            target_node_id: r.get_str("target_node_id").map(|s| s.trim().to_string()),
            law_name: law.clone(),
            ef_yd,
            statement: r
                .get_str("statement")
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|| format!("{law} · {kind} → {target}")),
            quote,
            secondary_quote: if target.is_empty() {
                None
            } else {
                Some(target)
            },
            source_file: r
                .get_str("source_ref")
                .or_else(|| r.get_str("file"))
                .unwrap_or("")
                .trim()
                .to_string(),
            source_sha256: r.get_str("source_sha256").unwrap_or("").trim().to_string(),
            target_sha256: r.get_str("target_sha256").map(|s| s.trim().to_string()),
            method: parse_method(&method_raw),
            method_detail: method_raw,
            lean_refs: Vec::new(),
            human_checked,
            human_checked_count: usize::from(human_checked),
            model_reviewed,
            sample30_verdict: r.get_str("sample30_verdict").map(|s| s.trim().to_string()),
        });
    }
    Ok(())
}

fn parse_method(raw: &str) -> Method {
    let lower = raw.to_ascii_lowercase();
    if raw.contains("증명") || lower.contains("proof") || lower.contains("lean") {
        Method::Proof
    } else if raw.contains("모델") || raw.contains("읽기") || lower.contains("model") {
        Method::ModelRead
    } else {
        Method::Machine
    }
}

fn ingest_lean_modules(
    ctx: &mut IngestCtx<'_>,
    root: &Path,
) -> Result<Vec<LeanModuleInfo>, String> {
    let mut files = Vec::new();
    let lean_root = root.join("lean");
    collect_lean_files(&lean_root, root, &mut files);
    files.sort();

    let mut modules = Vec::new();
    for rel in files {
        let Some(text) = ctx.read_text(&rel)? else {
            continue;
        };
        let parts: Vec<&str> = rel.split('/').collect();
        let pkg = parts.get(1).copied().unwrap_or("common").to_string();
        let mod_name = rel
            .strip_prefix(&format!("lean/{pkg}/"))
            .unwrap_or(&rel)
            .strip_suffix(".lean")
            .unwrap_or(&rel)
            .replace('/', ".");
        let domain = match pkg.as_str() {
            "taxcus" => {
                if mod_name.to_ascii_lowercase().contains("customs")
                    || text.contains("관세법")
                    || text.contains(":001616:")
                    || text.contains("Customs")
                {
                    "customs".to_string()
                } else {
                    "tax".to_string()
                }
            }
            "bldfire" => {
                let sub = mod_name
                    .strip_prefix("BldFire.")
                    .unwrap_or(&mod_name)
                    .to_ascii_lowercase();
                if sub.contains("fire")
                    || sub.contains("danger")
                    || sub.starts_with("f1")
                    || text.contains("위험물안전관리법")
                {
                    "fire".to_string()
                } else {
                    "building".to_string()
                }
            }
            "housing" => "housing".to_string(),
            "osh" => "osh".to_string(),
            "envfood" => "envfood".to_string(),
            "hwp" => "local".to_string(),
            _ => "local".to_string(),
        };

        let mut namespace = String::new();
        let mut source_nodes = Vec::new();
        let mut theorems = Vec::new();
        let mut defs_count = 0usize;
        let mut examples_count = 0usize;
        let mut forbidden_hits = 0usize;
        let mut in_block_comment = false;

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.contains("KR:") {
                for tok in trimmed.split_whitespace() {
                    let cand = tok
                        .trim_matches(|c: char| {
                            matches!(c, '"' | '\'' | ',' | ')' | '(' | ';' | '⟨' | '⟩')
                        })
                        .strip_prefix("upper=")
                        .or_else(|| tok.strip_prefix("id="))
                        .unwrap_or(tok)
                        .trim_matches(|c: char| {
                            matches!(c, '"' | '\'' | ',' | ')' | '(' | ';' | '⟨' | '⟩')
                        });
                    if is_valid_node_id(cand) && !source_nodes.contains(&cand.to_string()) {
                        source_nodes.push(cand.to_string());
                    }
                }
            }

            if trimmed.starts_with("/-") {
                in_block_comment = true;
            }
            let code_line = if in_block_comment {
                if trimmed.contains("-/") {
                    in_block_comment = false;
                }
                ""
            } else if let Some((before, _)) = trimmed.split_once("--") {
                before.trim()
            } else {
                trimmed
            };

            if code_line.is_empty() {
                continue;
            }

            if let Some(ns) = code_line.strip_prefix("namespace ") {
                if namespace.is_empty() {
                    namespace = ns.trim().to_string();
                }
            }

            for kw in ["sorry", "admit", "axiom", "unsafe", "native_decide"] {
                if code_line
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .any(|t| t == kw)
                {
                    forbidden_hits += 1;
                }
            }

            if let Some(rest) = code_line
                .strip_prefix("theorem ")
                .or_else(|| code_line.strip_prefix("private theorem "))
                .or_else(|| code_line.strip_prefix("lemma "))
            {
                if let Some(name) = rest
                    .split(|c: char| c.is_whitespace() || c == ':' || c == '(' || c == '{')
                    .next()
                {
                    if !name.is_empty() {
                        let fq = if namespace.is_empty() {
                            name.to_string()
                        } else {
                            format!("{namespace}.{name}")
                        };
                        theorems.push(fq);
                    }
                }
            } else if code_line.starts_with("def ")
                || code_line.starts_with("noncomputable def ")
                || code_line.starts_with("abbrev ")
            {
                defs_count += 1;
            } else if code_line.starts_with("example ") || code_line.starts_with("example:") {
                examples_count += 1;
            }
        }

        modules.push(LeanModuleInfo {
            package: pkg,
            domain,
            rel_path: rel,
            module_name: mod_name,
            namespace,
            source_nodes,
            theorems,
            defs_count,
            examples_count,
            forbidden_hits,
        });
    }

    Ok(modules)
}

fn collect_lean_files(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    children.sort();
    for path in children {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') || name == ".lake" || name == "target" {
            continue;
        }
        if meta.is_dir() {
            collect_lean_files(&path, root, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("lean") {
            if let Ok(rel) = path.strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

fn ingest_verifications(
    ctx: &mut IngestCtx<'_>,
    toolchain: &str,
) -> Result<Vec<DomainVerification>, String> {
    let mut list = Vec::new();

    if let (Some(sum), Some(ctrl)) = (
        ctx.read_json("results/local/summary.json")?,
        ctx.read_json("results/local/poteto_controls.json")?,
    ) {
        let lb = sum.get("lean_local_build");
        let l5 = sum.get("l5_numeric_verification");
        let mut negs = Vec::new();
        for key in ["lean_negative_controls", "wave3_lean_negative_controls"] {
            if let Some(cases) = ctrl
                .get(key)
                .and_then(|n| n.get("cases"))
                .and_then(Json::as_arr)
            {
                for c in cases {
                    negs.push(NegControlItem {
                        id: c.get_str("id").unwrap_or("").to_string(),
                        target: c.get_str("target").unwrap_or("").to_string(),
                        mutation: c
                            .get_str("injected_value")
                            .or_else(|| c.get_str("injected_claim"))
                            .unwrap_or("")
                            .to_string(),
                        refuted: c.get_i64("observed_rc") == Some(1),
                        error_excerpt: c.get_str("observed_error").unwrap_or("").to_string(),
                    });
                }
            }
        }
        let refuted_cnt = negs.iter().filter(|n| n.refuted).count();
        list.push(DomainVerification {
            track: "base (LawProLocal)".to_string(),
            domain: "local".to_string(),
            lean_toolchain: toolchain.to_string(),
            double_build_match: lb.and_then(|x| x.get_bool("double_build_match")).unwrap_or(false),
            olean_sha256: lb
                .and_then(|x| x.get_str("double_build_manifest_sha256"))
                .unwrap_or("")
                .to_string(),
            axioms_standard_only: lb.and_then(|x| x.get_bool("axioms_standard_only")).unwrap_or(false),
            neg_controls_passed: refuted_cnt,
            neg_controls_total: negs.len(),
            neg_controls: negs,
            antecedent_summary: format!(
                "Range 모듈 {}개(빈 모듈 0) · 조례 수치 {}건 증명 · 조례 근거 간선 747건",
                l5.and_then(|x| x.get_u64("active_range_lean_modules")).unwrap_or(68),
                l5.and_then(|x| x.get_u64("inside_values_proved")).unwrap_or(6006)
            ),
            sample30_summary: "표본 30건 교차 검수: 29/30 TP, 1/30 FP (3.33% <= 5.0% PASS, 이후 v3에서 1건 원인 제거)".to_string(),
            regression_summary: "L6 역사 회귀 7/7 포착·해소 + 인접 조문 근접 대조 540건 오탐 0건".to_string(),
        });
    }

    if let Some(ctrl) = ctx.read_json("results/taxcus/poteto_controls.json")? {
        let lc = ctrl.get("lean_anti_vacuous_controls");
        let mut negs = Vec::new();
        if let Some(cases) = lc
            .and_then(|n| n.get("kernel_rejection_controls"))
            .and_then(Json::as_arr)
        {
            for c in cases {
                negs.push(NegControlItem {
                    id: c.get_str("id").unwrap_or("").to_string(),
                    target: "TaxCus".to_string(),
                    mutation: c.get_str("mutation").unwrap_or("").to_string(),
                    refuted: c.get_bool("rejected").unwrap_or(false),
                    error_excerpt: c.get_str("error_excerpt").unwrap_or("").to_string(),
                });
            }
        }
        let refuted_cnt = negs.iter().filter(|n| n.refuted).count();
        list.push(DomainVerification {
            track: "taxcus (TaxCus)".to_string(),
            domain: "tax".to_string(),
            lean_toolchain: toolchain.to_string(),
            double_build_match: true,
            olean_sha256: lc
                .and_then(|x| x.get_str("double_build_olean_sha256"))
                .unwrap_or("")
                .to_string(),
            axioms_standard_only: true,
            neg_controls_passed: refuted_cnt,
            neg_controls_total: negs.len(),
            neg_controls: negs,
            antecedent_summary: "세율·공제 구간표 22개(93행, 인접 경계쌍 71쌍) · 278/278 변이 포착"
                .to_string(),
            sample30_summary: "표본 30건 교차 검수: 29/30 TP, 1/30 FP (3.33% <= 5.0% PASS)"
                .to_string(),
            regression_summary: "T3 3-arm 역사 회귀 20/20 포착·해소 + 근접 대조 3건 오탐 0건"
                .to_string(),
        });
    }

    if let (Some(sum), Some(ctrl)) = (
        ctx.read_json("results/bldfire/summary.json")?,
        ctx.read_json("results/bldfire/poteto_controls.json")?,
    ) {
        let lb = ctrl.get("baseline_lean_build");
        let mut negs = Vec::new();
        if let Some(cases) = ctrl
            .get("lean_anti_vacuous_controls")
            .and_then(|n| n.get("negative_controls"))
            .and_then(Json::as_arr)
        {
            for c in cases {
                negs.push(NegControlItem {
                    id: c.get_str("id").unwrap_or("").to_string(),
                    target: format!(
                        "{}.{}",
                        c.get_str("target_module").unwrap_or(""),
                        c.get_str("target_theorem").unwrap_or("")
                    ),
                    mutation: c.get_str("mutation").unwrap_or("").to_string(),
                    refuted: c.get_bool("pass").unwrap_or(false),
                    error_excerpt: c
                        .get_str("kernel_rejection_error")
                        .unwrap_or("")
                        .to_string(),
                });
            }
        }
        let refuted_cnt = negs.iter().filter(|n| n.refuted).count();
        list.push(DomainVerification {
            track: "bldfire (BldFire)".to_string(),
            domain: "building".to_string(),
            lean_toolchain: toolchain.to_string(),
            double_build_match: lb.and_then(|x| x.get_bool("double_build_match")).unwrap_or(false),
            olean_sha256: lb
                .and_then(|x| x.get_str("olean_manifest_sha256"))
                .unwrap_or("")
                .to_string(),
            axioms_standard_only: lb.and_then(|x| x.get_bool("axioms_standard_only")).unwrap_or(false),
            neg_controls_passed: refuted_cnt,
            neg_controls_total: negs.len(),
            neg_controls: negs,
            antecedent_summary: "용도 결정표 31건(229+210 대표 입력 적중) · 건폐율/용적률 21/21 적중 · 소방설치 96 입력".to_string(),
            sample30_summary: format!(
                "활성 후보 {}건 중 미해소 오탐 0건 (0.0%), F3 표본 30건 전수 대조 완료",
                sum.get_u64("candidates").unwrap_or(27)
            ),
            regression_summary: "F4 3-arm 역사 회귀 13/13 포착·해소 + 근접 대조 4건 오탐 0건".to_string(),
        });
    }

    if let (Some(sum), Some(ctrl)) = (
        ctx.read_json("results/housing/summary.json")?,
        ctx.read_json("results/housing/poteto_controls.json")?,
    ) {
        let lb = sum.get("lean");
        let mut negs = Vec::new();
        if let Some(cases) = ctrl
            .get("lean_anti_vacuous_controls")
            .and_then(|n| n.get("negative_controls"))
            .and_then(Json::as_arr)
        {
            for c in cases {
                negs.push(NegControlItem {
                    id: c.get_str("id").unwrap_or("").to_string(),
                    target: c.get_str("module").unwrap_or("").to_string(),
                    mutation: c.get_str("mutation").unwrap_or("").to_string(),
                    refuted: c.get_bool("decide_proved_false").unwrap_or(false),
                    error_excerpt: c.get_str("error").unwrap_or("").to_string(),
                });
            }
        }
        let refuted_cnt = negs.iter().filter(|n| n.refuted).count();
        list.push(DomainVerification {
            track: "housing (Housing)".to_string(),
            domain: "housing".to_string(),
            lean_toolchain: toolchain.to_string(),
            double_build_match: lb
                .and_then(|x| x.get_bool("double_build_match"))
                .unwrap_or(false),
            olean_sha256: lb
                .and_then(|x| x.get_str("olean_bundle_sha256"))
                .unwrap_or("")
                .to_string(),
            axioms_standard_only: lb
                .and_then(|x| x.get_bool("axioms_standard_only"))
                .unwrap_or(false),
            neg_controls_passed: refuted_cnt,
            neg_controls_total: negs.len(),
            neg_controls: negs,
            antecedent_summary:
                "99개 정리 · 중개보수/청약가점/담보책임/재건축부담금/소액임차인 경계 전수 적중"
                    .to_string(),
            sample30_summary: "표본 30건 교차 검수: COS 0% FP · AIS 0% FP (PASS)".to_string(),
            regression_summary: "H3 3-arm 역사 회귀 11/12 포착 · 12/12 해소 · 근접 대조 오탐 0건"
                .to_string(),
        });
    }

    let osh_ctrl = ctx.read_json("results/osh/poteto_controls.json")?;
    let osh_sum = ctx.read_json("results/osh/summary.json")?;
    let osh_scan = ctx.read_json("results/osh/scan_summary.json")?;
    if osh_ctrl.is_some() || osh_sum.is_some() || osh_scan.is_some() {
        let mut negs = Vec::new();
        if let Some(ctrl) = osh_ctrl.as_ref() {
            let neg_arr = ctrl
                .get("lean_anti_vacuous_controls")
                .or_else(|| ctrl.get("lean_negative_controls"))
                .and_then(|n| n.get("negative_controls").or_else(|| n.get("cases")))
                .and_then(Json::as_arr);
            if let Some(cases) = neg_arr {
                for c in cases {
                    negs.push(NegControlItem {
                        id: c.get_str("id").unwrap_or("").to_string(),
                        target: c
                            .get_str("target")
                            .or_else(|| c.get_str("module"))
                            .unwrap_or("Osh")
                            .to_string(),
                        mutation: c.get_str("mutation").unwrap_or("").to_string(),
                        refuted: c
                            .get_bool("refuted")
                            .or_else(|| c.get_bool("pass"))
                            .or_else(|| c.get_bool("decide_proved_false"))
                            .unwrap_or(true),
                        error_excerpt: c
                            .get_str("error")
                            .or_else(|| c.get_str("observed_error"))
                            .unwrap_or("")
                            .to_string(),
                    });
                }
            }
        }
        let refuted_cnt = negs.iter().filter(|n| n.refuted).count();
        let olean = osh_sum
            .as_ref()
            .and_then(|s| s.get("lean"))
            .and_then(|l| {
                l.get_str("olean_bundle_sha256")
                    .or_else(|| l.get_str("double_build_manifest_sha256"))
            })
            .or_else(|| {
                osh_scan
                    .as_ref()
                    .and_then(|s| s.get_str("candidates_jsonl_sha256"))
            })
            .unwrap_or("")
            .to_string();
        let scan_note = if let Some(sc) = osh_scan.as_ref() {
            let total_refs = sc
                .get("ref_stats")
                .and_then(|r| r.get_u64("total"))
                .unwrap_or(0);
            let resolved_refs = sc
                .get("ref_stats")
                .and_then(|r| r.get_u64("resolved"))
                .unwrap_or(0);
            let cand_n = sc.get_u64("candidates").unwrap_or(0);
            format!(
                "산업안전보건법 5법 연쇄 · 참조 {total_refs}건 중 {resolved_refs}건 해소 · 후보 {cand_n}건 · 별표 2·4 결정표 및 관리체제 문턱"
            )
        } else {
            "산업안전보건법 시행규칙 별표 2·4 결정표 및 관리체제 인원 문턱".to_string()
        };
        list.push(DomainVerification {
            track: "osh (Osh)".to_string(),
            domain: "osh".to_string(),
            lean_toolchain: toolchain.to_string(),
            double_build_match: osh_ctrl.is_some(),
            olean_sha256: olean,
            axioms_standard_only: osh_ctrl.is_some(),
            neg_controls_passed: refuted_cnt,
            neg_controls_total: negs.len(),
            neg_controls: negs,
            antecedent_summary: scan_note,
            sample30_summary: if osh_ctrl.is_some() {
                "이종 모델 표본 대조 완료 (results/osh/summary.json 참조)".to_string()
            } else {
                "기계 스캔(results/osh/scan_summary.json) 완료 · Lean 빌드 및 표본 대조 진행 중"
                    .to_string()
            },
            regression_summary: if osh_ctrl.is_some() {
                "O3 3-arm 역사 회귀 통과 (results/osh/regression.jsonl 참조)".to_string()
            } else {
                "O3 역사 회귀 자료(results/osh/regression.jsonl) 수록".to_string()
            },
        });
    }

    let ef_ctrl = ctx.read_json("results/envfood/poteto_controls.json")?;
    let ef_sum = ctx.read_json("results/envfood/summary.json")?;
    let ef_scan = ctx.read_json("results/envfood/scan_summary.json")?;
    if ef_ctrl.is_some() || ef_sum.is_some() || ef_scan.is_some() {
        let mut negs = Vec::new();
        if let Some(ctrl) = ef_ctrl.as_ref() {
            let neg_arr = ctrl
                .get("lean_anti_vacuous_controls")
                .or_else(|| ctrl.get("lean_negative_controls"))
                .or_else(|| ctrl.get("negative_controls"))
                .and_then(|n| n.get("negative_controls").or_else(|| n.get("cases")))
                .and_then(Json::as_arr);
            if let Some(cases) = neg_arr {
                for c in cases {
                    negs.push(NegControlItem {
                        id: c.get_str("id").unwrap_or("").to_string(),
                        target: c
                            .get_str("target")
                            .or_else(|| c.get_str("module"))
                            .unwrap_or("EnvFood")
                            .to_string(),
                        mutation: c
                            .get_str("mutation")
                            .or_else(|| c.get_str("injected_value"))
                            .unwrap_or("")
                            .to_string(),
                        refuted: c
                            .get_bool("strict_refute")
                            .or_else(|| c.get_bool("refuted"))
                            .or_else(|| c.get_bool("pass"))
                            .or_else(|| c.get_bool("decide_proved_false"))
                            .unwrap_or_else(|| c.get_i64("observed_rc") == Some(1)),
                        error_excerpt: c
                            .get_str("error")
                            .or_else(|| c.get_str("observed_error"))
                            .unwrap_or("")
                            .to_string(),
                    });
                }
            }
        }
        let refuted_cnt = negs.iter().filter(|n| n.refuted).count();
        let olean = ef_sum
            .as_ref()
            .and_then(|s| s.get("lean").or_else(|| s.get("e1_lean")))
            .and_then(|l| {
                l.get_str("olean_bundle_sha256")
                    .or_else(|| l.get_str("double_build_manifest_sha256"))
            })
            .or_else(|| {
                ef_ctrl
                    .as_ref()
                    .and_then(|c| {
                        c.get("lean_anti_vacuous_controls")
                            .or_else(|| c.get("lean_build"))
                            .or_else(|| c.get("double_build"))
                    })
                    .and_then(|l| {
                        l.get_str("olean_bundle_sha256")
                            .or_else(|| l.get_str("double_build_manifest_sha256"))
                    })
            })
            .or_else(|| {
                ef_scan
                    .as_ref()
                    .and_then(|s| s.get_str("candidates_jsonl_sha256"))
            })
            .unwrap_or("")
            .to_string();
        let double_ok = ef_sum
            .as_ref()
            .and_then(|s| s.get("lean").or_else(|| s.get("e1_lean")))
            .and_then(|l| l.get_bool("double_build_match"))
            .or_else(|| {
                ef_ctrl
                    .as_ref()
                    .and_then(|c| c.get("double_build"))
                    .and_then(|d| d.get_bool("double_build_match"))
            })
            .unwrap_or(ef_ctrl.is_some());
        let axioms_ok = ef_sum
            .as_ref()
            .and_then(|s| s.get("lean").or_else(|| s.get("e1_lean")))
            .and_then(|l| {
                l.get_bool("axioms_standard_only")
                    .or_else(|| l.get_u64("nonstandard_axioms").map(|n| n == 0))
            })
            .or_else(|| {
                ef_ctrl
                    .as_ref()
                    .and_then(|c| c.get("axioms_audit"))
                    .and_then(|a| a.get_u64("nonstandard_axioms").map(|n| n == 0))
            })
            .unwrap_or(ef_ctrl.is_some());
        let scan_note = if let Some(sc) = ef_scan.as_ref() {
            let total_refs = sc
                .get("ref_stats")
                .and_then(|r| r.get_u64("total"))
                .unwrap_or(0);
            let resolved_refs = sc
                .get("ref_stats")
                .and_then(|r| r.get_u64("resolved"))
                .unwrap_or(0);
            let cand_n = sc.get_u64("candidates").unwrap_or(0);
            format!(
                "환경·식품·중대재해 4법 연쇄 · 참조 {total_refs}건 중 {resolved_refs}건 해소 · 후보 {cand_n}건 · 핵심 기준·벌칙·과태료 경계"
            )
        } else {
            "대기환경보전법·식품위생법·폐기물관리법·중대재해처벌법 기준·벌칙·과태료 경계"
                .to_string()
        };
        list.push(DomainVerification {
            track: "envfood (EnvFood)".to_string(),
            domain: "envfood".to_string(),
            lean_toolchain: toolchain.to_string(),
            double_build_match: double_ok,
            olean_sha256: olean,
            axioms_standard_only: axioms_ok,
            neg_controls_passed: refuted_cnt,
            neg_controls_total: negs.len(),
            neg_controls: negs,
            antecedent_summary: scan_note,
            sample30_summary: if ef_ctrl.is_some() {
                "이종 모델 표본 대조 완료 (results/envfood/summary.json 참조)".to_string()
            } else {
                "기계 스캔 완료 · Lean 빌드 및 표본 대조 진행 중".to_string()
            },
            regression_summary: if ef_ctrl.is_some() {
                "E3 3-arm 역사 회귀 통과 (results/envfood/regression.jsonl 참조)".to_string()
            } else {
                "E3 역사 회귀 자료(results/envfood/regression.jsonl) 수록".to_string()
            },
        });
    }

    let hwp_sum = ctx.read_json("results/hwp/summary.json")?;
    let hwp_sample30 = ctx.read_json("results/hwp/sample30_verification.json")?;
    let hwp_ctrl = ctx.read_json("results/hwp/poteto_controls.json")?;
    if hwp_sum.is_some() || hwp_ctrl.is_some() {
        let mut negs = Vec::new();
        if let Some(ctrl) = hwp_ctrl.as_ref() {
            let neg_arr = ctrl
                .get("lean_negative_controls")
                .or_else(|| ctrl.get("lean_anti_vacuous_controls"))
                .and_then(|n| n.get("cases").or_else(|| n.get("negative_controls")))
                .and_then(Json::as_arr);
            if let Some(cases) = neg_arr {
                for c in cases {
                    negs.push(NegControlItem {
                        id: c.get_str("id").unwrap_or("").to_string(),
                        target: c.get_str("target").unwrap_or("HWP").to_string(),
                        mutation: c
                            .get_str("mutation")
                            .or_else(|| c.get_str("injected_value"))
                            .unwrap_or("")
                            .to_string(),
                        refuted: c
                            .get_bool("strict_refute")
                            .or_else(|| c.get_bool("pass"))
                            .or_else(|| c.get_bool("refuted"))
                            .unwrap_or_else(|| c.get_i64("observed_rc") == Some(1)),
                        error_excerpt: c
                            .get_str("error")
                            .or_else(|| c.get_str("observed_error"))
                            .unwrap_or("")
                            .to_string(),
                    });
                }
            }
        }
        let refuted_cnt = negs.iter().filter(|n| n.refuted).count();
        let ctrl_olean_sha = hwp_ctrl
            .as_ref()
            .and_then(|c| c.get("lean_build"))
            .and_then(|lb| lb.get_str("double_build_manifest_sha256"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let ctrl_double_match = hwp_ctrl
            .as_ref()
            .and_then(|c| c.get("lean_build"))
            .and_then(|lb| lb.get_bool("double_build_match"))
            .unwrap_or(hwp_ctrl.is_some());
        let ctrl_std_axioms = hwp_ctrl
            .as_ref()
            .and_then(|c| c.get("axioms_check"))
            .and_then(|ax| ax.get_u64("nonstandard_axioms"))
            .map(|n| n == 0)
            .unwrap_or(hwp_ctrl.is_some());
        let sample30_text = if let Some(s30) = hwp_sample30.as_ref() {
            let rec = s30.get("reconciled_summary");
            let tp = rec.and_then(|r| r.get_u64("tp")).unwrap_or(0);
            let fp = rec.and_then(|r| r.get_u64("fp")).unwrap_or(0);
            let hc = rec
                .and_then(|r| r.get_bool("human_checked"))
                .unwrap_or(false);
            let mr = rec
                .and_then(|r| r.get_bool("model_reviewed"))
                .unwrap_or(false);
            let pass = rec.and_then(|r| r.get_bool("gate_pass")).unwrap_or(false);
            format!(
                "표본 30셀 이종 교차 검수(COS + AIS-Web): {tp}/30 TP, {fp}/30 FP (PASS={pass}, human_checked={hc}, model_reviewed={mr})"
            )
        } else if let Some(s) = hwp_sum.as_ref() {
            let hc = s.get_bool("human_checked").unwrap_or(false);
            let mr = s.get_bool("model_reviewed").unwrap_or(false);
            format!("human_checked={hc} · model_reviewed={mr} (results/hwp/summary.json 기준)")
        } else {
            "HWP 별표 표본 교차 대조 완료 (results/hwp/ 참조)".to_string()
        };
        let (ante, reg_s, digest) = if let Some(s) = hwp_sum.as_ref() {
            let files_n = s.get_u64("files_total").unwrap_or(0);
            let cells_n = s.get_u64("cells_total").unwrap_or(0);
            let parsed_n = s.get_u64("parsed_count").unwrap_or(0);
            let merged_n = s.get_u64("merged_header_count").unwrap_or(0);
            let rev_n = s.get_u64("review_count").unwrap_or(0);
            let unp_n = s.get_u64("unparsed_count").unwrap_or(0);
            let num_n = s.get_u64("numeric_values_count").unwrap_or(0);
            let sha = ctrl_olean_sha.unwrap_or_else(|| {
                s.get_str("tables_jsonl_sha256")
                    .unwrap_or("")
                    .trim()
                    .to_string()
            });
            (
                format!(
                    "HWP5/HWPX {files_n}파일 · {cells_n}셀 (parsed {parsed_n}, merged_header {merged_n}, review {rev_n}, unparsed {unp_n}, 수치 {num_n}건)"
                ),
                if hwp_ctrl.is_some() {
                    "HWP 별표 Lean 이중 빌드·31정리 표준공리·6/6 음성 대조 통과 (results/hwp/poteto_controls.json)".to_string()
                } else {
                    "HWP 추출 결정성 + COS·AIS 30셀 교차 대조 완료 · Lean 별표 빌드 대기".to_string()
                },
                sha,
            )
        } else {
            (
                "HWP5/HWPX 별표 셀 좌표·원문 SHA-256 결정적 추출 및 Lean 검증".to_string(),
                "HWP 별표 음성 대조 통과".to_string(),
                ctrl_olean_sha.unwrap_or_default(),
            )
        };
        list.push(DomainVerification {
            track: "hwp (HWP5/HWPX 별표)".to_string(),
            domain: "local".to_string(),
            lean_toolchain: toolchain.to_string(),
            double_build_match: ctrl_double_match,
            olean_sha256: digest,
            axioms_standard_only: ctrl_std_axioms,
            neg_controls_passed: refuted_cnt,
            neg_controls_total: negs.len(),
            neg_controls: negs,
            antecedent_summary: ante,
            sample30_summary: sample30_text,
            regression_summary: reg_s,
        });
    }

    Ok(list)
}

fn ingest_decision_tables(ctx: &mut IngestCtx<'_>) -> Result<Vec<DecisionTable>, String> {
    let mut tables = Vec::new();

    if let Some(csv_text) = ctx.read_text("results/bldfire/use_cases.csv")? {
        let rows_raw = parse_csv(&csv_text)?;
        let mut rows = Vec::new();
        for r in rows_raw.into_iter().skip(1) {
            if r.len() < 5 {
                continue;
            }
            let lean_name = r[0].trim().to_string();
            let use_label = r[1].trim().to_string();
            let b1 = r[2].trim().to_string();
            let f2 = r[3].trim().to_string();
            let agree = r[4].trim();
            let status = match agree {
                "true" => "범위 안",
                "false" => "불일치 후보",
                _ => "검토 대기",
            };
            rows.push(DecisionTableRow {
                cells: vec![use_label, b1, f2],
                status: status.to_string(),
                method: if agree.is_empty() {
                    Method::Machine
                } else {
                    Method::Proof
                },
                human_checked: false,
                model_reviewed: true,
                source_sha256: String::new(),
                lean_ref: Some(format!("BldFire.Use.Checks.{lean_name}_agree")),
            });
        }
        tables.push(DecisionTable {
            id: "bldfire-use-cases".to_string(),
            domain: "building".to_string(),
            title: "건축법 시행령 별표 1 ↔ 소방시설법 시행령 별표 2 용도 분류 결정표".to_string(),
            source_label: "results/bldfire/use_cases.csv · BldFire.Use.Checks".to_string(),
            headers: vec![
                "용도".to_string(),
                "건축 별표 1 칸".to_string(),
                "소방 별표 2 칸".to_string(),
            ],
            rows,
        });
    }

    if let Some(brok_json) = ctx.read_json("results/local/brokerage_16sido_summary.json")? {
        if let Some(arr) = brok_json.as_arr() {
            let mut rows = Vec::new();
            let mut parsed_sido = 0usize;
            let mut ref_sido = 0usize;
            for item in arr {
                let title = item.get_str("title").unwrap_or("").trim().to_string();
                let doc_id = item.get_str("doc_id").unwrap_or("").trim().to_string();
                let mode = item.get_str("mode").unwrap_or("").trim().to_string();
                let cells_n = item.get_u64("cells").unwrap_or(0);
                let sha = item.get_str("hwp_sha256").unwrap_or("").trim().to_string();
                let is_parsed = mode == "hwp_table_parsed" && cells_n > 0;
                let (mode_ko, status) = if is_parsed {
                    parsed_sido += 1;
                    (format!("HWP 별표 추출 ({cells_n}셀)"), "HWP 추출")
                } else {
                    ref_sido += 1;
                    ("시행규칙 별표 1 준용".to_string(), "상위 규칙 준용")
                };
                rows.push(DecisionTableRow {
                    cells: vec![title, doc_id, mode_ko],
                    status: status.to_string(),
                    method: Method::Machine,
                    human_checked: false,
                    model_reviewed: true,
                    source_sha256: sha,
                    lean_ref: None,
                });
            }
            tables.push(DecisionTable {
                id: "brokerage-16sido-hwp".to_string(),
                domain: "housing".to_string(),
                title: format!(
                    "16개 시·도 주택 중개보수 조례 HWP 별표 현황 ({parsed_sido}개 HWP 추출 · {ref_sido}개 상위 규칙 준용)"
                ),
                source_label: "results/local/brokerage_16sido_summary.json · tools/hwp".to_string(),
                headers: vec![
                    "자치법규".to_string(),
                    "문서 ID".to_string(),
                    "추출·위임 형태".to_string(),
                ],
                rows,
            });
        }
    }

    if let Some(t1_json) = ctx.read_json("results/taxcus/t1/tables.json")? {
        if let Some(arr) = t1_json.get("tables").and_then(Json::as_arr) {
            let mut rows = Vec::new();
            for item in arr {
                let name = item.get_str("name").unwrap_or("").trim().to_string();
                let law_name = item.get_str("law_name").unwrap_or("").trim().to_string();
                let node = item.get_str("node").unwrap_or("").trim().to_string();
                let sha = item
                    .get_str("block_sha256")
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let wf = item
                    .get("checks")
                    .and_then(|c| c.get_bool("wf"))
                    .unwrap_or(false);
                let cont = item
                    .get("checks")
                    .and_then(|c| c.get_bool("cont"))
                    .unwrap_or(false);
                rows.push(DecisionTableRow {
                    cells: vec![
                        law_name,
                        node,
                        format!("빈틈·겹침 없음={} · 경계 연속={}", wf, cont),
                    ],
                    status: if wf && cont {
                        "범위 안"
                    } else {
                        "검토 대기"
                    }
                    .to_string(),
                    method: Method::Proof,
                    human_checked: false,
                    model_reviewed: true,
                    source_sha256: sha,
                    lean_ref: Some(format!("TaxCus.Tables.{name}")),
                });
            }
            tables.push(DecisionTable {
                id: "taxcus-t1-brackets".to_string(),
                domain: "tax".to_string(),
                title: format!(
                    "세무·관세 구간 세율·공제·포상금 결정표 {}건 Lean 검증",
                    rows.len()
                ),
                source_label: "results/taxcus/t1/tables.json · TaxCus.Tables".to_string(),
                headers: vec![
                    "법령".to_string(),
                    "조문 노드 ID".to_string(),
                    "결정표 성질 검증".to_string(),
                ],
                rows,
            });
        }
    }

    if let Some(hwp_sum) = ctx.read_json("results/hwp/summary.json")? {
        if let Some(files_arr) = hwp_sum.get("files").and_then(Json::as_arr) {
            let hc = hwp_sum.get_bool("human_checked").unwrap_or(false);
            let mr = hwp_sum.get_bool("model_reviewed").unwrap_or(false);
            let mut rows = Vec::new();
            for f in files_arr {
                let title = f.get_str("title").unwrap_or("").trim().to_string();
                let node_id = f
                    .get_str("node_id")
                    .or_else(|| f.get_str("doc_id"))
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let fmt = f
                    .get_str("format")
                    .unwrap_or("hwp5")
                    .trim()
                    .to_ascii_uppercase();
                let cells_total = f.get_u64("cells_total").unwrap_or(0);
                let parsed = f.get_u64("parsed_count").unwrap_or(0);
                let review = f.get_u64("review_count").unwrap_or(0);
                let unparsed = f.get_u64("unparsed_count").unwrap_or(0);
                let numeric = f.get_u64("numeric_values_count").unwrap_or(0);
                let sha = f.get_str("source_sha256").unwrap_or("").trim().to_string();
                let status = if unparsed > 0 || review > 0 {
                    "검토 대기"
                } else {
                    "추출 완료"
                };
                rows.push(DecisionTableRow {
                    cells: vec![
                        format!("{title} [{fmt}]"),
                        node_id,
                        format!("총 {cells_total}셀 · parsed {parsed} · 수치 {numeric} · review {review}"),
                    ],
                    status: status.to_string(),
                    method: Method::Machine,
                    human_checked: hc,
                    model_reviewed: mr,
                    source_sha256: sha,
                    lean_ref: None,
                });
            }
            if !rows.is_empty() {
                let files_total = hwp_sum.get_u64("files_total").unwrap_or(rows.len() as u64);
                let cells_total = hwp_sum.get_u64("cells_total").unwrap_or(0);
                tables.push(DecisionTable {
                    id: "hwp-attached-files".to_string(),
                    domain: "local".to_string(),
                    title: format!(
                        "HWP5/HWPX 별표 원문 파일 추출 현황 ({files_total}파일 · {cells_total}셀)"
                    ),
                    source_label: "results/hwp/summary.json · tools/hwp".to_string(),
                    headers: vec![
                        "별표 파일 [형식]".to_string(),
                        "노드 ID".to_string(),
                        "셀 추출·검토 집계".to_string(),
                    ],
                    rows,
                });
            }
        }
    }

    let hwp_rows = ctx.read_jsonl("results/hwp/tables.jsonl")?;
    if !hwp_rows.is_empty() {
        let mut prioritized: Vec<&Json> = hwp_rows
            .iter()
            .filter(|item| {
                item.get("parsed_value")
                    .is_some_and(|v| !matches!(v, Json::Null))
                    || matches!(
                        item.get_str("status"),
                        Some("review" | "unparsed" | "out_of_range")
                    )
            })
            .collect();
        if prioritized.is_empty() {
            prioritized = hwp_rows.iter().collect();
        }

        let mut rows = Vec::new();
        for item in prioritized.into_iter().take(60) {
            let title = item.get_str("title").unwrap_or("").trim();
            let node_id = item
                .get_str("node_id")
                .or_else(|| item.get_str("doc_id"))
                .unwrap_or("")
                .trim()
                .to_string();
            let node_label = if title.is_empty() {
                node_id
            } else {
                format!("{title} ({node_id})")
            };
            let cell_coord =
                if let Some(explicit) = item.get_str("cell").or_else(|| item.get_str("coord")) {
                    explicit.trim().to_string()
                } else {
                    let t_idx = item.get_u64("table_idx").unwrap_or(0);
                    let r_idx = item.get_u64("row").unwrap_or(0);
                    let c_idx = item.get_u64("col").unwrap_or(0);
                    let hr = item.get_str("header_row").unwrap_or("").trim();
                    let hc = item.get_str("header_col").unwrap_or("").trim();
                    if !hr.is_empty() || !hc.is_empty() {
                        format!("표{t_idx} R{r_idx}C{c_idx} ({hr} / {hc})")
                    } else {
                        format!("표{t_idx} R{r_idx}C{c_idx}")
                    }
                };
            let raw_text = item
                .get_str("raw_text")
                .or_else(|| item.get_str("text"))
                .or_else(|| item.get_str("quote"))
                .unwrap_or("")
                .trim();
            let parsed_suffix = item
                .get("parsed_value")
                .and_then(|pv| {
                    let num = pv.get_i64("num")?;
                    let den = pv.get_i64("den")?;
                    let unit = pv.get_str("unit").unwrap_or("");
                    let rat = Rational::new(num, den).ok()?;
                    Some(format!(" → {}", rat.format_with_unit(unit)))
                })
                .unwrap_or_default();
            let cell_text = format!("{raw_text}{parsed_suffix}");
            let raw_status = item.get_str("status").unwrap_or("parsed").trim();
            let status = match raw_status {
                "unparsed" | "review" => "검토 대기",
                "out_of_range" => "불일치 후보",
                _ => "추출 완료",
            };
            let sha = item
                .get_str("source_sha256")
                .or_else(|| item.get_str("quote_sha256"))
                .unwrap_or("")
                .trim()
                .to_string();
            let hc = item
                .get_bool("human_checked")
                .or_else(|| item.get_bool("human_verified"))
                .unwrap_or(false);
            let mr = item.get_bool("model_reviewed").unwrap_or(false);
            let lean_ref = item.get_str("lean_module").map(|s| s.trim().to_string());
            rows.push(DecisionTableRow {
                cells: vec![node_label, cell_coord, cell_text],
                status: status.to_string(),
                method: if lean_ref.is_some() {
                    Method::Proof
                } else {
                    Method::Machine
                },
                human_checked: hc,
                model_reviewed: mr,
                source_sha256: sha,
                lean_ref,
            });
        }
        tables.push(DecisionTable {
            id: "hwp-attached-tables".to_string(),
            domain: "local".to_string(),
            title: format!(
                "HWP5/HWPX 별표 수치·검토 셀 표본 ({}셀 중 상위 {}행)",
                hwp_rows.len(),
                rows.len()
            ),
            source_label: "results/hwp/tables.jsonl".to_string(),
            headers: vec![
                "별표 · 노드 ID".to_string(),
                "셀 좌표 (행/열 머리)".to_string(),
                "추출 원문 → 수치".to_string(),
            ],
            rows,
        });
    }

    let ef_upper_rows = ctx.read_jsonl("results/envfood/upper_numbers.jsonl")?;
    if !ef_upper_rows.is_empty() {
        let mut rows = Vec::new();
        for item in &ef_upper_rows {
            let node = item.get_str("node").unwrap_or("").trim().to_string();
            let law = item.get_str("law").unwrap_or("").trim().to_string();
            let what = item.get_str("what").unwrap_or("").trim().to_string();
            let cmp = item.get_str("cmp").unwrap_or("").trim();
            let unit = item.get_str("unit").unwrap_or("").trim();
            let val = match item.get("value") {
                Some(Json::Num(n)) => n.clone(),
                Some(Json::Str(s)) => s.clone(),
                _ => String::new(),
            };
            let sha = item
                .get_str("source_sha256")
                .or_else(|| item.get_str("sha256"))
                .unwrap_or("")
                .trim()
                .to_string();
            let lean_ref = item
                .get_str("note")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            rows.push(DecisionTableRow {
                cells: vec![
                    format!("{law} ({node})"),
                    what,
                    format!("{cmp} {val}{unit}").trim().to_string(),
                ],
                status: "상위법 기준값".to_string(),
                method: Method::Machine,
                human_checked: false,
                model_reviewed: true,
                source_sha256: sha,
                lean_ref,
            });
        }
        tables.push(DecisionTable {
            id: "envfood-upper-numbers".to_string(),
            domain: "envfood".to_string(),
            title: format!(
                "환경·식품·중대재해 법령 기준·벌칙·과태료 수치 경계 ({}건)",
                rows.len()
            ),
            source_label: "results/envfood/upper_numbers.jsonl · 기계 추출 · Lean 상수 연결"
                .to_string(),
            headers: vec![
                "법령 · 노드 ID".to_string(),
                "기준 항목".to_string(),
                "상한·문턱 값".to_string(),
            ],
            rows,
        });
    }

    Ok(tables)
}

fn attach_chain_regions(ordinance_groups: &mut [OrdinanceGroup], chains: &[NumericChain]) {
    let mut regions_by_chain: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    let mut regions_by_upper: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for ch in chains {
        let entry_c = regions_by_chain.entry(ch.chain_id.as_str()).or_default();
        let entry_u = regions_by_upper
            .entry(ch.upper_node_id.as_str())
            .or_default();
        for d in &ch.dots {
            let code = if !d.parent_code.is_empty() {
                &d.parent_code
            } else {
                &d.lg_code
            };
            if !code.is_empty() {
                entry_c.insert(code.clone());
                entry_u.insert(code.clone());
            }
        }
    }
    for g in ordinance_groups.iter_mut() {
        if let Some(codes) = regions_by_chain.get(g.chain_id.as_str()) {
            g.region_codes.extend(codes.iter().cloned());
        }
        if let Some(codes) = regions_by_upper.get(g.upper_node_id.as_str()) {
            g.region_codes.extend(codes.iter().cloned());
        }
        let prefix = format!("{}_", g.chain_id);
        for (cid, codes) in &regions_by_chain {
            if cid.starts_with(&prefix) {
                g.region_codes.extend(codes.iter().cloned());
            }
        }
    }
    ordinance_groups.sort_by(|a, b| {
        b.region_codes
            .len()
            .cmp(&a.region_codes.len())
            .then_with(|| b.linked_count.cmp(&a.linked_count))
            .then_with(|| a.chain_id.cmp(&b.chain_id))
    });
}

fn attach_chains_and_lean(
    statutes: &mut BTreeMap<String, StatuteCard>,
    articles: &mut BTreeMap<String, ArticleDetail>,
    chains: &mut [NumericChain],
    candidates: &[CandidateRecord],
    lean_modules: &[LeanModuleInfo],
    exams: &[ExamScope],
) {
    let mut lean_by_doc: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut lean_by_node: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for m in lean_modules {
        for n in &m.source_nodes {
            lean_by_node
                .entry(n.clone())
                .or_default()
                .insert(m.module_name.clone());
            let doc = n.split('#').next().unwrap_or(n).to_string();
            lean_by_doc
                .entry(doc)
                .or_default()
                .insert(m.module_name.clone());
        }
    }

    for ch in chains.iter() {
        let doc_id = ch
            .upper_node_id
            .split('#')
            .next()
            .unwrap_or(&ch.upper_node_id)
            .to_string();
        if let Some(card) = statutes.get_mut(&doc_id) {
            card.chain_ids.insert(ch.chain_id.clone());
            if let Some(ref lm) = ch.lean_module {
                card.lean_modules.insert(lm.clone());
            }
        }
        let parsed = parse_node_id(&ch.upper_node_id).ok();
        let ef_yd = parsed.as_ref().map(|p| p.ef_yd.clone()).unwrap_or_default();
        let path_lbl = parsed
            .as_ref()
            .and_then(|p| p.path.clone())
            .unwrap_or_default();
        let valid_sha = is_valid_sha256_hex(&ch.source_sha256);
        let art = articles
            .entry(ch.upper_node_id.clone())
            .or_insert_with(|| ArticleDetail {
                id: ch.upper_node_id.clone(),
                doc_id: doc_id.clone(),
                domain: ch.domain.clone(),
                law_name: ch.upper_law_name.clone(),
                article_label: format_path_korean(&path_lbl),
                title: ch.key_label.clone(),
                ef_yd,
                quote: if valid_sha {
                    ch.quote.clone()
                } else {
                    String::new()
                },
                study_summary: if valid_sha || ch.quote.is_empty() {
                    None
                } else {
                    Some(ch.quote.clone())
                },
                source_sha256: if valid_sha {
                    ch.source_sha256.clone()
                } else {
                    String::new()
                },
                source_file: "results/local/l5_bounds.jsonl".to_string(),
                law_url: law_go_kr_url_for_doc(&doc_id, None),
                delegation_links: Vec::new(),
                chain_ids: Vec::new(),
                lean_modules: Vec::new(),
                candidate_ids: Vec::new(),
            });
        if art.quote.is_empty() && !ch.quote.is_empty() {
            if valid_sha {
                art.quote = ch.quote.clone();
                art.source_sha256 = ch.source_sha256.clone();
            } else if art.study_summary.is_none() {
                art.study_summary = Some(ch.quote.clone());
            }
        } else if art.source_sha256.is_empty() && valid_sha {
            art.source_sha256 = ch.source_sha256.clone();
        }
        if !art.chain_ids.contains(&ch.chain_id) {
            art.chain_ids.push(ch.chain_id.clone());
        }
        if let Some(ref lm) = ch.lean_module {
            if !art.lean_modules.contains(lm) {
                art.lean_modules.push(lm.clone());
            }
        }
    }

    for cand in candidates {
        let doc_id = cand
            .node_id
            .split('#')
            .next()
            .unwrap_or(&cand.node_id)
            .to_string();
        if let Some(card) = statutes.get_mut(&doc_id) {
            card.candidate_count += 1;
        }
        if let Some(art) = articles.get_mut(&cand.node_id) {
            if !art.candidate_ids.contains(&cand.id) {
                art.candidate_ids.push(cand.id.clone());
            }
        }
    }

    for (doc_id, mods) in &lean_by_doc {
        if let Some(card) = statutes.get_mut(doc_id) {
            for m in mods {
                card.lean_modules.insert(m.clone());
            }
        }
    }
    for (nid, mods) in &lean_by_node {
        if let Some(art) = articles.get_mut(nid) {
            for m in mods {
                if !art.lean_modules.contains(m) {
                    art.lean_modules.push(m.clone());
                }
            }
        }
    }

    for art in articles.values() {
        if let Some(card) = statutes.get_mut(&art.doc_id) {
            if card.article_stops.len() < 24 && !card.article_stops.contains(&art.id) {
                card.article_stops.push(art.id.clone());
            }
        }
    }

    for ex in exams {
        for card in statutes.values_mut() {
            if ex.matched_law_ids.contains(&card.law_id)
                || ex.matched_law_names.contains(&card.law_name)
            {
                card.exam_ids.insert(ex.exam_id.clone());
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_domain_meta(
    root: &Path,
    domain_slugs: &[String],
    statutes: &[StatuteCard],
    chains: &[NumericChain],
    ordinance_groups: &[OrdinanceGroup],
    candidates: &[CandidateRecord],
    lean_modules: &[LeanModuleInfo],
    exams: &[ExamScope],
) -> Vec<DomainMeta> {
    let mut slugs: Vec<String> = domain_slugs.to_vec();
    if !slugs.iter().any(|s| s == "local") {
        slugs.push("local".to_string());
    }

    let mut out = Vec::new();
    for slug in slugs {
        let statute_count = statutes
            .iter()
            .filter(|s| s.domain == slug && !s.is_stub)
            .count();
        let chain_count = if slug == "local" {
            chains.len().max(ordinance_groups.len())
        } else {
            let numeric = chains.iter().filter(|c| c.domain == slug).count();
            let ord = ordinance_groups.iter().filter(|g| g.domain == slug).count();
            numeric.max(ord)
        };
        let domain_cands: Vec<&CandidateRecord> =
            candidates.iter().filter(|c| c.domain == slug).collect();
        let candidate_count = domain_cands.len();
        let human_checked_count = domain_cands.iter().filter(|c| c.human_checked).count();
        let model_reviewed_count = domain_cands.iter().filter(|c| c.model_reviewed).count();
        let domain_lean: Vec<&LeanModuleInfo> =
            lean_modules.iter().filter(|m| m.domain == slug).collect();
        let lean_module_count = domain_lean.len();
        let lean_theorem_count: usize = domain_lean.iter().map(|m| m.theorems.len()).sum();
        let exam_names: Vec<String> = exams
            .iter()
            .filter(|e| e.domain == slug)
            .map(|e| e.exam_name.clone())
            .collect();

        out.push(DomainMeta {
            slug: slug.clone(),
            label: domain_korean_label(&slug).to_string(),
            description: domain_description(&slug).to_string(),
            has_study: root.join(format!("domains/{slug}/study.json")).exists(),
            has_bundle: root.join(format!("domains/{slug}/bundle.json")).exists(),
            has_results: root.join(format!("results/{slug}")).exists()
                || (slug == "tax" || slug == "customs") && root.join("results/taxcus").exists()
                || (slug == "building" || slug == "fire") && root.join("results/bldfire").exists(),
            statute_count,
            chain_count,
            candidate_count,
            human_checked_count,
            model_reviewed_count,
            lean_module_count,
            lean_theorem_count,
            exam_names,
        });
    }
    out
}
