//! Pure-Rust HWPX (KS X 6101 ZIP + XML) table parser.

use crate::hwp5::normalize_ws;
use crate::model::{HwpFormat, RawCell, RawDocument, RawTable};
use flate2::read::DeflateDecoder;
use std::io::Read;

const ZIP_EOCD_SIG: [u8; 4] = [0x50, 0x4B, 0x05, 0x06];
const ZIP_CD_SIG: [u8; 4] = [0x50, 0x4B, 0x01, 0x02];
const ZIP_LFH_SIG: [u8; 4] = [0x50, 0x4B, 0x03, 0x04];
const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;

fn u16_le(buf: &[u8], off: usize) -> Result<u16, String> {
    let s = buf
        .get(off..off + 2)
        .ok_or_else(|| format!("hwpx: truncated u16 at {off}"))?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn u32_le(buf: &[u8], off: usize) -> Result<u32, String> {
    let s = buf
        .get(off..off + 4)
        .ok_or_else(|| format!("hwpx: truncated u32 at {off}"))?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn find_eocd(data: &[u8]) -> Result<usize, String> {
    if data.len() < 22 {
        return Err("hwpx: ZIP archive too small".into());
    }
    let min_pos = data.len().saturating_sub(22 + 65_535);
    let mut pos = data.len() - 22;
    loop {
        if data[pos..pos + 4] == ZIP_EOCD_SIG {
            let comment_len = usize::from(u16_le(data, pos + 20)?);
            if pos + 22 + comment_len == data.len() {
                return Ok(pos);
            }
        }
        if pos == min_pos {
            break;
        }
        pos -= 1;
    }
    Err("hwpx: ZIP End-of-Central-Directory not found".into())
}

pub fn read_zip_sections(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let eocd = find_eocd(data)?;
    let total_entries = usize::from(u16_le(data, eocd + 10)?);
    let cd_size = usize::try_from(u32_le(data, eocd + 12)?)
        .map_err(|_| "hwpx: central directory size overflow".to_string())?;
    let cd_off = usize::try_from(u32_le(data, eocd + 16)?)
        .map_err(|_| "hwpx: central directory offset overflow".to_string())?;
    let cd_end = cd_off
        .checked_add(cd_size)
        .ok_or_else(|| "hwpx: central directory end overflow".to_string())?;
    if cd_end > data.len() {
        return Err("hwpx: central directory out of bounds".into());
    }

    let mut pos = cd_off;
    let mut sections = Vec::new();
    for _ in 0..total_entries {
        if pos + 46 > cd_end || data[pos..pos + 4] != ZIP_CD_SIG {
            return Err("hwpx: corrupt central directory entry".into());
        }
        let flags = u16_le(data, pos + 8)?;
        let method = u16_le(data, pos + 10)?;
        let comp_size = usize::try_from(u32_le(data, pos + 20)?)
            .map_err(|_| "hwpx: compressed size overflow".to_string())?;
        let uncomp_size = u64::from(u32_le(data, pos + 24)?);
        let name_len = usize::from(u16_le(data, pos + 28)?);
        let extra_len = usize::from(u16_le(data, pos + 30)?);
        let comment_len = usize::from(u16_le(data, pos + 32)?);
        let lfh_off = usize::try_from(u32_le(data, pos + 42)?)
            .map_err(|_| "hwpx: local header offset overflow".to_string())?;

        let name_start = pos + 46;
        let name_end = name_start + name_len;
        if name_end + extra_len + comment_len > cd_end {
            return Err("hwpx: central directory entry extends past bounds".into());
        }
        let name = String::from_utf8_lossy(&data[name_start..name_end]).to_string();
        pos = name_end + extra_len + comment_len;

        if name.starts_with("Contents/section") && name.ends_with(".xml") {
            if (flags & 1) != 0 {
                return Err(format!("hwpx: encrypted ZIP entry unsupported: {name}"));
            }
            if uncomp_size > MAX_ENTRY_BYTES {
                return Err(format!("hwpx: ZIP entry exceeds safety cap: {name}"));
            }
            if lfh_off + 30 > data.len() || data[lfh_off..lfh_off + 4] != ZIP_LFH_SIG {
                return Err(format!("hwpx: corrupt local file header for {name}"));
            }
            let lfh_name_len = usize::from(u16_le(data, lfh_off + 26)?);
            let lfh_extra_len = usize::from(u16_le(data, lfh_off + 28)?);
            let payload_start = lfh_off + 30 + lfh_name_len + lfh_extra_len;
            let payload_end = payload_start
                .checked_add(comp_size)
                .ok_or_else(|| "hwpx: payload end overflow".to_string())?;
            let payload = data
                .get(payload_start..payload_end)
                .ok_or_else(|| format!("hwpx: truncated ZIP payload for {name}"))?;
            let raw = match method {
                0 => payload.to_vec(),
                8 => {
                    let mut dec = DeflateDecoder::new(payload);
                    let mut out = Vec::new();
                    dec.by_ref()
                        .take(MAX_ENTRY_BYTES + 1)
                        .read_to_end(&mut out)
                        .map_err(|e| format!("hwpx: deflate error in {name}: {e}"))?;
                    if out.len() as u64 > MAX_ENTRY_BYTES {
                        return Err(format!("hwpx: inflated entry exceeds cap: {name}"));
                    }
                    out
                }
                other => {
                    return Err(format!(
                        "hwpx: unsupported ZIP compression method {other} for {name}"
                    ));
                }
            };
            sections.push((name, raw));
        }
    }
    sections.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(sections)
}

fn unescape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let ent = &after[..semi];
            match ent {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    if let Ok(cp) = u32::from_str_radix(&ent[2..], 16)
                        && let Some(ch) = char::from_u32(cp)
                    {
                        out.push(ch);
                    }
                }
                _ if ent.starts_with('#') => {
                    if let Ok(cp) = ent[1..].parse::<u32>()
                        && let Some(ch) = char::from_u32(cp)
                    {
                        out.push(ch);
                    }
                }
                _ => {
                    out.push('&');
                    out.push_str(ent);
                    out.push(';');
                }
            }
            rest = &after[semi + 1..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn local_name(tag: &str) -> &str {
    tag.rsplit_once(':').map_or(tag, |(_, local)| local)
}

fn parse_attrs(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if key_start == i {
            break;
        }
        let key = &raw[key_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let quote = bytes[i];
        if quote != b'"' && quote != b'\'' {
            continue;
        }
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        let val = unescape_xml(&raw[val_start..i]);
        if i < bytes.len() {
            i += 1;
        }
        out.push((local_name(key).to_string(), val));
    }
    out
}

fn attr_u16(attrs: &[(String, String)], key: &str) -> Option<u16> {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, v)| v.parse::<u16>().ok())
}

struct CellBuilder {
    row: u16,
    col: u16,
    row_span: u16,
    col_span: u16,
    has_addr: bool,
    has_nested_table: bool,
    paras: Vec<String>,
    cur_para: String,
    in_para: bool,
}

impl CellBuilder {
    fn new() -> Self {
        Self {
            row: 0,
            col: 0,
            row_span: 1,
            col_span: 1,
            has_addr: false,
            has_nested_table: false,
            paras: Vec::new(),
            cur_para: String::new(),
            in_para: false,
        }
    }

    fn flush_para(&mut self) {
        let norm = normalize_ws(&self.cur_para);
        if !norm.is_empty() {
            self.paras.push(norm);
        }
        self.cur_para.clear();
        self.in_para = false;
    }

    fn finish(mut self) -> RawCell {
        self.flush_para();
        RawCell {
            row: self.row,
            col: self.col,
            row_span: self.row_span,
            col_span: self.col_span,
            text: self.paras.join(" "),
            has_nested_table: self.has_nested_table,
        }
    }
}

fn parse_section_xml(
    xml: &str,
    tables: &mut Vec<RawTable>,
    paragraphs: &mut Vec<String>,
) -> Result<(), String> {
    let mut pos = 0usize;
    let bytes = xml.as_bytes();
    let mut tbl_depth: usize = 0;
    let mut cur_table: Option<RawTable> = None;
    let mut cur_cell: Option<CellBuilder> = None;
    let mut in_text = false;
    let mut outer_para = String::new();
    let mut in_outer_para = false;

    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            if xml[pos..].starts_with("<!--") {
                let end = xml[pos + 4..]
                    .find("-->")
                    .ok_or_else(|| "hwpx: unterminated XML comment".to_string())?;
                pos = pos + 4 + end + 3;
                continue;
            }
            if xml[pos..].starts_with("<?") {
                let end = xml[pos + 2..]
                    .find("?>")
                    .ok_or_else(|| "hwpx: unterminated XML PI".to_string())?;
                pos = pos + 2 + end + 2;
                continue;
            }
            if xml[pos..].starts_with("<![CDATA[") {
                let end = xml[pos + 9..]
                    .find("]]>")
                    .ok_or_else(|| "hwpx: unterminated CDATA".to_string())?;
                let cdata = &xml[pos + 9..pos + 9 + end];
                if in_text {
                    if let Some(cell) = &mut cur_cell {
                        cell.cur_para.push_str(cdata);
                    } else if in_outer_para {
                        outer_para.push_str(cdata);
                    }
                }
                pos = pos + 9 + end + 3;
                continue;
            }
            let gt = xml[pos + 1..]
                .find('>')
                .ok_or_else(|| "hwpx: unterminated XML tag".to_string())?;
            let inside = xml[pos + 1..pos + 1 + gt].trim();
            pos = pos + 1 + gt + 1;
            if inside.is_empty() {
                continue;
            }
            let is_end = inside.starts_with('/');
            let is_self_closing = !is_end && inside.ends_with('/');
            let body = inside.trim_start_matches('/').trim_end_matches('/').trim();
            let (raw_tag, raw_attrs) = match body.find(|c: char| c.is_ascii_whitespace()) {
                Some(idx) => (&body[..idx], body[idx..].trim()),
                None => (body, ""),
            };
            let tag = local_name(raw_tag);

            if is_end {
                match tag {
                    "t" => in_text = false,
                    "p" => {
                        if let Some(cell) = &mut cur_cell {
                            if tbl_depth == 1 {
                                cell.flush_para();
                            }
                        } else if in_outer_para {
                            let norm = normalize_ws(&outer_para);
                            if !norm.is_empty() {
                                paragraphs.push(norm);
                            }
                            outer_para.clear();
                            in_outer_para = false;
                        }
                    }
                    "tc" => {
                        if tbl_depth == 1
                            && let Some(cell) = cur_cell.take()
                            && let Some(tbl) = &mut cur_table
                        {
                            if !cell.has_addr {
                                return Err(format!(
                                    "hwpx: table {} cell missing required cellAddr",
                                    tbl.table_idx
                                ));
                            }
                            tbl.cells.push(cell.finish());
                        }
                    }
                    "tbl" => {
                        if tbl_depth == 1 {
                            if let Some(tbl) = cur_table.take() {
                                tables.push(tbl);
                            }
                        }
                        tbl_depth = tbl_depth.saturating_sub(1);
                    }
                    _ => {}
                }
            } else {
                let attrs = if raw_attrs.is_empty() {
                    Vec::new()
                } else {
                    parse_attrs(raw_attrs)
                };
                match tag {
                    "tbl" => {
                        tbl_depth += 1;
                        if tbl_depth == 1 {
                            let nrows = attr_u16(&attrs, "rowCnt").unwrap_or(0);
                            let ncols = attr_u16(&attrs, "colCnt").unwrap_or(0);
                            cur_table = Some(RawTable {
                                table_idx: tables.len(),
                                nrows,
                                ncols,
                                cells: Vec::new(),
                            });
                        } else if let Some(cell) = &mut cur_cell {
                            cell.has_nested_table = true;
                        }
                        if is_self_closing {
                            if tbl_depth == 1
                                && let Some(tbl) = cur_table.take()
                            {
                                tables.push(tbl);
                            }
                            tbl_depth = tbl_depth.saturating_sub(1);
                        }
                    }
                    "tc" if tbl_depth == 1 => {
                        if !is_self_closing {
                            cur_cell = Some(CellBuilder::new());
                        }
                    }
                    "cellAddr" if tbl_depth == 1 => {
                        if let Some(cell) = &mut cur_cell
                            && let (Some(c), Some(r)) =
                                (attr_u16(&attrs, "colAddr"), attr_u16(&attrs, "rowAddr"))
                        {
                            cell.col = c;
                            cell.row = r;
                            cell.has_addr = true;
                        }
                    }
                    "cellSpan" if tbl_depth == 1 => {
                        if let Some(cell) = &mut cur_cell {
                            if let Some(cs) = attr_u16(&attrs, "colSpan") {
                                cell.col_span = cs;
                            }
                            if let Some(rs) = attr_u16(&attrs, "rowSpan") {
                                cell.row_span = rs;
                            }
                        }
                    }
                    "p" => {
                        if !is_self_closing {
                            if let Some(cell) = &mut cur_cell {
                                if tbl_depth == 1 {
                                    cell.in_para = true;
                                }
                            } else if tbl_depth == 0 {
                                in_outer_para = true;
                            }
                        }
                    }
                    "t" if !is_self_closing => {
                        in_text = true;
                    }
                    _ => {}
                }
            }
        } else {
            let next_lt = xml[pos..].find('<').map_or(bytes.len(), |rel| pos + rel);
            if in_text {
                let chunk = unescape_xml(&xml[pos..next_lt]);
                if let Some(cell) = &mut cur_cell {
                    if tbl_depth == 1 {
                        cell.cur_para.push_str(&chunk);
                    }
                } else if in_outer_para {
                    outer_para.push_str(&chunk);
                }
            }
            pos = next_lt;
        }
    }
    Ok(())
}

pub fn parse_hwpx(bytes: &[u8]) -> Result<RawDocument, String> {
    let sections = read_zip_sections(bytes)?;
    if sections.is_empty() {
        return Err("hwpx: no Contents/section*.xml found in ZIP archive".into());
    }
    let mut tables = Vec::new();
    let mut paragraphs = Vec::new();
    for (name, xml_bytes) in sections {
        let xml = String::from_utf8(xml_bytes)
            .map_err(|_| format!("hwpx: section {name} is not valid UTF-8"))?;
        parse_section_xml(&xml, &mut tables, &mut paragraphs)?;
    }
    Ok(RawDocument {
        format: HwpFormat::Hwpx,
        paragraphs,
        tables,
    })
}
