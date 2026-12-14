//! `bfscan organs`: detect statutory organ/official enumerations that omit a
//! newly added category on or after its effective date (e.g. `통합특별시장`
//! added to the `시ㆍ도지사` enumeration on 2026-07-01).

use crate::json::obj;
use crate::names::{fold_dot, valid_date};
use crate::text::{split_lines, Stripped};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganRule {
    pub id: String,
    pub effective_from: String,
    pub label: String,
    pub required_terms: Vec<String>,
    pub added_term: String,
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .map(fold_dot)
        .collect()
}

/// Parse TSV: `rule_id<TAB>effective_from<TAB>label<TAB>req1;req2;...<TAB>added_term`.
/// Blank lines and `#` lines are skipped.
pub fn parse_rules(src: &str) -> Result<Vec<OrganRule>, String> {
    let mut out = Vec::new();
    for (i, line) in split_lines(src).iter().enumerate() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [id, date, label, reqs, added] = cols.as_slice() else {
            return Err(format!(
                "organ_rules line {}: expected 5 tab-separated columns",
                i + 1
            ));
        };
        let id = id.trim();
        let date = date.trim();
        let label = label.trim();
        let added = added.trim();
        if id.is_empty() || added.is_empty() {
            return Err(format!(
                "organ_rules line {}: empty id or added_term",
                i + 1
            ));
        }
        if !valid_date(date) {
            return Err(format!(
                "organ_rules line {}: effective_from must be YYYYMMDD",
                i + 1
            ));
        }
        let required_terms: Vec<String> = reqs
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        if required_terms.is_empty() {
            return Err(format!(
                "organ_rules line {}: at least one required term needed",
                i + 1
            ));
        }
        out.push(OrganRule {
            id: id.to_string(),
            effective_from: date.to_string(),
            label: label.to_string(),
            required_terms,
            added_term: added.to_string(),
        });
    }
    Ok(out)
}

/// Scan one text (or clause) against organ enumeration rules as of `YYYYMMDD`.
pub fn scan_text(text: &str, rules: &[OrganRule], as_of: &str, item: Option<usize>) -> String {
    let lines = split_lines(text);
    let s = Stripped::of_lines(&lines, 1, lines.len(), 0);
    let folded: String = s.chars.iter().map(|&c| fold_dot(c)).collect();
    let mut out = String::new();
    for rule in rules {
        let added_norm = norm(&rule.added_term);
        if folded.contains(&added_norm) {
            continue;
        }
        let mut first_pos: Option<usize> = None;
        let mut all_present = true;
        for term in &rule.required_terms {
            let tn = norm(term);
            if let Some(byte_pos) = folded.find(&tn) {
                let char_pos = folded[..byte_pos].chars().count();
                first_pos = Some(first_pos.map_or(char_pos, |p| p.min(char_pos)));
            } else {
                all_present = false;
                break;
            }
        }
        if !all_present {
            continue;
        }
        let line = s.line(first_pos.unwrap_or(0));
        let flag = if as_of >= rule.effective_from.as_str() {
            "stale"
        } else {
            "valid_then"
        };
        let mut o = obj();
        if let Some(i) = item {
            o = o.n("item", i);
        }
        out.push_str(
            &o.n("line", line)
                .s("rule_id", &rule.id)
                .s("label", &rule.label)
                .s("missing_term", &rule.added_term)
                .s("effective_from", &rule.effective_from)
                .s("flag", flag)
                .end(),
        );
        out.push('\n');
    }
    out
}
