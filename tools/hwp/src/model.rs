//! Data model for HWP5/HWPX attached-table extraction.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HwpFormat {
    Hwp5,
    Hwpx,
}

impl HwpFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            HwpFormat::Hwp5 => "hwp5",
            HwpFormat::Hwpx => "hwpx",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCell {
    pub row: u16,
    pub col: u16,
    pub row_span: u16,
    pub col_span: u16,
    pub text: String,
    pub has_nested_table: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawTable {
    pub table_idx: usize,
    pub nrows: u16,
    pub ncols: u16,
    pub cells: Vec<RawCell>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawDocument {
    pub format: HwpFormat,
    pub paragraphs: Vec<String>,
    pub tables: Vec<RawTable>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellStatus {
    Parsed,
    MergedHeader,
    Review,
    Unparsed,
}

impl CellStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            CellStatus::Parsed => "parsed",
            CellStatus::MergedHeader => "merged_header",
            CellStatus::Review => "review",
            CellStatus::Unparsed => "unparsed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedValue {
    pub num: u64,
    pub den: u64,
    pub unit: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableCellRecord {
    pub doc_id: String,
    pub node_id: String,
    pub title: String,
    pub domain: String,
    pub source_path: String,
    pub source_sha256: String,
    pub format: HwpFormat,
    pub table_idx: usize,
    pub nrows: u16,
    pub ncols: u16,
    pub row: u16,
    pub col: u16,
    pub row_span: u16,
    pub col_span: u16,
    pub header_col: String,
    pub header_row: String,
    pub merged_from: Option<[u16; 2]>,
    pub raw_text: String,
    pub quote_sha256: String,
    pub parsed_value: Option<ParsedValue>,
    pub status: CellStatus,
    pub status_reason: Option<String>,
    pub human_checked: bool,
    pub model_reviewed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub doc_id: String,
    pub annex_path: String,
    pub title: String,
    pub domain: String,
    pub source_path: String,
    #[serde(default)]
    pub expected_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSummary {
    pub doc_id: String,
    pub node_id: String,
    pub title: String,
    pub domain: String,
    pub source_path: String,
    pub source_sha256: String,
    pub format: HwpFormat,
    pub tables_count: usize,
    pub cells_total: usize,
    pub parsed_count: usize,
    pub merged_header_count: usize,
    pub review_count: usize,
    pub unparsed_count: usize,
    pub numeric_values_count: usize,
}
