pub const MOK_CHARS: [char; 28] = [
    '가', '나', '다', '라', '마', '바', '사', '아', '자', '차', '카', '타', '파', '하', '거', '너',
    '더', '러', '머', '버', '서', '어', '저', '처', '커', '터', '퍼', '허',
];

pub fn mok_index(ch: char) -> Option<u32> {
    MOK_CHARS
        .iter()
        .position(|&c| c == ch)
        .and_then(|i| u32::try_from(i + 1).ok())
}

pub fn circled_para_num(ch: char) -> Option<u32> {
    let cp = u32::from(ch);
    if (0x2460..=0x2473).contains(&cp) {
        Some(cp - 0x2460 + 1)
    } else if (0x3251..=0x325F).contains(&cp) {
        Some(cp - 0x3251 + 21)
    } else if (0x32B1..=0x32BF).contains(&cp) {
        Some(cp - 0x32B1 + 36)
    } else {
        None
    }
}

pub fn is_valid_sha256(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_num_branch(s: &str) -> bool {
    match s.split_once('_') {
        Some((a, b)) => is_digits(a) && is_digits(b),
        None => is_digits(s),
    }
}

fn is_valid_ef_yd(s: &str) -> bool {
    if s.len() != 8 || !is_digits(s) {
        return false;
    }
    let y: u32 = s[0..4].parse().unwrap_or(0);
    let m: u32 = s[4..6].parse().unwrap_or(0);
    let d: u32 = s[6..8].parse().unwrap_or(0);
    (1948..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)
}

pub fn validate_doc_id(doc_id: &str) -> Result<(), String> {
    if !doc_id.is_ascii() {
        return Err(format!("non-ASCII doc_id: {doc_id}"));
    }
    let parts: Vec<&str> = doc_id.split(':').collect();
    match parts.as_slice() {
        ["KR", kind @ ("act" | "decree" | "rule"), law_id, ef_yd] => {
            if law_id.len() != 6 || !is_digits(law_id) || *law_id == "000000" {
                return Err(format!("invalid {kind} law_id in {doc_id}"));
            }
            if !is_valid_ef_yd(ef_yd) {
                return Err(format!("invalid ef_yd in {doc_id}"));
            }
            Ok(())
        }
        ["KR", "admrule", adm_id, ef_yd] => {
            if !is_digits(adm_id) {
                return Err(format!("invalid admrule id in {doc_id}"));
            }
            if !is_valid_ef_yd(ef_yd) {
                return Err(format!("invalid ef_yd in {doc_id}"));
            }
            Ok(())
        }
        ["KR", "ordin", lg_code, ordin_id, ef_yd] => {
            if lg_code.len() != 7 || !is_digits(lg_code) || *lg_code == "0000000" {
                return Err(format!("invalid lg_code in {doc_id}"));
            }
            if !is_digits(ordin_id) {
                return Err(format!("invalid ordin_id in {doc_id}"));
            }
            if !is_valid_ef_yd(ef_yd) {
                return Err(format!("invalid ef_yd in {doc_id}"));
            }
            Ok(())
        }
        _ => Err(format!("invalid doc_id format: {doc_id}")),
    }
}

pub fn validate_path(path: &str) -> Result<(), String> {
    if path.is_empty() || !path.is_ascii() {
        return Err(format!("invalid path: {path}"));
    }
    if path == "reason" {
        return Ok(());
    }
    if let Some(rest) = path.strip_prefix("buchik-") {
        let segs: Vec<&str> = rest.split('-').collect();
        if segs.len() < 2 || segs.len() > 5 || !is_digits(segs[0]) {
            return Err(format!("invalid buchik path: {path}"));
        }
        if segs[1..].iter().all(|s| is_num_branch(s)) {
            return Ok(());
        }
        return Err(format!("invalid buchik segments: {path}"));
    }
    for prefix in ["byeolpyo-", "seosik-", "burok-"] {
        if let Some(rest) = path.strip_prefix(prefix) {
            let (annex_no, cell) = match rest.split_once('/') {
                Some((a, c)) => (a, Some(c)),
                None => (rest, None),
            };
            if !is_num_branch(annex_no) {
                return Err(format!("invalid annex number: {path}"));
            }
            if let Some(c) = cell {
                if c.is_empty() || !c.split('.').all(is_digits) {
                    return Err(format!("invalid annex cell: {path}"));
                }
            }
            return Ok(());
        }
    }
    let segs: Vec<&str> = path.split('-').collect();
    if segs.is_empty() || segs.len() > 4 {
        return Err(format!("path depth out of spec (1..=4): {path}"));
    }
    if segs.iter().all(|s| is_num_branch(s)) {
        Ok(())
    } else {
        Err(format!("invalid article path segments: {path}"))
    }
}

pub fn validate_node_id(node_id: &str) -> Result<(), String> {
    if !node_id.is_ascii() {
        return Err(format!("non-ASCII node_id: {node_id}"));
    }
    match node_id.split_once('#') {
        Some((doc, path)) => {
            validate_doc_id(doc)?;
            validate_path(path)
        }
        None => validate_doc_id(node_id),
    }
}

pub fn branch_str(n: (u32, u32)) -> String {
    if n.1 == 0 {
        n.0.to_string()
    } else {
        format!("{}_{}", n.0, n.1)
    }
}

pub fn format_node_id(
    doc_id: &str,
    art: (u32, u32),
    para: Option<u32>,
    item: Option<(u32, u32)>,
    subitem: Option<char>,
) -> Result<String, String> {
    let mut s = format!("{doc_id}#{}", branch_str(art));
    if let Some(p) = para {
        s.push('-');
        s.push_str(&p.to_string());
    } else if item.is_some() {
        s.push_str("-0");
    }
    if let Some(it) = item {
        s.push('-');
        s.push_str(&branch_str(it));
        if let Some(mk) = subitem {
            let idx = mok_index(mk).ok_or_else(|| format!("unknown mok char: {mk}"))?;
            s.push('-');
            s.push_str(&idx.to_string());
        }
    }
    validate_node_id(&s)?;
    Ok(s)
}
