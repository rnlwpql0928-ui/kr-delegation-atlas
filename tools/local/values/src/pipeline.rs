//! 사슬 조립과 값 뽑기. `load`만 파일을 읽고 `write_outputs`만 파일을 쓴다. `extract`·`render`는 순수 함수다.
use crate::text::{self, Frac, ZoneItem};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Family {
    Zoning,
    Parking,
    Tax,
}

/// 뽑을 상위 조문 하나.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    pub family: Family,
    pub law_name: &'static str,
    pub kind: &'static str,
    pub law_id: &'static str,
    pub ef_yd: &'static str,
    /// 조 키(「84」「84_3」).
    pub article: &'static str,
    /// 상위 문구(위임 문구·중앙 본문)에 모두 들어 있어야 하는 글(공백 무시).
    pub selectors: &'static [&'static str],
}

const LURA: &str = "국토의 계획 및 이용에 관한 법률 시행령";
const PARK: &str = "주차장법";
const TAX: &str = "지방세법";
const TAX_SEL: &[&str] = &["100분의 50", "가감"];

const fn tax(article: &'static str) -> Target {
    Target {
        family: Family::Tax,
        law_name: TAX,
        kind: "act",
        law_id: "001649",
        ef_yd: "20260701",
        article,
        selectors: TAX_SEL,
    }
}

/// 이번 일감의 세 사슬(TASK_values.md 「뽑을 사슬」). 판(법령ID·시행일)은 `upstream\info\by_name`의 현행 시행본.
pub const TARGETS: &[Target] = &[
    Target {
        family: Family::Zoning,
        law_name: LURA,
        kind: "decree",
        law_id: "009419",
        ef_yd: "20261203",
        article: "84",
        selectors: &["건폐율은 다음 각 호"],
    },
    Target {
        family: Family::Zoning,
        law_name: LURA,
        kind: "decree",
        law_id: "009419",
        ef_yd: "20261203",
        article: "85",
        selectors: &["용적률은 다음 각 호"],
    },
    Target {
        family: Family::Parking,
        law_name: PARK,
        kind: "act",
        law_id: "001814",
        ef_yd: "20260828",
        article: "9",
        selectors: &["4배 이내"],
    },
    tax("14"),
    tax("28"),
    tax("81"),
    tax("84_3"),
    tax("92"),
    tax("103_3"),
    tax("103_20"),
    tax("111"),
    tax("146"),
    tax("151"),
];

/// 조례가 인용한 조 키 → 사슬 조 키(취득세 세율 제11조·제12조는 제14조가 가감을 넘긴다).
pub fn tax_alias(key: &str) -> &str {
    match key {
        "11" | "12" => "14",
        k => k,
    }
}

#[derive(Debug, Clone)]
pub struct CentralItem {
    pub no: String,
    pub node_id: String,
    pub text: String,
    pub zone: Option<ZoneItem>,
}

/// 조립된 사슬 하나.
#[derive(Debug, Clone)]
pub struct Chain {
    pub target: Target,
    pub chain_id: String,
    /// `chains.csv` 또는 `derived`(chains.csv에 줄이 없어 같은 공식 `<법령명 해시 8자>_<조키>_<문구 순번>`으로 만듦).
    pub id_source: &'static str,
    /// chains.csv 그 줄의 `upper_node_id` 칸(대조용, 없으면 빈 글).
    pub csv_upper_node_id: String,
    pub upper_node_id: String,
    pub upper_text: String,
    pub items: Vec<CentralItem>,
    pub linked: BTreeSet<String>,
    pub linked_total: usize,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: String,
    pub kind: String,
    pub parent: String,
    pub text: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct Doc {
    pub seq: String,
    pub doc_id: Option<String>,
    pub lg_code: Option<String>,
    pub title: String,
    pub nodes: Vec<Node>,
    pub error: Option<String>,
}

pub struct Inputs {
    pub chains: Vec<Chain>,
    pub docs: Vec<Doc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ValueRow {
    pub chain_id: String,
    pub upper_node_id: String,
    pub key: String,
    pub ordin_seq: String,
    pub ordin_doc_id: Option<String>,
    pub lg_code: Option<String>,
    pub site: String,
    pub num: u64,
    pub den: u64,
    pub unit: String,
    pub quote: String,
    pub quote_sha256: String,
    pub read_by: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct AbsentRow {
    pub chain_id: String,
    pub ordin_seq: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BoundRow {
    pub chain_id: String,
    pub upper_node_id: String,
    pub key: String,
    pub op: String,
    pub lo_num: Option<u64>,
    pub lo_den: Option<u64>,
    pub hi_num: Option<u64>,
    pub hi_den: Option<u64>,
    pub unit: String,
    pub quote: String,
    pub quote_sha256: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct ReviewRow {
    pub ordin_seq: String,
    pub site: String,
    pub reason: String,
    pub quote: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ChainSummary {
    pub law_name: String,
    pub article: String,
    pub id_source: String,
    pub upper_node_id: String,
    pub csv_upper_node_id: String,
    pub linked_total: usize,
    pub linked_present: usize,
    pub ordinances_seen: usize,
    pub ordinances_with_values: usize,
    pub values: usize,
    pub absent: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Summary {
    pub bodies_in_work_in: usize,
    pub docs_parsed: usize,
    pub docs_failed: usize,
    pub family_docs: BTreeMap<String, usize>,
    pub chains: BTreeMap<String, ChainSummary>,
    pub values_total: usize,
    pub absent_total: usize,
    pub review_total: usize,
    pub tax_values_other_article: usize,
}

pub struct Outputs {
    pub values: Vec<ValueRow>,
    pub absent: Vec<AbsentRow>,
    pub bounds: Vec<BoundRow>,
    pub review: Vec<ReviewRow>,
    pub summary: Summary,
}

// ---------------------------------------------------------------- 읽기

fn art_label(article: &str) -> String {
    match article.split_once('_') {
        Some((a, b)) => format!("제{a}조의{b}("),
        None => format!("제{article}조("),
    }
}

fn contains_all(text: &str, sels: &[&str]) -> bool {
    let t = text::strip_ws(text);
    sels.iter().all(|s| t.contains(&text::strip_ws(s)))
}

/// 따옴표·줄바꿈을 품은 칸까지 읽는 CSV.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// `chains.csv`에서 그 조 사슬 id(법령명·조 머리·문구가 맞는 줄).
pub fn csv_chain_id(rows: &[Vec<String>], t: &Target) -> Option<String> {
    csv_chain_row(rows, t).map(|r| r.0)
}

/// `chains.csv`에서 (사슬 id, 그 줄의 `upper_node_id` 칸).
pub fn csv_chain_row(rows: &[Vec<String>], t: &Target) -> Option<(String, String)> {
    let head = rows.first()?;
    let col = |name: &str| {
        head.iter()
            .position(|h| h.trim_start_matches('\u{feff}') == name)
    };
    let (ci, li, ai, wi) = (
        col("chain_id")?,
        col("law_name")?,
        col("article")?,
        col("wording")?,
    );
    let ui = col("upper_node_id");
    let label = art_label(t.article);
    rows.iter().skip(1).find_map(|r| {
        let ok = r.get(li)? == t.law_name
            && r.get(ai)?.starts_with(&label)
            && contains_all(r.get(wi)?, t.selectors);
        let upper = ui.and_then(|i| r.get(i)).cloned().unwrap_or_default();
        ok.then(|| r.get(ci).cloned().map(|c| (c, upper))).flatten()
    })
}

/// 법제처 위임법령 응답(`get_delegated_ordinances`) 한 조 → (위임 문구들, 연결 조례 일련번호들).
pub fn read_deleg(bytes: &[u8]) -> Result<(Vec<String>, Vec<String>)> {
    let outer: Value = serde_json::from_slice(bytes)?;
    let inner_text = outer["result"]["content"][0]["text"]
        .as_str()
        .ok_or("deleg: missing result.content[0].text")?;
    let inner: Value = serde_json::from_str(inner_text)?;
    let wordings = inner["위임_문구"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|w| w["문구"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let seqs = inner["조례"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|o| o["자치법규일련번호"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    Ok((wordings, seqs))
}

fn sv(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_owned()
}

fn item_no(id: &str) -> String {
    id.rsplit('-').next().unwrap_or("").to_owned()
}

fn num_key(s: &str) -> (u64, String) {
    (
        s.split('_')
            .next()
            .and_then(|x| x.parse().ok())
            .unwrap_or(u64::MAX),
        s.to_owned(),
    )
}

/// 중앙 본문 노드들에서 사슬 하나를 조립한다(순수).
pub fn build_chain(
    t: Target,
    csv: &[Vec<String>],
    wordings: &[String],
    linked: Vec<String>,
    central_nodes: &[Value],
) -> Chain {
    let (chain_id, id_source, csv_upper) = match csv_chain_row(csv, &t) {
        Some((id, up)) => (id, "chains.csv", up),
        None => {
            let idx = wordings
                .iter()
                .position(|w| contains_all(w, t.selectors))
                .map_or(0, |i| i + 1);
            let h = sha256_hex(t.law_name.as_bytes());
            (
                format!("{}_{}_{}", h.get(..8).unwrap_or(""), t.article, idx),
                "derived",
                String::new(),
            )
        }
    };
    let art = format!("KR:{}:{}:{}#{}", t.kind, t.law_id, t.ef_yd, t.article);
    let mut cands: Vec<(&str, &str)> = central_nodes
        .iter()
        .filter_map(|n| {
            let id = n["id"].as_str()?;
            let kind = n["kind"].as_str()?;
            let text = n["text"].as_str()?;
            let under = id == art || id.starts_with(&format!("{art}-"));
            (under && matches!(kind, "article" | "paragraph") && contains_all(text, t.selectors))
                .then_some((id, text))
        })
        .collect();
    cands.sort_by(|a, b| (a.0.len(), a.0).cmp(&(b.0.len(), b.0)));
    let (upper_node_id, upper_text) = cands.first().map_or((String::new(), String::new()), |c| {
        (c.0.to_owned(), c.1.to_owned())
    });
    // 번호 없는 조의 글은 항 0이다(spec/ids.md 4절). 조 노드에서 찾았으면 그 자리 id는 「#조-0」.
    let upper_node_id = if upper_node_id == art {
        format!("{art}-0")
    } else {
        upper_node_id
    };
    let mut items: Vec<CentralItem> = if t.family == Family::Zoning && !upper_node_id.is_empty() {
        central_nodes
            .iter()
            .filter(|n| {
                n["parent"].as_str() == Some(upper_node_id.as_str())
                    && n["kind"].as_str() == Some("item")
            })
            .map(|n| {
                let text = sv(n, "text");
                CentralItem {
                    no: item_no(&sv(n, "id")),
                    node_id: sv(n, "id"),
                    zone: text::parse_zone_item(&text),
                    text,
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    items.sort_by_key(|i| num_key(&i.no));
    Chain {
        target: t,
        chain_id,
        id_source,
        csv_upper_node_id: csv_upper,
        upper_node_id,
        upper_text,
        items,
        linked_total: linked.len(),
        linked: linked.into_iter().collect(),
    }
}

fn read_doc(seq: &str, bytes: &[u8], lg: &[lawpro_ordin::index::LgRow]) -> Doc {
    let fail = |e: String| Doc {
        seq: seq.to_owned(),
        doc_id: None,
        lg_code: None,
        title: String::new(),
        nodes: Vec::new(),
        error: Some(e),
    };
    let html = String::from_utf8_lossy(bytes);
    let doc = match lawpro_ordin::html::scan(&html) {
        Ok(d) => d,
        Err(e) => return fail(format!("scan: {e}")),
    };
    let head = match lawpro_ordin::index::header_row(&doc, seq, bytes, lg) {
        Ok(h) => h,
        Err(e) => return fail(format!("header: {e}")),
    };
    let Some(doc_id) = head["doc_id"].as_str().map(str::to_owned) else {
        return fail(format!("doc_id_missing: {}", sv(&head, "lg_note")));
    };
    let file = format!("ordin_seq/{seq}/body.html");
    let parsed = lawpro_ordin::ordin::parse_doc(&doc, &doc_id, &file);
    let nodes = parsed
        .nodes
        .iter()
        .filter(|n| n["kind"].as_str() != Some("law"))
        .map(|n| Node {
            id: sv(n, "id"),
            kind: sv(n, "kind"),
            parent: sv(n, "parent"),
            text: sv(n, "text"),
            title: sv(n, "title"),
        })
        .collect();
    Doc {
        seq: seq.to_owned(),
        doc_id: Some(doc_id),
        lg_code: head["lg_code"].as_str().map(str::to_owned),
        title: parsed.title,
        nodes,
        error: None,
    }
}

/// `work_in` 꼴 폴더를 읽는다: `ordin_seq\<seq>\body.html`, `central\<kind>_<법령ID>_<시행일>.html`,
/// `deleg\<법령ID>_<조키>.json`, `chains.csv`, `lg_codes.csv`.
pub fn load(dir: &Path) -> Result<Inputs> {
    let csv = parse_csv(&fs::read_to_string(dir.join("chains.csv"))?);
    let lg = lawpro_ordin::index::read_lg_codes(&fs::read_to_string(dir.join("lg_codes.csv"))?)?;
    let mut central_cache: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut chains = Vec::new();
    for t in TARGETS {
        let cname = format!("{}_{}_{}.html", t.kind, t.law_id, t.ef_yd);
        if !central_cache.contains_key(&cname) {
            let html = fs::read_to_string(dir.join("central").join(&cname))?;
            let parsed = lawpro_ordin::central::parse_central(
                &html,
                t.kind,
                t.law_id,
                t.ef_yd,
                &format!("central/{cname}"),
            )?;
            central_cache.insert(cname.clone(), parsed.nodes);
        }
        let deleg = fs::read(
            dir.join("deleg")
                .join(format!("{}_{}.json", t.law_id, t.article)),
        )?;
        let (wordings, linked) = read_deleg(&deleg)?;
        let nodes = central_cache.get(&cname).map_or(&[][..], Vec::as_slice);
        chains.push(build_chain(*t, &csv, &wordings, linked, nodes));
    }
    let mut seqs: Vec<String> = Vec::new();
    for e in fs::read_dir(dir.join("ordin_seq"))? {
        let e = e?;
        if e.path().join("body.html").is_file() {
            seqs.push(e.file_name().to_string_lossy().into_owned());
        }
    }
    seqs.sort_by_key(|s| num_key(s));
    let mut docs = Vec::new();
    for s in &seqs {
        let bytes = fs::read(dir.join("ordin_seq").join(s).join("body.html"))?;
        docs.push(read_doc(s, &bytes, &lg));
    }
    Ok(Inputs { chains, docs })
}

// ---------------------------------------------------------------- 뽑기(순수)

fn family_by_title(title: &str, f: Family) -> bool {
    let n = text::norm_name(title);
    match f {
        Family::Zoning => n.contains("도시계획조례") || n.contains("도시군계획조례"),
        Family::Parking => n.contains("주차장"),
        Family::Tax => {
            n.ends_with("세조례")
                && ["시세", "구세", "군세", "도세"]
                    .iter()
                    .any(|k| n.contains(k))
        }
    }
}

fn quote_of(s: &str, a: usize, b: usize) -> String {
    s.get(a..b).unwrap_or("").trim().to_owned()
}

struct Ctx<'a> {
    doc: &'a Doc,
}

struct RowSpec<'a> {
    chain_id: &'a str,
    upper: &'a str,
    key: &'a str,
    site: &'a str,
    v: Frac,
    unit: &'a str,
    quote: String,
    note: String,
}

impl<'a> Ctx<'a> {
    fn row(&self, s: RowSpec<'_>) -> ValueRow {
        ValueRow {
            chain_id: s.chain_id.to_owned(),
            upper_node_id: s.upper.to_owned(),
            key: s.key.to_owned(),
            ordin_seq: self.doc.seq.clone(),
            ordin_doc_id: self.doc.doc_id.clone(),
            lg_code: self.doc.lg_code.clone(),
            site: s.site.to_owned(),
            num: s.v.num,
            den: s.v.den,
            unit: s.unit.to_owned(),
            quote_sha256: sha256_hex(s.quote.as_bytes()),
            quote: s.quote,
            read_by: "machine".to_owned(),
            note: s.note,
        }
    }
}

fn zoning_article(title: &str, word: &str) -> bool {
    let n = text::norm_name(title);
    let exc = [
        "시장정비",
        "전통시장",
        "특례",
        "예외",
        "완화",
        "강화",
        "기타",
        "개발진흥",
        "취락",
        "산업단지",
        "방재",
        "기존",
    ];
    n.contains(word) && (n.contains("용도지역") || n == word) && !exc.iter().any(|k| n.contains(k))
}

fn is_zoning_exception_para(text: &str) -> bool {
    let t = text::strip_ws(text);
    [
        "제84조제2항",
        "제84조제3항",
        "제84조제4항",
        "제84조제5항",
        "제84조제6항",
        "제84조제7항",
        "제84조제8항",
        "제84조제9항",
        "제84조의2",
        "제85조제2항",
        "제85조제3항",
        "제85조제4항",
        "제85조제5항",
        "제85조제6항",
        "제85조제7항",
        "제85조제8항",
        "제85조제9항",
        "제85조제10항",
        "제1항에도불구하고",
    ]
    .iter()
    .any(|k| t.contains(k))
}

fn zone_note(z: &ZoneItem, matched: bool) -> String {
    let mut n = format!("op={}", z.op);
    if let Some(lo) = z.lo {
        n.push_str(&format!(";lo={lo}"));
    }
    n.push_str(if matched {
        ";key_match=exact"
    } else {
        ";key_match=none"
    });
    if z.extra_values > 0 {
        n.push_str(&format!(";extra_values={}", z.extra_values));
    }
    n
}

fn do_zoning(c: &Chain, doc: &Doc, values: &mut Vec<ValueRow>) -> Option<&'static str> {
    let word = if c.target.article == "84" {
        "건폐율"
    } else {
        "용적률"
    };
    let arts: Vec<&Node> = doc
        .nodes
        .iter()
        .filter(|n| n.kind == "article" && zoning_article(&n.title, word))
        .collect();
    if arts.is_empty() {
        return Some("article_not_found");
    }
    let ctx = Ctx { doc };
    let before = values.len();
    let mut byeolpyo = false;
    for a in &arts {
        let prefix = format!("{}-", a.id);
        let p0 = format!("{}-0", a.id);
        let p1 = format!("{}-1", a.id);
        let by_id: BTreeMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        for n in doc
            .nodes
            .iter()
            .filter(|n| n.id == a.id || n.id.starts_with(&prefix))
        {
            byeolpyo |= n.text.contains("별표");
            if n.kind == "article" {
                continue;
            }
            // 제84조제1항·제85조제1항 일반 용도지역 표만 뽑고, 제2항~제9항 특례(취락·방재·성장관리·전통시장 등)는 제외.
            let in_general = n.parent == a.id || n.parent == p0 || n.parent == p1;
            if !in_general {
                continue;
            }
            if let Some(par) = by_id.get(n.parent.as_str()) {
                if is_zoning_exception_para(&par.text) {
                    continue;
                }
            }
            let Some(z) = text::parse_zone_item(&n.text) else {
                continue;
            };
            let hit = c
                .items
                .iter()
                .find(|i| i.zone.as_ref().is_some_and(|cz| cz.key == z.key));
            let (cid, upper) = match hit {
                Some(i) => (format!("{}_i{}", c.chain_id, i.no), i.node_id.clone()),
                None => (c.chain_id.clone(), c.upper_node_id.clone()),
            };
            let quote = quote_of(&n.text, z.quote_start, z.quote_end);
            values.push(ctx.row(RowSpec {
                chain_id: &cid,
                upper: &upper,
                key: &z.key,
                site: &n.id,
                v: z.value,
                unit: "ratio",
                quote,
                note: zone_note(&z, hit.is_some()),
            }));
        }
    }
    if values.len() > before {
        None
    } else if byeolpyo {
        Some("value_in_byeolpyo")
    } else {
        Some("value_absent")
    }
}

fn is_excluded_parking_article(title: &str) -> bool {
    let t = text::strip_ws(title);
    ["과징금", "부설주차장", "학교운동장", "개방", "체납"]
        .iter()
        .any(|k| t.contains(k))
}

fn do_parking(c: &Chain, doc: &Doc, values: &mut Vec<ValueRow>) -> Option<&'static str> {
    let ctx = Ctx { doc };
    let by_id: BTreeMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let before = values.len();
    let mut any_node = false;
    let mut byeolpyo = false;
    for n in doc.nodes.iter().filter(|n| n.text.contains("가산금")) {
        let mut excluded = is_excluded_parking_article(&n.title);
        let mut cur = by_id.get(n.parent.as_str()).copied();
        let mut hops = 0;
        while !excluded && hops < 6 {
            let Some(p) = cur else { break };
            if is_excluded_parking_article(&p.title) {
                excluded = true;
                break;
            }
            cur = by_id.get(p.parent.as_str()).copied();
            hops += 1;
        }
        if excluded {
            continue;
        }
        any_node = true;
        byeolpyo |= n.text.contains("별표");
        for f in text::parking_values(&n.text) {
            let quote = quote_of(&n.text, f.quote_start, f.quote_end);
            values.push(ctx.row(RowSpec {
                chain_id: &c.chain_id,
                upper: &c.upper_node_id,
                key: "parking_surcharge",
                site: &n.id,
                v: f.value,
                unit: f.unit,
                quote,
                note: format!("op={}", f.op),
            }));
        }
    }
    if values.len() > before {
        None
    } else if !any_node {
        Some("article_not_found")
    } else if byeolpyo {
        Some("value_in_byeolpyo")
    } else {
        Some("value_absent")
    }
}

/// 값 자리 앞의 마지막 「법 제N조」, 없으면 위 노드(항·조) 글의 마지막 인용.
fn cite_for(doc: &Doc, by_id: &BTreeMap<&str, &Node>, n: &Node, pos: usize) -> Option<String> {
    if let Some((_, k)) = text::law_cites(&n.text)
        .into_iter()
        .rfind(|(p, _)| *p < pos)
    {
        return Some(k);
    }
    let mut cur = by_id.get(n.parent.as_str()).copied();
    let mut guard = 0;
    while let Some(p) = cur {
        if let Some((_, k)) = text::law_cites(&p.text).into_iter().last() {
            return Some(k);
        }
        guard += 1;
        if guard > 8 || p.parent == doc.doc_id.clone().unwrap_or_default() {
            break;
        }
        cur = by_id.get(p.parent.as_str()).copied();
    }
    None
}

fn do_tax(
    chains: &[&Chain],
    doc: &Doc,
    values: &mut Vec<ValueRow>,
    review: &mut Vec<ReviewRow>,
    other: &mut usize,
) -> BTreeSet<String> {
    let ctx = Ctx { doc };
    let by_id: BTreeMap<&str, &Node> = doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut hit = BTreeSet::new();
    for n in &doc.nodes {
        for f in text::tax_values(&n.text) {
            let quote = quote_of(&n.text, f.quote_start, f.quote_end);
            let Some(key) = cite_for(doc, &by_id, n, f.start) else {
                review.push(ReviewRow {
                    ordin_seq: doc.seq.clone(),
                    site: n.id.clone(),
                    reason: "tax_cite_missing".to_owned(),
                    quote,
                });
                continue;
            };
            let want = tax_alias(&key);
            let Some(c) = chains.iter().find(|c| c.target.article == want) else {
                *other += 1;
                continue;
            };
            let mut note = format!("op={};cite={key}", f.op);
            if !c.linked.contains(&doc.seq) {
                note.push_str(";linked=false");
            }
            hit.insert(c.chain_id.clone());
            values.push(ctx.row(RowSpec {
                chain_id: &c.chain_id,
                upper: &c.upper_node_id,
                key: &format!("art{want}:{}", f.op),
                site: &n.id,
                v: f.value,
                unit: f.unit,
                quote,
                note,
            }));
        }
    }
    hit
}

struct BoundSpec<'a> {
    chain_id: &'a str,
    upper: &'a str,
    key: &'a str,
    op: &'a str,
    lo: Option<Frac>,
    hi: Option<Frac>,
    quote: String,
    note: &'a str,
}

fn bound_row(s: BoundSpec<'_>) -> BoundRow {
    BoundRow {
        chain_id: s.chain_id.to_owned(),
        upper_node_id: s.upper.to_owned(),
        key: s.key.to_owned(),
        op: s.op.to_owned(),
        lo_num: s.lo.map(|f| f.num),
        lo_den: s.lo.map(|f| f.den),
        hi_num: s.hi.map(|f| f.num),
        hi_den: s.hi.map(|f| f.den),
        unit: "ratio".to_owned(),
        quote_sha256: sha256_hex(s.quote.as_bytes()),
        quote: s.quote,
        note: s.note.to_owned(),
    }
}

fn bounds_of(c: &Chain) -> Vec<BoundRow> {
    let mut out = Vec::new();
    match c.target.family {
        Family::Zoning => {
            for i in &c.items {
                let cid = format!("{}_i{}", c.chain_id, i.no);
                match &i.zone {
                    Some(z) => {
                        let (lo, hi) = match z.op {
                            "between" => (z.lo, Some(z.value)),
                            "ge" | "gt" => (Some(z.value), None),
                            _ => (None, Some(z.value)),
                        };
                        let q = quote_of(&i.text, z.quote_start, z.quote_end);
                        out.push(bound_row(BoundSpec {
                            chain_id: &cid,
                            upper: &i.node_id,
                            key: &z.key,
                            op: z.op,
                            lo,
                            hi,
                            quote: q,
                            note: "",
                        }));
                    }
                    None => out.push(bound_row(BoundSpec {
                        chain_id: &cid,
                        upper: &i.node_id,
                        key: "",
                        op: "unparsed",
                        lo: None,
                        hi: None,
                        quote: i.text.trim().to_owned(),
                        note: "item_unparsed",
                    })),
                }
            }
        }
        Family::Parking | Family::Tax => {
            let toks = text::tokens(&c.upper_text);
            let pick = if c.target.family == Family::Parking {
                toks.iter().find(|t| t.kind == text::TokKind::Times)
            } else {
                toks.iter().find(|t| t.kind == text::TokKind::Fraction)
            };
            match pick {
                Some(t) => {
                    let (qs, qe) = text::sentence_at(&c.upper_text, t.start);
                    let q = quote_of(&c.upper_text, qs, qe);
                    if c.target.family == Family::Parking {
                        let op = text::qualifier(&c.upper_text, t.end).map_or("eq", |x| x.0);
                        out.push(bound_row(BoundSpec {
                            chain_id: &c.chain_id,
                            upper: &c.upper_node_id,
                            key: "parking_surcharge",
                            op,
                            lo: None,
                            hi: Some(t.value),
                            quote: q,
                            note: "",
                        }));
                    } else {
                        out.push(bound_row(BoundSpec {
                            chain_id: &c.chain_id,
                            upper: &c.upper_node_id,
                            key: &format!("art{}", c.target.article),
                            op: "pm",
                            lo: None,
                            hi: Some(t.value),
                            quote: q,
                            note: "pm: base=standard_rate; hi=rate",
                        }));
                    }
                }
                None => out.push(bound_row(BoundSpec {
                    chain_id: &c.chain_id,
                    upper: &c.upper_node_id,
                    key: "",
                    op: "unparsed",
                    lo: None,
                    hi: None,
                    quote: String::new(),
                    note: "upper_value_not_found",
                })),
            }
        }
    }
    out
}

/// 모든 사슬·조례에서 값·빈자리를 뽑는다(순수).
pub fn extract(inp: &Inputs) -> Outputs {
    let mut values = Vec::new();
    let mut absent = Vec::new();
    let mut review = Vec::new();
    let mut summary = Summary {
        bodies_in_work_in: inp.docs.len(),
        ..Summary::default()
    };
    let mut other = 0usize;
    for c in &inp.chains {
        let cs = ChainSummary {
            law_name: c.target.law_name.to_owned(),
            article: c.target.article.to_owned(),
            id_source: c.id_source.to_owned(),
            upper_node_id: c.upper_node_id.clone(),
            csv_upper_node_id: c.csv_upper_node_id.clone(),
            linked_total: c.linked_total,
            linked_present: inp
                .docs
                .iter()
                .filter(|d| c.linked.contains(&d.seq))
                .count(),
            ..ChainSummary::default()
        };
        summary.chains.insert(c.chain_id.clone(), cs);
    }
    let tax_chains: Vec<&Chain> = inp
        .chains
        .iter()
        .filter(|c| c.target.family == Family::Tax)
        .collect();
    for doc in &inp.docs {
        if doc.error.is_some() {
            summary.docs_failed += 1;
        } else {
            summary.docs_parsed += 1;
        }
        for fam in [Family::Zoning, Family::Parking, Family::Tax] {
            let fam_chains: Vec<&Chain> = inp
                .chains
                .iter()
                .filter(|c| c.target.family == fam)
                .collect();
            let linked: Vec<&Chain> = fam_chains
                .iter()
                .copied()
                .filter(|c| c.linked.contains(&doc.seq))
                .collect();
            let by_title = doc.error.is_none() && family_by_title(&doc.title, fam);
            if linked.is_empty() && !by_title {
                continue;
            }
            *summary.family_docs.entry(format!("{fam:?}")).or_insert(0) += 1;
            if doc.error.is_some() {
                for c in &linked {
                    absent.push(AbsentRow {
                        chain_id: c.chain_id.clone(),
                        ordin_seq: doc.seq.clone(),
                        reason: "parse_failed".to_owned(),
                    });
                }
                continue;
            }
            match fam {
                Family::Zoning | Family::Parking => {
                    let todo: Vec<&Chain> = if linked.is_empty() {
                        fam_chains.clone()
                    } else {
                        linked.clone()
                    };
                    for c in todo {
                        let res = if fam == Family::Zoning {
                            do_zoning(c, doc, &mut values)
                        } else {
                            do_parking(c, doc, &mut values)
                        };
                        if let Some(r) = res {
                            absent.push(AbsentRow {
                                chain_id: c.chain_id.clone(),
                                ordin_seq: doc.seq.clone(),
                                reason: r.to_owned(),
                            });
                        }
                    }
                }
                Family::Tax => {
                    let hit = do_tax(&tax_chains, doc, &mut values, &mut review, &mut other);
                    for c in &linked {
                        if !hit.contains(&c.chain_id) {
                            absent.push(AbsentRow {
                                chain_id: c.chain_id.clone(),
                                ordin_seq: doc.seq.clone(),
                                reason: "value_absent".to_owned(),
                            });
                        }
                    }
                }
            }
        }
    }
    let base_of = |cid: &str| -> String {
        match cid.rfind("_i") {
            Some(k) if inp.chains.iter().any(|c| c.chain_id == cid[..k]) => cid[..k].to_owned(),
            _ => cid.to_owned(),
        }
    };
    let mut seen: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut with_vals: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for v in &values {
        let b = base_of(&v.chain_id);
        with_vals
            .entry(b.clone())
            .or_default()
            .insert(v.ordin_seq.clone());
        seen.entry(b.clone())
            .or_default()
            .insert(v.ordin_seq.clone());
        if let Some(cs) = summary.chains.get_mut(&b) {
            cs.values += 1;
        }
    }
    for a in &absent {
        seen.entry(a.chain_id.clone())
            .or_default()
            .insert(a.ordin_seq.clone());
        if let Some(cs) = summary.chains.get_mut(&a.chain_id) {
            *cs.absent.entry(a.reason.clone()).or_insert(0) += 1;
        }
    }
    for (cid, cs) in summary.chains.iter_mut() {
        cs.ordinances_seen = seen.get(cid).map_or(0, BTreeSet::len);
        cs.ordinances_with_values = with_vals.get(cid).map_or(0, BTreeSet::len);
    }
    values.sort_by(|a, b| {
        (
            &a.chain_id,
            num_key(&a.ordin_seq),
            &a.site,
            &a.quote,
            a.num,
            a.den,
            &a.note,
        )
            .cmp(&(
                &b.chain_id,
                num_key(&b.ordin_seq),
                &b.site,
                &b.quote,
                b.num,
                b.den,
                &b.note,
            ))
    });
    values.dedup();
    absent.sort_by(|a, b| {
        (&a.chain_id, num_key(&a.ordin_seq), &a.reason).cmp(&(
            &b.chain_id,
            num_key(&b.ordin_seq),
            &b.reason,
        ))
    });
    absent.dedup();
    review.sort_by(|a, b| {
        (num_key(&a.ordin_seq), &a.site, &a.quote).cmp(&(num_key(&b.ordin_seq), &b.site, &b.quote))
    });
    let bounds: Vec<BoundRow> = inp.chains.iter().flat_map(bounds_of).collect();
    summary.values_total = values.len();
    summary.absent_total = absent.len();
    summary.review_total = review.len();
    summary.tax_values_other_article = other;
    Outputs {
        values,
        absent,
        bounds,
        review,
        summary,
    }
}

// ---------------------------------------------------------------- 쓰기

fn jsonl<T: Serialize>(rows: &[T]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    for r in rows {
        serde_json::to_writer(&mut out, r)?;
        out.push(b'\n');
    }
    Ok(out)
}

/// 결과 파일 이름과 바이트(순수, 같은 입력이면 같은 바이트).
pub fn render(o: &Outputs) -> Result<Vec<(&'static str, Vec<u8>)>> {
    let mut summary = serde_json::to_vec_pretty(&o.summary)?;
    summary.push(b'\n');
    Ok(vec![
        ("values.jsonl", jsonl(&o.values)?),
        ("absent.jsonl", jsonl(&o.absent)?),
        ("bounds.jsonl", jsonl(&o.bounds)?),
        ("review.jsonl", jsonl(&o.review)?),
        ("summary.json", summary),
    ])
}

pub fn write_outputs(out: &Path, files: &[(&'static str, Vec<u8>)]) -> Result<()> {
    fs::create_dir_all(out)?;
    for (name, bytes) in files {
        lawpro_ordin::atomic_write(&out.join(name), bytes)?;
    }
    Ok(())
}

pub const OUTPUT_FILES: [&str; 5] = [
    "values.jsonl",
    "absent.jsonl",
    "bounds.jsonl",
    "review.jsonl",
    "summary.json",
];

#[cfg(test)]
mod prop_tests {
    use super::{is_zoning_exception_para, zoning_article};

    fn xorshift64(state: &mut u64) -> u64 {
        let mut x = *state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *state = x;
        x
    }

    #[test]
    fn prop_zoning_title_and_exception_para_oracle() {
        let mut rng = 0x2026_1214_A1B2_u64;
        let words = ["건폐율", "용적률"];
        let exc_keys = [
            "시장정비",
            "전통시장",
            "특례",
            "예외",
            "완화",
            "강화",
            "기타",
            "개발진흥",
            "취락",
            "산업단지",
            "방재",
            "기존",
        ];
        let exc_paras = [
            "제84조제2항",
            "제84조제4항",
            "제84조제6항",
            "제84조의2",
            "제85조제3항",
            "제85조제9항",
            "제1항에도 불구하고",
        ];
        for _ in 0..180 {
            let w = words[(xorshift64(&mut rng) as usize) % words.len()];
            let ek = exc_keys[(xorshift64(&mut rng) as usize) % exc_keys.len()];
            let ep = exc_paras[(xorshift64(&mut rng) as usize) % exc_paras.len()];

            let general_title = format!("용도지역 안에서의 {w}");
            assert!(
                zoning_article(&general_title, w),
                "general rejected: {general_title}"
            );

            let exc_title = format!("{ek} 구역 용도지역 {w}");
            assert!(
                !zoning_article(&exc_title, w),
                "exception accepted: {exc_title}"
            );

            let exc_body = format!("② 영 {ep}에 따라 다음 각 호의 {w}은 90퍼센트 이하로 한다.");
            assert!(
                is_zoning_exception_para(&exc_body),
                "exception para missed: {exc_body}"
            );

            let gen_body =
                format!("① 영 제84조제1항에 따른 용도지역 안에서의 {w}은 다음 각 호와 같다.");
            assert!(
                !is_zoning_exception_para(&gen_body),
                "general para flagged: {gen_body}"
            );
        }

        // Shrunk positive control: removing exception tag flips false -> true.
        assert!(!zoning_article("취락지구 용도지역 건폐율", "건폐율"));
        assert!(zoning_article("용도지역 건폐율", "건폐율"));
    }
}
