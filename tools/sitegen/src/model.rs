use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Method {
    Proof,
    Machine,
    ModelRead,
}

impl Method {
    pub fn badge_text(self) -> &'static str {
        match self {
            Method::Proof => "λ 증명",
            Method::Machine => "기계",
            Method::ModelRead => "읽기",
        }
    }

    pub fn full_label(self) -> &'static str {
        match self {
            Method::Proof => "증명",
            Method::Machine => "기계 검사",
            Method::ModelRead => "모델 읽기",
        }
    }

    pub fn css_class(self) -> &'static str {
        match self {
            Method::Proof => "badge--lean",
            Method::Machine => "badge--machine",
            Method::ModelRead => "badge--read",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Method::Proof => "proof",
            Method::Machine => "machine",
            Method::ModelRead => "read",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LgUnit {
    pub lg_code: String,
    pub level: String,
    pub full_name: String,
    pub name: String,
    pub parent_code: String,
    pub parent_name: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputDigest {
    pub rel_path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainMeta {
    pub slug: String,
    pub label: String,
    pub description: String,
    pub has_study: bool,
    pub has_bundle: bool,
    pub has_results: bool,
    pub statute_count: usize,
    pub chain_count: usize,
    pub candidate_count: usize,
    pub human_checked_count: usize,
    pub model_reviewed_count: usize,
    pub lean_module_count: usize,
    pub lean_theorem_count: usize,
    pub exam_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatuteCard {
    pub doc_id: String,
    pub law_id: String,
    pub law_name: String,
    pub col: String,
    pub kind_label: String,
    pub ef_yd: String,
    pub domain: String,
    pub articles_count: Option<u64>,
    pub byeolpyo_count: Option<u64>,
    pub is_stub: bool,
    pub stub_note: Option<String>,
    pub stub_limitation: Option<String>,
    pub stub_notice_label: Option<String>,
    pub stub_notice_url: Option<String>,
    pub law_url: Option<String>,
    pub exam_ids: BTreeSet<String>,
    pub lean_modules: BTreeSet<String>,
    pub chain_ids: BTreeSet<String>,
    pub candidate_count: usize,
    pub byeolpyo_labels: Vec<String>,
    pub article_stops: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleDetail {
    pub id: String,
    pub doc_id: String,
    pub domain: String,
    pub law_name: String,
    pub article_label: String,
    pub title: String,
    pub ef_yd: String,
    pub quote: String,
    pub study_summary: Option<String>,
    pub source_sha256: String,
    pub source_file: String,
    pub law_url: Option<String>,
    pub delegation_links: Vec<DelegationLink>,
    pub chain_ids: Vec<String>,
    pub lean_modules: Vec<String>,
    pub candidate_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegationLink {
    pub kind: String,
    pub target_label: String,
    pub target_node_id: String,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rational {
    pub num: i64,
    pub den: i64,
}

impl Rational {
    pub fn new(num: i64, den: i64) -> Result<Self, String> {
        if den <= 0 {
            return Err(format!("rational denominator must be > 0, got {den}"));
        }
        Ok(Self { num, den })
    }

    pub fn as_f64(self) -> f64 {
        (self.num as f64) / (self.den as f64)
    }

    pub fn le(self, other: Self) -> bool {
        (self.num as i128) * (other.den as i128) <= (other.num as i128) * (self.den as i128)
    }

    pub fn ge(self, other: Self) -> bool {
        (self.num as i128) * (other.den as i128) >= (other.num as i128) * (self.den as i128)
    }

    pub fn format_with_unit(self, unit: &str) -> String {
        if unit == "won" {
            let v = self.num / self.den;
            if v >= 10_000 && v % 10_000 == 0 {
                return format!("{}만원", format_int(v / 10_000));
            }
            return format!("{}원", format_int(v));
        }
        if unit == "ratio" {
            if self.den == 100 {
                return format!("{}%", self.num);
            }
            if self.den == 1000 {
                let pct = (self.num as f64) / 10.0;
                return format!("1천분의 {} ({:.1}%)", self.num, pct);
            }
            if self.den == 10000 {
                let pct = (self.num as f64) / 100.0;
                return format!("{}/10000 ({:.2}%)", self.num, pct);
            }
            if self.den == 1 {
                return format!("{}배", self.num);
            }
            return format!("{}/{}", self.num, self.den);
        }
        if self.den == 1 {
            format!("{} {}", format_int(self.num), unit)
        } else {
            format!("{}/{} {}", self.num, self.den, unit)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundOp {
    Le { hi: Rational },
    Between { lo: Rational, hi: Rational },
    Pm { base: Rational, delta: Rational },
}

impl BoundOp {
    pub fn interval(&self) -> (Rational, Rational) {
        match *self {
            BoundOp::Le { hi } => (Rational { num: 0, den: 1 }, hi),
            BoundOp::Between { lo, hi } => (lo, hi),
            BoundOp::Pm { base, delta } => {
                let den = base.den.saturating_mul(delta.den);
                let lo_num = base.num.saturating_mul(delta.den.saturating_sub(delta.num));
                let hi_num = base.num.saturating_mul(delta.den.saturating_add(delta.num));
                (Rational { num: lo_num, den }, Rational { num: hi_num, den })
            }
        }
    }

    pub fn contains(&self, val: Rational) -> bool {
        let (lo, hi) = self.interval();
        val.ge(lo) && val.le(hi)
    }

    pub fn label(&self, unit: &str) -> String {
        let (lo, hi) = self.interval();
        match self {
            BoundOp::Le { .. } => format!("[0, {}]", hi.format_with_unit(unit)),
            BoundOp::Between { .. } => {
                format!(
                    "[{}, {}]",
                    lo.format_with_unit(unit),
                    hi.format_with_unit(unit)
                )
            }
            BoundOp::Pm { base, delta } => format!(
                "{} ± {} → [{}, {}]",
                base.format_with_unit(unit),
                delta.format_with_unit(unit),
                lo.format_with_unit(unit),
                hi.format_with_unit(unit)
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MunicipalDot {
    pub lg_code: String,
    pub lg_name: String,
    pub parent_code: String,
    pub parent_name: String,
    pub ordin_doc_id: String,
    pub ordin_seq: String,
    pub site: String,
    pub value: Rational,
    pub unit: String,
    pub in_range: bool,
    pub quote: String,
    pub quote_sha256: String,
    pub read_by: String,
    pub law_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnverifiedDot {
    pub lg_code: String,
    pub lg_name: String,
    pub ordin_seq: String,
    pub site: String,
    pub reason: String,
    pub quote: String,
    pub law_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumericChain {
    pub chain_id: String,
    pub domain: String,
    pub upper_node_id: String,
    pub upper_law_name: String,
    pub key_label: String,
    pub op: BoundOp,
    pub unit: String,
    pub quote: String,
    pub quote_sha256: String,
    pub source_sha256: String,
    pub lean_module: Option<String>,
    pub inside_count: usize,
    pub outside_count: usize,
    pub dots: Vec<MunicipalDot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrdinanceGroup {
    pub chain_id: String,
    pub domain: String,
    pub upper_label: String,
    pub upper_node_id: String,
    pub law_name: String,
    pub linked_count: u64,
    pub linked_lg_estimate: u64,
    pub range_text: String,
    pub class_kind: String,
    pub wording: String,
    pub source_sha256: String,
    pub region_codes: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExamScopeItem {
    pub label: String,
    pub limitation: Option<String>,
    pub chapter: Option<String>,
    pub quote: String,
    pub law_names: Vec<String>,
    pub node_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExamScope {
    pub exam_id: String,
    pub domain: String,
    pub exam_name: String,
    pub subject: String,
    pub issuer: String,
    pub notice_title: String,
    pub notice_url: Option<String>,
    pub notice_sha256: Option<String>,
    pub scope_unit: String,
    pub limitations: Vec<String>,
    pub items: Vec<ExamScopeItem>,
    pub matched_law_ids: BTreeSet<String>,
    pub matched_law_names: BTreeSet<String>,
    pub matched_node_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConceptNode {
    pub id: String,
    pub domain: String,
    pub label: String,
    pub lean_modules: Vec<String>,
    pub anchors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConceptEdge {
    pub domain: String,
    pub from: String,
    pub to: String,
    pub kind: String,
    pub evidence: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateRecord {
    pub id: String,
    pub domain: String,
    pub stage: String,
    pub kind: String,
    pub status_label: String,
    pub node_id: String,
    pub target_node_id: Option<String>,
    pub law_name: String,
    pub ef_yd: String,
    pub statement: String,
    pub quote: String,
    pub secondary_quote: Option<String>,
    pub source_file: String,
    pub source_sha256: String,
    pub target_sha256: Option<String>,
    pub method: Method,
    pub method_detail: String,
    pub lean_refs: Vec<String>,
    pub human_checked: bool,
    pub human_checked_count: usize,
    pub model_reviewed: bool,
    pub sample30_verdict: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanModuleInfo {
    pub package: String,
    pub domain: String,
    pub rel_path: String,
    pub module_name: String,
    pub namespace: String,
    pub source_nodes: Vec<String>,
    pub theorems: Vec<String>,
    pub defs_count: usize,
    pub examples_count: usize,
    pub forbidden_hits: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegControlItem {
    pub id: String,
    pub target: String,
    pub mutation: String,
    pub refuted: bool,
    pub error_excerpt: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainVerification {
    pub track: String,
    pub domain: String,
    pub lean_toolchain: String,
    pub double_build_match: bool,
    pub olean_sha256: String,
    pub axioms_standard_only: bool,
    pub neg_controls_passed: usize,
    pub neg_controls_total: usize,
    pub neg_controls: Vec<NegControlItem>,
    pub antecedent_summary: String,
    pub sample30_summary: String,
    pub regression_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionTableRow {
    pub cells: Vec<String>,
    pub status: String,
    pub method: Method,
    pub human_checked: bool,
    pub model_reviewed: bool,
    pub source_sha256: String,
    pub lean_ref: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionTable {
    pub id: String,
    pub domain: String,
    pub title: String,
    pub source_label: String,
    pub headers: Vec<String>,
    pub rows: Vec<DecisionTableRow>,
}

#[derive(Debug, Clone)]
pub struct AtlasData {
    pub lean_toolchain: String,
    pub ordinances_collected: usize,
    pub tracked_source_refs_verified: usize,
    pub untracked_upstream_refs_recorded: usize,
    pub domains: Vec<DomainMeta>,
    pub lg_codes: BTreeMap<String, LgUnit>,
    pub statutes: Vec<StatuteCard>,
    pub articles: BTreeMap<String, ArticleDetail>,
    pub chains: Vec<NumericChain>,
    pub unverified_dots: Vec<UnverifiedDot>,
    pub ordinance_groups: Vec<OrdinanceGroup>,
    pub exams: Vec<ExamScope>,
    pub concepts: Vec<ConceptNode>,
    pub concept_edges: Vec<ConceptEdge>,
    pub candidates: Vec<CandidateRecord>,
    pub lean_modules: Vec<LeanModuleInfo>,
    pub verifications: Vec<DomainVerification>,
    pub decision_tables: Vec<DecisionTable>,
    pub inputs: Vec<InputDigest>,
    pub warnings: Vec<String>,
}

pub fn format_int(n: i64) -> String {
    let neg = n < 0;
    let s = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

pub fn format_usize(n: usize) -> String {
    format_int(n as i64)
}
