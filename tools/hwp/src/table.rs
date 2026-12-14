//! Deterministic 2D table validation, numeric parsing, and cell record normalization.

use crate::ids::{validate_doc_id, validate_node_id, validate_sha256_hex};
use crate::model::{
    CellStatus, FileSummary, ManifestEntry, ParsedValue, RawDocument, RawTable, TableCellRecord,
};
use sha2::{Digest, Sha256};

pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn parse_decimal_to_ratio(s: &str) -> Option<(u64, u64)> {
    let clean: String = s
        .chars()
        .filter(|c| *c != ',' && !c.is_whitespace())
        .collect();
    if clean.is_empty() {
        return None;
    }
    if let Some((int_s, frac_s)) = clean.split_once('.') {
        if int_s.is_empty()
            || frac_s.is_empty()
            || !int_s.bytes().all(|b| b.is_ascii_digit())
            || !frac_s.bytes().all(|b| b.is_ascii_digit())
            || frac_s.len() > 6
        {
            return None;
        }
        let scale = 10u64.checked_pow(u32::try_from(frac_s.len()).ok()?)?;
        let whole = int_s.parse::<u64>().ok()?;
        let frac = frac_s.parse::<u64>().ok()?;
        let num = whole.checked_mul(scale)?.checked_add(frac)?;
        Some((num, scale))
    } else {
        if !clean.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some((clean.parse::<u64>().ok()?, 1))
    }
}

fn parse_krw_sub_10000(part: &str) -> Option<(u64, u64)> {
    if part.is_empty() {
        return Some((0, 1));
    }
    if !part.contains('천') && !part.contains('백') && !part.contains('십') {
        return parse_decimal_to_ratio(part);
    }
    if part.contains('.') {
        return None;
    }
    let mut total = 0u64;
    let mut rest = part;
    for &(unit_ch, mult) in &[('천', 1_000u64), ('백', 100u64), ('십', 10u64)] {
        if let Some(pos) = rest.find(unit_ch) {
            let coef_str = &rest[..pos];
            let after = &rest[pos + unit_ch.len_utf8()..];
            if after.contains(unit_ch) {
                return None;
            }
            let coef = if coef_str.is_empty() {
                1u64
            } else {
                let clean: String = coef_str.chars().filter(|c| *c != ',').collect();
                if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                let v = clean.parse::<u64>().ok()?;
                if v == 0 {
                    return None;
                }
                v
            };
            total = total.checked_add(coef.checked_mul(mult)?)?;
            rest = after;
        }
    }
    if !rest.is_empty() {
        let clean: String = rest.chars().filter(|c| *c != ',').collect();
        if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let v = clean.parse::<u64>().ok()?;
        total = total.checked_add(v)?;
    }
    Some((total, 1))
}

fn parse_compound_krw(raw: &str) -> Option<(u64, u64)> {
    let s: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if s.is_empty() || !s.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let (eok_str, after_eok) = if let Some(pos) = s.find('억') {
        let after = &s[pos + '억'.len_utf8()..];
        if after.contains('억') {
            return None;
        }
        (Some(&s[..pos]), after)
    } else {
        (None, s.as_str())
    };
    let (man_str, rem_str) = if let Some(pos) = after_eok.find('만') {
        let after = &after_eok[pos + '만'.len_utf8()..];
        if after.contains('만') {
            return None;
        }
        (Some(&after_eok[..pos]), after)
    } else {
        (None, after_eok)
    };
    if eok_str.is_none()
        && let Some(ms) = man_str
        && rem_str.is_empty()
        && ms.contains('.')
    {
        let (n, sc) = parse_decimal_to_ratio(ms)?;
        return Some((n.checked_mul(10_000)?, sc));
    }
    if eok_str.is_none() && man_str.is_none() {
        return parse_krw_sub_10000(rem_str);
    }
    let mut total = 0u64;
    if let Some(es) = eok_str {
        let v = if es.is_empty() {
            1u64
        } else {
            let (n, sc) = parse_krw_sub_10000(es)?;
            if sc != 1 || n == 0 {
                return None;
            }
            n
        };
        total = total.checked_add(v.checked_mul(100_000_000)?)?;
    }
    if let Some(ms) = man_str {
        let v = if ms.is_empty() {
            1u64
        } else {
            let (n, sc) = parse_krw_sub_10000(ms)?;
            if sc != 1 || n == 0 {
                return None;
            }
            n
        };
        total = total.checked_add(v.checked_mul(10_000)?)?;
    }
    if !rem_str.is_empty() {
        let (n, sc) = parse_krw_sub_10000(rem_str)?;
        if sc != 1 {
            return None;
        }
        total = total.checked_add(n)?;
    }
    Some((total, 1))
}

fn parse_korean_fraction_denom(before: &str) -> Option<u64> {
    let trimmed = before.trim_end();
    if trimmed.is_empty() {
        return None;
    }
    let trailing_digits: String = trimmed
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if !trailing_digits.is_empty() {
        let prefix = &trimmed[..trimmed.len() - trailing_digits.len()];
        if matches!(
            prefix.chars().last(),
            Some('십' | '백' | '천' | '만' | '억')
        ) {
            return None;
        }
        let clean: String = trailing_digits.chars().filter(|c| *c != ',').collect();
        return clean.parse::<u64>().ok().filter(|&d| d > 0);
    }
    let last_ch = trimmed.chars().last()?;
    let unit_mult = match last_ch {
        '백' => 100u64,
        '천' => 1_000u64,
        '만' => 10_000u64,
        _ => return None,
    };
    let head = trimmed[..trimmed.len() - last_ch.len_utf8()].trim_end();
    let coef_digits: String = head
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let prefix = &head[..head.len() - coef_digits.len()];
    if matches!(
        prefix.chars().last(),
        Some('십' | '백' | '천' | '만' | '억')
    ) {
        return None;
    }
    let coef = if coef_digits.is_empty() {
        1u64
    } else {
        let clean: String = coef_digits.chars().filter(|c| *c != ',').collect();
        clean.parse::<u64>().ok().filter(|&d| d > 0)?
    };
    coef.checked_mul(unit_mult)
}

fn collect_matches(text: &str) -> (Vec<ParsedValue>, Option<&'static str>) {
    let mut found = Vec::new();
    let mut review_flag: Option<&'static str> = None;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return (found, review_flag);
    }

    // 1) "1천분의 N" / "1,000분의 N" / "100분의 N" / "2100분의 N" / "N분의 M"
    let mut search = trimmed;
    while let Some(idx) = search.find("분의") {
        let before = search[..idx].trim_end();
        let after = search[idx + "분의".len()..].trim_start();
        let denom_opt = parse_korean_fraction_denom(before);
        let num_str: String = after
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
            .collect();
        if let (Some(base_den), Some((n, s))) = (denom_opt, parse_decimal_to_ratio(&num_str)) {
            if let Some(den) = base_den.checked_mul(s) {
                found.push(ParsedValue {
                    num: n,
                    den,
                    unit: "ratio".into(),
                    kind: "korean_fraction".into(),
                });
            }
        } else if !num_str.is_empty() && denom_opt.is_none() {
            review_flag = Some("ambiguous_fraction_denominator");
        }
        search = after;
    }

    // 2) Percentage "0.6%" / "50%"
    let chars: Vec<(usize, char)> = trimmed.char_indices().collect();
    for (ci, &(byte_idx, ch)) in chars.iter().enumerate() {
        if ch == '%' || ch == '％' {
            let mut start_ci = ci;
            while start_ci > 0 {
                let prev = chars[start_ci - 1].1;
                if prev.is_ascii_digit() || prev == '.' || prev == ',' {
                    start_ci -= 1;
                } else {
                    break;
                }
            }
            if start_ci < ci {
                let s = &trimmed[chars[start_ci].0..byte_idx];
                if let Some((n, scale)) = parse_decimal_to_ratio(s)
                    && let Some(den) = 100u64.checked_mul(scale)
                {
                    found.push(ParsedValue {
                        num: n,
                        den,
                        unit: "ratio".into(),
                        kind: "percent".into(),
                    });
                }
            }
        }
    }

    // 3) Korean currency: "25만원", "250,000원", "1만5천원", "1천500만원" (exclude bracket clauses)
    let is_bracket_clause = trimmed.contains("미만")
        || trimmed.contains("이상")
        || trimmed.contains("초과")
        || trimmed.contains("억원");
    if !is_bracket_clause {
        for (ci, &(byte_idx, ch)) in chars.iter().enumerate() {
            if ch == '원' {
                let mut start_ci = ci;
                while start_ci > 0 {
                    let prev = chars[start_ci - 1].1;
                    if prev.is_ascii_digit()
                        || prev == ','
                        || prev == '.'
                        || prev.is_whitespace()
                        || matches!(prev, '십' | '백' | '천' | '만' | '억')
                    {
                        start_ci -= 1;
                    } else {
                        break;
                    }
                }
                while start_ci < ci && chars[start_ci].1.is_whitespace() {
                    start_ci += 1;
                }
                if start_ci < ci {
                    let expr = &trimmed[chars[start_ci].0..byte_idx];
                    let has_digit = expr.chars().any(|c| c.is_ascii_digit());
                    let preceded_by_han_num = start_ci > 0
                        && matches!(
                            chars[start_ci - 1].1,
                            '일' | '이' | '삼' | '사' | '오' | '육' | '칠' | '팔' | '구'
                        );
                    if has_digit {
                        if preceded_by_han_num {
                            review_flag = Some("ambiguous_currency_expression");
                        } else if let Some((num, scale)) = parse_compound_krw(expr) {
                            let g = gcd(num, scale);
                            found.push(ParsedValue {
                                num: num / g,
                                den: scale / g,
                                unit: "won".into(),
                                kind: "currency_won".into(),
                            });
                        } else {
                            review_flag = Some("ambiguous_currency_expression");
                        }
                    } else if preceded_by_han_num {
                        review_flag = Some("ambiguous_currency_expression");
                    }
                }
            }
        }
    }

    // 4) Physical quantities & statutory thresholds in ministerial numeric tables: kg / 킬로그램 / ℓ / 리터 / 시간 / 명
    let unit_patterns: &[(&str, &str)] = &[
        ("킬로그램", "kg"),
        ("㎏", "kg"),
        ("kg", "kg"),
        ("리터", "liter"),
        ("ℓ", "liter"),
        ("시간", "hour"),
        ("명", "person"),
    ];
    let is_money_bracket = trimmed.contains("천만원") || trimmed.contains("억원");
    if found.is_empty() && review_flag.is_none() && !is_money_bracket {
        for &(pat, unit_name) in unit_patterns {
            let mut rest = trimmed;
            while let Some(pos) = rest.find(pat) {
                let before = rest[..pos].trim_end();
                let digits: String = before
                    .chars()
                    .rev()
                    .take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.')
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                if let Some((n, scale)) = parse_decimal_to_ratio(&digits) {
                    let g = gcd(n, scale);
                    found.push(ParsedValue {
                        num: n / g,
                        den: scale / g,
                        unit: unit_name.into(),
                        kind: "quantity".into(),
                    });
                }
                rest = &rest[pos + pat.len()..];
            }
        }
    }

    (found, review_flag)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TableUnitBanner {
    WonScaled(u64),
    UnrecognizedWonScale,
}

fn is_bare_digits_commas(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty()
        && trimmed.chars().all(|c| c.is_ascii_digit() || c == ',')
        && trimmed.chars().any(|c| c.is_ascii_digit())
}

fn parse_bare_table_unit_won(text: &str, scale: u64) -> Option<ParsedValue> {
    if !is_bare_digits_commas(text) {
        return None;
    }
    let clean: String = text.trim().chars().filter(|c| *c != ',').collect();
    let base = clean.parse::<u64>().ok()?;
    let num = base.checked_mul(scale)?;
    Some(ParsedValue {
        num,
        den: 1,
        unit: "won".into(),
        kind: "table_unit_won".into(),
    })
}

fn parse_unit_banner_scale(txt: &str) -> Option<TableUnitBanner> {
    let idx = txt.find("단위")?;
    let after = txt[idx + "단위".len()..]
        .trim_start_matches(|c: char| c.is_whitespace() || c == ':' || c == '：');
    if !after.contains('원') {
        return None;
    }
    let token: String = after
        .chars()
        .take_while(|c| !matches!(c, ')' | ']' | '-' | '/' | ',' | '·' | 'ㆍ'))
        .collect();
    let compact: String = token.chars().filter(|c| !c.is_whitespace()).collect();
    let won_pos = compact.find('원')?;
    let prefix = &compact[..won_pos];
    match prefix {
        "" => Some(TableUnitBanner::WonScaled(1)),
        "십" => Some(TableUnitBanner::WonScaled(10)),
        "백" => Some(TableUnitBanner::WonScaled(100)),
        "천" => Some(TableUnitBanner::WonScaled(1_000)),
        "만" => Some(TableUnitBanner::WonScaled(10_000)),
        "십만" => Some(TableUnitBanner::WonScaled(100_000)),
        "백만" => Some(TableUnitBanner::WonScaled(1_000_000)),
        "천만" => Some(TableUnitBanner::WonScaled(10_000_000)),
        "억" => Some(TableUnitBanner::WonScaled(100_000_000)),
        _ => Some(TableUnitBanner::UnrecognizedWonScale),
    }
}

fn is_explicit_empty_marker(s: &str) -> bool {
    let t = s.trim();
    t.is_empty()
        || matches!(
            t,
            "-" | "―" | "—" | "－" | "없음" | "해당없음" | "해당 없음"
        )
}

fn looks_numeric_column(header: &str) -> bool {
    if header.contains("거래금액") || header.contains("구분") || header.contains("구 분") {
        return false;
    }
    header.contains("요율")
        || header.contains("한도")
        || header.contains("요금")
        || header.contains("지정수량")
        || header.contains("교육시간")
        || header.contains("과태료")
}

fn detect_table_banner_and_unit(table: &RawTable) -> (usize, Option<TableUnitBanner>) {
    let nrows = usize::from(table.nrows);
    let ncols = table.ncols;
    let mut header_row_idx = 0usize;
    let mut table_unit: Option<TableUnitBanner> = None;

    for r in 0..nrows {
        let row_cells: Vec<&crate::model::RawCell> = table
            .cells
            .iter()
            .filter(|c| usize::from(c.row) == r)
            .collect();
        let is_full_banner = ncols > 1
            && row_cells.len() == 1
            && row_cells[0].col == 0
            && row_cells[0].col_span == ncols;
        if is_full_banner {
            if let Some(unit) = parse_unit_banner_scale(&row_cells[0].text) {
                table_unit = Some(unit);
            }
            if r == header_row_idx {
                header_row_idx = r + 1;
            }
        } else if r == header_row_idx {
            break;
        }
    }
    (header_row_idx.min(nrows), table_unit)
}

fn normalize_table(
    entry: &ManifestEntry,
    node_id: &str,
    source_sha256: &str,
    format: crate::model::HwpFormat,
    table: &RawTable,
) -> Vec<TableCellRecord> {
    let nrows = usize::from(table.nrows);
    let ncols = usize::from(table.ncols);
    let mut occupancy = vec![vec![false; ncols]; nrows];

    let (header_row_idx, table_unit) = detect_table_banner_and_unit(table);
    let mut col_header_end = header_row_idx;
    for cell in &table.cells {
        if usize::from(cell.row) == header_row_idx {
            let span_end = usize::from(cell.row) + usize::from(cell.row_span.max(1)) - 1;
            if span_end > col_header_end && span_end < nrows {
                col_header_end = span_end;
            }
        }
    }

    let mut col_headers = vec![String::new(); ncols];
    let mut row_headers = vec![String::new(); nrows];
    let mut row_header_origin: Vec<Option<[u16; 2]>> = vec![None; nrows];

    for cell in &table.cells {
        let r = usize::from(cell.row);
        let c = usize::from(cell.col);
        let rs = usize::from(cell.row_span);
        let cs = usize::from(cell.col_span);
        if r >= header_row_idx && r <= col_header_end && c < ncols && !cell.text.is_empty() {
            for hdr in col_headers
                .iter_mut()
                .take((c + cs.max(1)).min(ncols))
                .skip(c)
            {
                if hdr.is_empty() {
                    *hdr = cell.text.clone();
                } else if !hdr.contains(&cell.text) {
                    hdr.push_str(" / ");
                    hdr.push_str(&cell.text);
                }
            }
        }
        if c == 0 && r > col_header_end && r < nrows && !cell.text.is_empty() {
            for rr in r..(r + rs.max(1)).min(nrows) {
                if row_headers[rr].is_empty() {
                    row_headers[rr] = cell.text.clone();
                    if rr > r {
                        row_header_origin[rr] = Some([cell.row, cell.col]);
                    }
                }
            }
        }
    }

    let mut last_cat: Option<(u16, String)> = None;
    for r in (col_header_end + 1)..nrows {
        if !row_headers[r].is_empty() {
            if row_header_origin[r].is_none() {
                last_cat = Some((u16::try_from(r).unwrap_or(0), row_headers[r].clone()));
            }
        } else if let Some((orig_r, ref label)) = last_cat {
            row_headers[r] = label.clone();
            row_header_origin[r] = Some([orig_r, 0]);
        }
    }

    let mut records = Vec::with_capacity(table.cells.len());
    for cell in &table.cells {
        let r = usize::from(cell.row);
        let c = usize::from(cell.col);
        let rs = usize::from(cell.row_span);
        let cs = usize::from(cell.col_span);

        let mut geom_err: Option<String> = None;
        if rs == 0 || cs == 0 {
            geom_err = Some("zero_span".into());
        } else if r >= nrows || c >= ncols || r + rs > nrows || c + cs > ncols {
            geom_err = Some(format!(
                "cell_out_of_bounds(r={r},c={c},rs={rs},cs={cs},grid={nrows}x{ncols})"
            ));
        } else {
            let mut overlap = false;
            for occ_row in occupancy.iter_mut().skip(r).take(rs) {
                for slot in occ_row.iter_mut().skip(c).take(cs) {
                    if *slot {
                        overlap = true;
                    } else {
                        *slot = true;
                    }
                }
            }
            if overlap {
                geom_err = Some("cell_grid_overlap".into());
            }
        }

        let header_col = col_headers.get(c).cloned().unwrap_or_default();
        let header_row = row_headers.get(r).cloned().unwrap_or_default();
        let merged_from = if c == 0 {
            row_header_origin.get(r).copied().flatten()
        } else {
            None
        };

        let quote_sha256 = sha256_hex(cell.text.as_bytes());
        let is_data_cell = r > col_header_end && c > 0;
        let (mut matches, mut parse_review_reason) = if is_data_cell {
            collect_matches(&cell.text)
        } else {
            (Vec::new(), None)
        };
        if matches.is_empty() && parse_review_reason.is_none() && is_data_cell {
            match table_unit {
                Some(TableUnitBanner::WonScaled(scale)) => {
                    if let Some(v) = parse_bare_table_unit_won(&cell.text, scale) {
                        matches.push(v);
                    }
                }
                Some(TableUnitBanner::UnrecognizedWonScale)
                    if is_bare_digits_commas(&cell.text) =>
                {
                    parse_review_reason = Some("unrecognized_table_unit_scale");
                }
                Some(TableUnitBanner::UnrecognizedWonScale) | None => {}
            }
        }

        let (status, status_reason, parsed_value) = if let Some(err) = geom_err {
            (CellStatus::Unparsed, Some(err), None)
        } else if cell.has_nested_table {
            (
                CellStatus::Review,
                Some("nested_table_in_cell".into()),
                None,
            )
        } else if r < header_row_idx {
            (
                CellStatus::MergedHeader,
                Some(format!("title_banner_{rs}x{cs}")),
                None,
            )
        } else if r <= col_header_end && (rs > 1 || cs > 1) {
            (
                CellStatus::MergedHeader,
                Some(format!("header_span_{rs}x{cs}")),
                None,
            )
        } else if r <= col_header_end {
            (CellStatus::Parsed, None, None)
        } else if c == 0 && (rs > 1 || cs > 1) {
            (
                CellStatus::MergedHeader,
                Some(format!("row_group_span_{rs}x{cs}")),
                None,
            )
        } else if is_data_cell && (rs > 1 || cs > 1) {
            (
                CellStatus::Review,
                Some(format!("merged_data_cell_{rs}x{cs}")),
                if matches.len() == 1 {
                    Some(matches[0].clone())
                } else {
                    None
                },
            )
        } else if let Some(reason) = parse_review_reason {
            (CellStatus::Review, Some(reason.into()), None)
        } else if matches.len() > 1 {
            (
                CellStatus::Review,
                Some(format!("multi_numeric_expression({})", matches.len())),
                None,
            )
        } else if matches.len() == 1 {
            (CellStatus::Parsed, None, Some(matches[0].clone()))
        } else if is_data_cell
            && looks_numeric_column(&header_col)
            && !is_explicit_empty_marker(&cell.text)
        {
            (
                CellStatus::Review,
                Some("unparsed_numeric_column_text".into()),
                None,
            )
        } else {
            (CellStatus::Parsed, None, None)
        };

        records.push(TableCellRecord {
            doc_id: entry.doc_id.clone(),
            node_id: node_id.to_string(),
            title: entry.title.clone(),
            domain: entry.domain.clone(),
            source_path: entry.source_path.clone(),
            source_sha256: source_sha256.to_string(),
            format,
            table_idx: table.table_idx,
            nrows: table.nrows,
            ncols: table.ncols,
            row: cell.row,
            col: cell.col,
            row_span: cell.row_span,
            col_span: cell.col_span,
            header_col,
            header_row,
            merged_from,
            raw_text: cell.text.clone(),
            quote_sha256,
            parsed_value,
            status,
            status_reason,
            human_checked: false,
            model_reviewed: false,
        });
    }
    records
}

pub fn normalize_document(
    entry: &ManifestEntry,
    raw_bytes: &[u8],
    doc: &RawDocument,
) -> Result<(Vec<TableCellRecord>, FileSummary), String> {
    validate_doc_id(&entry.doc_id)?;
    let node_id = format!("{}#{}", entry.doc_id, entry.annex_path);
    validate_node_id(&node_id)?;
    let source_sha256 = sha256_hex(raw_bytes);
    validate_sha256_hex(&source_sha256)?;
    if let Some(exp) = &entry.expected_sha256 {
        validate_sha256_hex(exp)?;
        if !exp.eq_ignore_ascii_case(&source_sha256) {
            return Err(format!(
                "sha256 mismatch for {}: expected {exp}, got {source_sha256}",
                entry.source_path
            ));
        }
    }

    let mut cells = Vec::new();
    if doc.tables.is_empty() {
        let joined = doc.paragraphs.join(" ");
        let reason = if joined.contains("삭제") {
            "deleted_byeolpyo_no_table"
        } else {
            "no_table_in_document"
        };
        cells.push(TableCellRecord {
            doc_id: entry.doc_id.clone(),
            node_id: node_id.clone(),
            title: entry.title.clone(),
            domain: entry.domain.clone(),
            source_path: entry.source_path.clone(),
            source_sha256: source_sha256.clone(),
            format: doc.format,
            table_idx: 0,
            nrows: 0,
            ncols: 0,
            row: 0,
            col: 0,
            row_span: 0,
            col_span: 0,
            header_col: String::new(),
            header_row: String::new(),
            merged_from: None,
            raw_text: joined.clone(),
            quote_sha256: sha256_hex(joined.as_bytes()),
            parsed_value: None,
            status: CellStatus::Review,
            status_reason: Some(reason.into()),
            human_checked: false,
            model_reviewed: false,
        });
    } else {
        for tbl in &doc.tables {
            cells.extend(normalize_table(
                entry,
                &node_id,
                &source_sha256,
                doc.format,
                tbl,
            ));
        }
    }

    let parsed_count = cells
        .iter()
        .filter(|c| c.status == CellStatus::Parsed)
        .count();
    let merged_header_count = cells
        .iter()
        .filter(|c| c.status == CellStatus::MergedHeader)
        .count();
    let review_count = cells
        .iter()
        .filter(|c| c.status == CellStatus::Review)
        .count();
    let unparsed_count = cells
        .iter()
        .filter(|c| c.status == CellStatus::Unparsed)
        .count();
    let numeric_values_count = cells.iter().filter(|c| c.parsed_value.is_some()).count();

    let summary = FileSummary {
        doc_id: entry.doc_id.clone(),
        node_id,
        title: entry.title.clone(),
        domain: entry.domain.clone(),
        source_path: entry.source_path.clone(),
        source_sha256,
        format: doc.format,
        tables_count: doc.tables.len(),
        cells_total: cells.len(),
        parsed_count,
        merged_header_count,
        review_count,
        unparsed_count,
        numeric_values_count,
    };

    Ok((cells, summary))
}
