//! `lawpro-hwp`: Deterministic HWP5 (OLE2/BodyText) and HWPX (ZIP/XML) attached-table parser.

#![forbid(unsafe_code)]

pub mod cfb;
pub mod hwp5;
pub mod hwpx;
pub mod ids;
pub mod lean_gen;
pub mod model;
pub mod table;

use crate::cfb::OLE2_MAGIC;
use crate::model::{FileSummary, HwpFormat, ManifestEntry, RawDocument, TableCellRecord};
use std::fs;
use std::path::Path;

pub fn detect_format(bytes: &[u8]) -> Result<HwpFormat, String> {
    if bytes.len() >= 8 && bytes[0..8] == OLE2_MAGIC {
        Ok(HwpFormat::Hwp5)
    } else if bytes.len() >= 4 && bytes[0..4] == [0x50, 0x4B, 0x03, 0x04] {
        Ok(HwpFormat::Hwpx)
    } else {
        Err(format!(
            "unknown HWP format magic (len={}, head={:02x?})",
            bytes.len(),
            &bytes[..bytes.len().min(8)]
        ))
    }
}

pub fn parse_bytes(bytes: &[u8]) -> Result<RawDocument, String> {
    match detect_format(bytes)? {
        HwpFormat::Hwp5 => hwp5::parse_hwp5(bytes),
        HwpFormat::Hwpx => hwpx::parse_hwpx(bytes),
    }
}

pub fn parse_manifest(
    repo_root: &Path,
    entries: &[ManifestEntry],
) -> Result<(Vec<TableCellRecord>, Vec<FileSummary>), String> {
    let mut all_cells = Vec::new();
    let mut summaries = Vec::with_capacity(entries.len());
    for entry in entries {
        let full_path = repo_root.join(&entry.source_path);
        let bytes = fs::read(&full_path)
            .map_err(|e| format!("failed reading {}: {e}", full_path.display()))?;
        let raw_doc = parse_bytes(&bytes)
            .map_err(|e| format!("failed parsing {}: {e}", entry.source_path))?;
        let (cells, summary) = table::normalize_document(entry, &bytes, &raw_doc)?;
        all_cells.extend(cells);
        summaries.push(summary);
    }
    Ok((all_cells, summaries))
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn render_csv(records: &[TableCellRecord]) -> String {
    let mut out = String::from(
        "doc_id,node_id,domain,source_path,source_sha256,format,table_idx,nrows,ncols,row,col,row_span,col_span,header_col,header_row,merged_from,raw_text,quote_sha256,parsed_num,parsed_den,parsed_unit,parsed_kind,status,status_reason,human_checked,model_reviewed\n",
    );
    for r in records {
        let mf = r
            .merged_from
            .map_or(String::new(), |[mr, mc]| format!("{mr}:{mc}"));
        let (pnum, pden, punit, pkind) = match &r.parsed_value {
            Some(v) => (
                v.num.to_string(),
                v.den.to_string(),
                v.unit.clone(),
                v.kind.clone(),
            ),
            None => (String::new(), String::new(), String::new(), String::new()),
        };
        let fields = [
            csv_escape(&r.doc_id),
            csv_escape(&r.node_id),
            csv_escape(&r.domain),
            csv_escape(&r.source_path),
            csv_escape(&r.source_sha256),
            r.format.as_str().to_string(),
            r.table_idx.to_string(),
            r.nrows.to_string(),
            r.ncols.to_string(),
            r.row.to_string(),
            r.col.to_string(),
            r.row_span.to_string(),
            r.col_span.to_string(),
            csv_escape(&r.header_col),
            csv_escape(&r.header_row),
            csv_escape(&mf),
            csv_escape(&r.raw_text),
            csv_escape(&r.quote_sha256),
            pnum,
            pden,
            csv_escape(&punit),
            csv_escape(&pkind),
            r.status.as_str().to_string(),
            csv_escape(r.status_reason.as_deref().unwrap_or("")),
            r.human_checked.to_string(),
            r.model_reviewed.to_string(),
        ];
        out.push_str(&fields.join(","));
        out.push('\n');
    }
    out
}
