//! Entry-boundary validation against `spec/ids.md` v1.1.

fn is_ascii_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_num_branch(s: &str) -> bool {
    match s.split_once('_') {
        Some((a, b)) => is_ascii_digits(a) && is_ascii_digits(b),
        None => is_ascii_digits(s),
    }
}

pub fn validate_doc_id(doc_id: &str) -> Result<(), String> {
    if !doc_id.is_ascii() {
        return Err(format!("doc_id must be ASCII: {doc_id}"));
    }
    let parts: Vec<&str> = doc_id.split(':').collect();
    if parts.first().copied() != Some("KR") {
        return Err(format!("doc_id must start with KR:: {doc_id}"));
    }
    match parts.get(1).copied() {
        Some("act" | "decree" | "rule") => {
            if parts.len() != 4 {
                return Err(format!("central doc_id must have 4 colon fields: {doc_id}"));
            }
            if parts[2].len() != 6 || !is_ascii_digits(parts[2]) {
                return Err(format!("central law_id must be 6 digits: {doc_id}"));
            }
            if parts[3].len() != 8 || !is_ascii_digits(parts[3]) {
                return Err(format!("ef_yd must be 8 digits: {doc_id}"));
            }
            Ok(())
        }
        Some("admrule") => {
            if parts.len() != 4 {
                return Err(format!("admrule doc_id must have 4 colon fields: {doc_id}"));
            }
            if !is_ascii_digits(parts[2]) {
                return Err(format!("admrul_id must be digits: {doc_id}"));
            }
            if parts[3].len() != 8 || !is_ascii_digits(parts[3]) {
                return Err(format!("ef_yd must be 8 digits: {doc_id}"));
            }
            Ok(())
        }
        Some("ordin") => {
            if parts.len() != 5 {
                return Err(format!("ordin doc_id must have 5 colon fields: {doc_id}"));
            }
            if parts[2].len() != 7 || !is_ascii_digits(parts[2]) || parts[2] == "0000000" {
                return Err(format!("ordin lg_code must be 7 non-zero digits: {doc_id}"));
            }
            if !is_ascii_digits(parts[3]) {
                return Err(format!("ordin_id must be digits: {doc_id}"));
            }
            if parts[4].len() != 8 || !is_ascii_digits(parts[4]) {
                return Err(format!("ef_yd must be 8 digits: {doc_id}"));
            }
            Ok(())
        }
        _ => Err(format!("unknown doc_id kind: {doc_id}")),
    }
}

pub fn validate_path(path: &str) -> Result<(), String> {
    if !path.is_ascii() || path.is_empty() {
        return Err(format!("path must be non-empty ASCII: {path}"));
    }
    if path == "reason" {
        return Ok(());
    }
    if let Some(rest) = path.strip_prefix("buchik-") {
        let mut segs = rest.split('-');
        let Some(prom) = segs.next() else {
            return Err(format!("invalid buchik path: {path}"));
        };
        if !is_ascii_digits(prom) {
            return Err(format!("invalid buchik prom_no: {path}"));
        }
        let tail: Vec<&str> = segs.collect();
        if tail.is_empty() || tail.len() > 4 || !tail.iter().all(|s| is_num_branch(s)) {
            return Err(format!("invalid buchik article path: {path}"));
        }
        return Ok(());
    }
    for prefix in ["byeolpyo-", "seosik-", "burok-"] {
        if let Some(rest) = path.strip_prefix(prefix) {
            let (annex_num, cell_opt) = match rest.split_once('/') {
                Some((a, c)) => (a, Some(c)),
                None => (rest, None),
            };
            if !is_num_branch(annex_num) {
                return Err(format!("invalid annex number: {path}"));
            }
            if let Some(cell) = cell_opt {
                if cell.is_empty() || !cell.split('.').all(is_ascii_digits) {
                    return Err(format!("invalid annex cell path: {path}"));
                }
            }
            return Ok(());
        }
    }
    let segs: Vec<&str> = path.split('-').collect();
    if segs.is_empty() || segs.len() > 4 || !segs.iter().all(|s| is_num_branch(s)) {
        return Err(format!("invalid article path: {path}"));
    }
    Ok(())
}

pub fn validate_node_id(node_id: &str) -> Result<(), String> {
    match node_id.split_once('#') {
        Some((doc, path)) => {
            validate_doc_id(doc)?;
            validate_path(path)
        }
        None => validate_doc_id(node_id),
    }
}

pub fn validate_sha256_hex(s: &str) -> Result<(), String> {
    if s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(format!("expected 64-hex sha256, got len={}", s.len()))
    }
}
