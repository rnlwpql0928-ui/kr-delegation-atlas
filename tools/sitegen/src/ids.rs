#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocKind {
    Act,
    Decree,
    Rule,
    AdmRule,
    Ordin,
}

impl DocKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            DocKind::Act => "act",
            DocKind::Decree => "decree",
            DocKind::Rule => "rule",
            DocKind::AdmRule => "admrule",
            DocKind::Ordin => "ordin",
        }
    }

    pub fn column_key(&self) -> &'static str {
        match self {
            DocKind::Act => "act",
            DocKind::Decree => "decree",
            DocKind::Rule => "rule",
            DocKind::AdmRule => "admrule",
            DocKind::Ordin => "ordin",
        }
    }

    pub fn korean_label(&self) -> &'static str {
        match self {
            DocKind::Act => "법률",
            DocKind::Decree => "대통령령",
            DocKind::Rule => "총리령·부령",
            DocKind::AdmRule => "행정규칙",
            DocKind::Ordin => "자치법규",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedNodeId {
    pub kind: DocKind,
    pub body: String,
    pub lg_code: Option<String>,
    pub ef_yd: String,
    pub path: Option<String>,
}

pub fn parse_node_id(raw: &str) -> Result<ParsedNodeId, String> {
    if raw.is_empty() || !raw.is_ascii() {
        return Err(format!("non-ASCII or empty node_id: {raw}"));
    }
    let (doc_part, path_part) = match raw.split_once('#') {
        Some((d, p)) => {
            if p.is_empty() {
                return Err(format!("empty fragment in node_id: {raw}"));
            }
            (d, Some(p))
        }
        None => (raw, None),
    };

    let parts: Vec<&str> = doc_part.split(':').collect();
    if parts.first() != Some(&"KR") {
        return Err(format!("node_id must start with KR: {raw}"));
    }

    let (kind, body, lg_code, ef_yd) = match parts.get(1).copied() {
        Some("act" | "decree" | "rule") => {
            if parts.len() != 4 {
                return Err(format!("central node_id needs 4 colon fields: {raw}"));
            }
            let law_id = parts[2];
            if law_id.len() != 6 || !law_id.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("central law_id must be 6 digits: {raw}"));
            }
            let ef = parts[3];
            if !is_valid_ef_yd(ef) {
                return Err(format!("invalid ef_yd in node_id: {raw}"));
            }
            let k = match parts[1] {
                "act" => DocKind::Act,
                "decree" => DocKind::Decree,
                _ => DocKind::Rule,
            };
            (k, law_id.to_string(), None, ef.to_string())
        }
        Some("admrule") => {
            if parts.len() != 4 {
                return Err(format!("admrule node_id needs 4 colon fields: {raw}"));
            }
            let adm_id = parts[2];
            if adm_id.is_empty() || !adm_id.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("admrule id must be digits: {raw}"));
            }
            let ef = parts[3];
            if !is_valid_ef_yd(ef) {
                return Err(format!("invalid ef_yd in admrule node_id: {raw}"));
            }
            (DocKind::AdmRule, adm_id.to_string(), None, ef.to_string())
        }
        Some("ordin") => {
            if parts.len() != 5 {
                return Err(format!("ordin node_id needs 5 colon fields: {raw}"));
            }
            let lg = parts[2];
            if lg.len() != 7 || !lg.bytes().all(|b| b.is_ascii_digit()) || lg == "0000000" {
                return Err(format!("ordin lg_code must be 7 non-zero digits: {raw}"));
            }
            let oid = parts[3];
            if oid.is_empty() || !oid.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("ordin id must be digits: {raw}"));
            }
            let ef = parts[4];
            if !is_valid_ef_yd(ef) {
                return Err(format!("invalid ef_yd in ordin node_id: {raw}"));
            }
            (
                DocKind::Ordin,
                format!("{lg}:{oid}"),
                Some(lg.to_string()),
                ef.to_string(),
            )
        }
        _ => return Err(format!("unknown doc kind in node_id: {raw}")),
    };

    if let Some(p) = path_part {
        if !is_valid_path(p) {
            return Err(format!("invalid spec/ids.md path fragment '{p}' in {raw}"));
        }
    }

    Ok(ParsedNodeId {
        kind,
        body,
        lg_code,
        ef_yd,
        path: path_part.map(str::to_string),
    })
}

pub fn is_valid_node_id(raw: &str) -> bool {
    parse_node_id(raw).is_ok()
}

pub fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn is_valid_ef_yd(s: &str) -> bool {
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let y: u32 = match s[0..4].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let m: u32 = match s[4..6].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let d: u32 = match s[6..8].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    if !(1900..=2100).contains(&y) || !(1..=12).contains(&m) {
        return false;
    }
    let max_d = days_in_month(y, m);
    d >= 1 && d <= max_d
}

fn days_in_month(y: u32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

pub fn format_ef_yd(ef_yd: &str) -> String {
    if ef_yd.len() == 8 && ef_yd.bytes().all(|b| b.is_ascii_digit()) {
        format!("{}-{}-{}", &ef_yd[0..4], &ef_yd[4..6], &ef_yd[6..8])
    } else {
        ef_yd.to_string()
    }
}

fn is_valid_num(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    match s.split_once('_') {
        Some((a, b)) => {
            !a.is_empty()
                && !b.is_empty()
                && a.bytes().all(|c| c.is_ascii_digit())
                && b.bytes().all(|c| c.is_ascii_digit())
        }
        None => s.bytes().all(|c| c.is_ascii_digit()),
    }
}

fn is_valid_article_chain(s: &str) -> bool {
    let segs: Vec<&str> = s.split('-').collect();
    if segs.is_empty() || segs.len() > 4 {
        return false;
    }
    segs.iter().all(|seg| is_valid_num(seg))
}

fn is_valid_path(p: &str) -> bool {
    if p == "reason" {
        return true;
    }
    if let Some(rest) = p.strip_prefix("buchik-") {
        if let Some((prom, art)) = rest.split_once('-') {
            return !prom.is_empty()
                && prom.bytes().all(|c| c.is_ascii_digit())
                && is_valid_article_chain(art);
        }
        return false;
    }
    for prefix in ["byeolpyo-", "seosik-", "burok-"] {
        if let Some(rest) = p.strip_prefix(prefix) {
            return match rest.split_once('/') {
                Some((num, cell)) => {
                    is_valid_num(num)
                        && !cell.is_empty()
                        && cell
                            .split('.')
                            .all(|seg| !seg.is_empty() && seg.bytes().all(|c| c.is_ascii_digit()))
                }
                None => is_valid_num(rest),
            };
        }
    }
    is_valid_article_chain(p)
}

pub fn is_allowed_external_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    matches!(
        host,
        "law.go.kr"
            | "www.law.go.kr"
            | "q-net.or.kr"
            | "www.q-net.or.kr"
            | "kira.or.kr"
            | "www.kira.or.kr"
            | "creativecommons.org"
            | "opensource.org"
    )
}

pub fn law_go_kr_url_for_doc(doc_id: &str, ordin_seq: Option<&str>) -> Option<String> {
    if let Some(seq) = ordin_seq {
        if !seq.is_empty() && seq.bytes().all(|b| b.is_ascii_digit()) {
            return Some(format!(
                "https://www.law.go.kr/LSW/ordinInfoP.do?ordinSeq={seq}"
            ));
        }
    }
    let parsed = parse_node_id(doc_id).ok()?;
    match parsed.kind {
        DocKind::Act | DocKind::Decree | DocKind::Rule => Some(format!(
            "https://www.law.go.kr/LSW/lsInfoP.do?lsId={}",
            parsed.body
        )),
        DocKind::AdmRule => Some(format!(
            "https://www.law.go.kr/LSW/admRulInfoP.do?admRulId={}",
            parsed.body
        )),
        DocKind::Ordin => None,
    }
}
