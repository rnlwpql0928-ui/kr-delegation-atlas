//! HWP 5.0 BodyText record and 2D table parser.

use crate::cfb::Cfb;
use crate::model::{RawCell, RawDocument, RawTable};
use flate2::read::DeflateDecoder;
use std::io::Read;

const HWPTAG_PARA_TEXT: u16 = 67;
const HWPTAG_CTRL_HEADER: u16 = 71;
const HWPTAG_LIST_HEADER: u16 = 72;
const HWPTAG_TABLE: u16 = 77;
const HWP5_SIGNATURE: &[u8] = b"HWP Document File";
const MAX_DECOMPRESSED_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
struct Record {
    tag: u16,
    level: u16,
    payload: Vec<u8>,
}

fn read_u16(buf: &[u8], off: usize) -> Result<u16, String> {
    let s = buf
        .get(off..off + 2)
        .ok_or_else(|| format!("hwp5: truncated u16 at {off}"))?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32(buf: &[u8], off: usize) -> Result<u32, String> {
    let s = buf
        .get(off..off + 4)
        .ok_or_else(|| format!("hwp5: truncated u32 at {off}"))?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn parse_records(raw: &[u8]) -> Result<Vec<Record>, String> {
    let mut recs = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        if pos + 4 > raw.len() {
            return Err(format!(
                "hwp5: trailing {} bytes in record stream",
                raw.len() - pos
            ));
        }
        let hdr = read_u32(raw, pos)?;
        pos += 4;
        let tag = (hdr & 0x3FF) as u16;
        let level = ((hdr >> 10) & 0x3FF) as u16;
        let mut size = ((hdr >> 20) & 0xFFF) as usize;
        if size == 0xFFF {
            size = usize::try_from(read_u32(raw, pos)?)
                .map_err(|_| "hwp5: record size overflow".to_string())?;
            pos += 4;
        }
        let end = pos
            .checked_add(size)
            .ok_or_else(|| "hwp5: record end overflow".to_string())?;
        let payload = raw
            .get(pos..end)
            .ok_or_else(|| format!("hwp5: truncated record payload (tag={tag}, need={size})"))?
            .to_vec();
        pos = end;
        recs.push(Record {
            tag,
            level,
            payload,
        });
    }
    Ok(recs)
}

pub fn decode_para_text(payload: &[u8]) -> String {
    let mut units = Vec::with_capacity(payload.len() / 2);
    let mut pos = 0usize;
    while pos + 2 <= payload.len() {
        let code = u16::from_le_bytes([payload[pos], payload[pos + 1]]);
        pos += 2;
        match code {
            // HWP 5.0 spec Table 5: extended + inline controls occupy 8 UTF-16 units (16 bytes total).
            1..=9 | 11..=12 | 14..=23 => {
                if code == 9 {
                    units.push(u16::from(b' '));
                }
                pos = pos.saturating_add(14);
            }
            0 => {}
            10 | 13 | 30 | 31 => units.push(u16::from(b' ')),
            24 => units.push(u16::from(b'-')),
            25..=29 => {}
            other => units.push(other),
        }
    }
    let decoded: String = char::decode_utf16(units)
        .map(|r| r.unwrap_or('\u{FFFD}'))
        .collect();
    normalize_ws(&decoded)
}

pub fn normalize_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_table_ctrl(payload: &[u8]) -> bool {
    payload.len() >= 4 && payload[0..4] == *b" lbt"
}

fn decompress_section(raw: &[u8]) -> Result<Vec<u8>, String> {
    let mut decoder = DeflateDecoder::new(raw);
    let mut out = Vec::new();
    decoder
        .by_ref()
        .take(MAX_DECOMPRESSED_BYTES + 1)
        .read_to_end(&mut out)
        .map_err(|e| format!("hwp5: deflate error: {e}"))?;
    if out.len() as u64 > MAX_DECOMPRESSED_BYTES {
        return Err("hwp5: decompressed section exceeds safety cap".into());
    }
    Ok(out)
}

pub fn parse_hwp5(bytes: &[u8]) -> Result<RawDocument, String> {
    let cfb = Cfb::parse(bytes)?;
    let fh = cfb
        .read_stream_by_name("FileHeader")?
        .ok_or_else(|| "hwp5: missing FileHeader stream".to_string())?;
    if fh.len() < 40 {
        return Err(format!("hwp5: FileHeader too short ({})", fh.len()));
    }
    if !fh.starts_with(HWP5_SIGNATURE) {
        return Err("hwp5: invalid FileHeader signature".into());
    }
    let props = read_u32(&fh, 36)?;
    let compressed = (props & 0x01) != 0;
    let encrypted = (props & 0x02) != 0;
    let distribution = (props & 0x04) != 0;
    if encrypted {
        return Err("hwp5: encrypted document unsupported (fail-closed)".into());
    }
    if distribution {
        return Err("hwp5: distribution-protected document unsupported (fail-closed)".into());
    }

    let sections = cfb.section_streams()?;
    if sections.is_empty() {
        return Err("hwp5: no BodyText Section streams found".into());
    }

    let mut tables = Vec::new();
    let mut paragraphs = Vec::new();

    for (_name, sec_bytes) in sections {
        let stream = if compressed {
            decompress_section(&sec_bytes)?
        } else {
            sec_bytes
        };
        let recs = parse_records(&stream)?;
        let mut i = 0usize;
        while i < recs.len() {
            let rec = &recs[i];
            if rec.tag == HWPTAG_CTRL_HEADER && is_table_ctrl(&rec.payload) {
                let ctrl_lvl = rec.level;
                if let Some(tbl_rec) = recs.get(i + 1).filter(|r| r.tag == HWPTAG_TABLE) {
                    if tbl_rec.payload.len() < 8 {
                        return Err("hwp5: HWPTAG_TABLE payload < 8 bytes".into());
                    }
                    let tbl_lvl = tbl_rec.level;
                    let nrows = read_u16(&tbl_rec.payload, 4)?;
                    let ncols = read_u16(&tbl_rec.payload, 6)?;
                    let mut cells = Vec::new();
                    let mut j = i + 2;
                    while j < recs.len() && recs[j].level > ctrl_lvl {
                        if recs[j].tag == HWPTAG_LIST_HEADER && recs[j].level == tbl_lvl {
                            let lh = &recs[j];
                            if lh.payload.len() < 16 {
                                return Err(format!(
                                    "hwp5: HWPTAG_LIST_HEADER cell payload too short ({})",
                                    lh.payload.len()
                                ));
                            }
                            let col = read_u16(&lh.payload, 8)?;
                            let row = read_u16(&lh.payload, 10)?;
                            let col_span = read_u16(&lh.payload, 12)?;
                            let row_span = read_u16(&lh.payload, 14)?;
                            let mut para_texts = Vec::new();
                            let mut has_nested_table = false;
                            let mut k = j + 1;
                            while k < recs.len() && recs[k].level > ctrl_lvl {
                                if recs[k].tag == HWPTAG_LIST_HEADER && recs[k].level == tbl_lvl {
                                    break;
                                }
                                if recs[k].tag == HWPTAG_CTRL_HEADER
                                    && is_table_ctrl(&recs[k].payload)
                                {
                                    has_nested_table = true;
                                }
                                if recs[k].tag == HWPTAG_PARA_TEXT {
                                    let t = decode_para_text(&recs[k].payload);
                                    if !t.is_empty() {
                                        para_texts.push(t);
                                    }
                                }
                                k += 1;
                            }
                            cells.push(RawCell {
                                row,
                                col,
                                row_span,
                                col_span,
                                text: para_texts.join(" "),
                                has_nested_table,
                            });
                            j = k;
                        } else {
                            j += 1;
                        }
                    }
                    tables.push(RawTable {
                        table_idx: tables.len(),
                        nrows,
                        ncols,
                        cells,
                    });
                    i = j;
                    continue;
                }
            }
            if rec.tag == HWPTAG_PARA_TEXT {
                let t = decode_para_text(&rec.payload);
                if !t.is_empty() {
                    paragraphs.push(t);
                }
            }
            i += 1;
        }
    }

    Ok(RawDocument {
        format: crate::model::HwpFormat::Hwp5,
        paragraphs,
        tables,
    })
}
