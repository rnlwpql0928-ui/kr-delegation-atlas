//! Safe MS-CFB (OLE2 Compound File Binary) reader for HWP 5.0 files.

use std::collections::BTreeSet;

pub const OLE2_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const ENDOFCHAIN: u32 = 0xFFFF_FFFE;
const FREESECT: u32 = 0xFFFF_FFFF;
const MAX_SECTORS: usize = 262_144;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub obj_type: u8,
    pub start_sector: u32,
    pub stream_size: u64,
}

#[derive(Debug, Clone)]
pub struct Cfb {
    data: Vec<u8>,
    sector_size: usize,
    mini_sector_size: usize,
    mini_cutoff: u64,
    fat: Vec<u32>,
    minifat: Vec<u32>,
    mini_stream: Vec<u8>,
    entries: Vec<DirEntry>,
}

fn read_u16_le(buf: &[u8], off: usize) -> Result<u16, String> {
    let slice = buf
        .get(off..off + 2)
        .ok_or_else(|| format!("cfb: truncated u16 at {off}"))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(buf: &[u8], off: usize) -> Result<u32, String> {
    let slice = buf
        .get(off..off + 4)
        .ok_or_else(|| format!("cfb: truncated u32 at {off}"))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn sector_slice(data: &[u8], sector: u32, sector_size: usize) -> Result<&[u8], String> {
    let idx = usize::try_from(sector).map_err(|_| "cfb: sector index overflow".to_string())?;
    let start = idx
        .checked_add(1)
        .and_then(|s| s.checked_mul(sector_size))
        .ok_or_else(|| "cfb: sector offset overflow".to_string())?;
    let end = start
        .checked_add(sector_size)
        .ok_or_else(|| "cfb: sector end overflow".to_string())?;
    data.get(start..end).ok_or_else(|| {
        format!(
            "cfb: sector {sector} out of bounds (file len={})",
            data.len()
        )
    })
}

fn read_chain(data: &[u8], fat: &[u32], start: u32, sector_size: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut cur = start;
    let mut seen = BTreeSet::new();
    while cur != ENDOFCHAIN && cur != FREESECT {
        if !seen.insert(cur) {
            return Err(format!("cfb: FAT cycle detected at sector {cur}"));
        }
        if seen.len() > MAX_SECTORS {
            return Err("cfb: FAT chain exceeds maximum sector limit".into());
        }
        out.extend_from_slice(sector_slice(data, cur, sector_size)?);
        let next = *fat
            .get(usize::try_from(cur).map_err(|_| "cfb: fat index overflow".to_string())?)
            .ok_or_else(|| format!("cfb: FAT index {cur} out of bounds"))?;
        cur = next;
    }
    Ok(out)
}

impl Cfb {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 512 {
            return Err(format!("cfb: file too small ({} bytes)", bytes.len()));
        }
        if bytes[0..8] != OLE2_MAGIC {
            return Err("cfb: invalid OLE2 magic header".into());
        }
        let major_ver = read_u16_le(bytes, 26)?;
        let sector_shift = read_u16_le(bytes, 30)?;
        let mini_shift = read_u16_le(bytes, 32)?;
        if !(9..=12).contains(&sector_shift) {
            return Err(format!("cfb: unsupported sector shift {sector_shift}"));
        }
        if !(3..=12).contains(&mini_shift) || mini_shift > sector_shift {
            return Err(format!("cfb: unsupported mini sector shift {mini_shift}"));
        }
        let sector_size = 1usize << sector_shift;
        let mini_sector_size = 1usize << mini_shift;
        let dir_start = read_u32_le(bytes, 48)?;
        let mini_cutoff = u64::from(read_u32_le(bytes, 56)?);
        let minifat_start = read_u32_le(bytes, 60)?;
        let difat_start = read_u32_le(bytes, 68)?;
        let num_difat = read_u32_le(bytes, 72)?;

        let mut difat = Vec::with_capacity(109);
        for i in 0..109usize {
            let s = read_u32_le(bytes, 76 + i * 4)?;
            if s != FREESECT && s != ENDOFCHAIN {
                difat.push(s);
            }
        }
        let mut cur_difat = difat_start;
        let mut seen_difat = BTreeSet::new();
        for _ in 0..num_difat.min(4096) {
            if cur_difat == ENDOFCHAIN || cur_difat == FREESECT {
                break;
            }
            if !seen_difat.insert(cur_difat) {
                return Err(format!("cfb: DIFAT cycle at sector {cur_difat}"));
            }
            let sec = sector_slice(bytes, cur_difat, sector_size)?;
            let count = sector_size / 4;
            for i in 0..count - 1 {
                let s = read_u32_le(sec, i * 4)?;
                if s != FREESECT && s != ENDOFCHAIN {
                    difat.push(s);
                }
            }
            cur_difat = read_u32_le(sec, (count - 1) * 4)?;
        }

        let mut fat = Vec::with_capacity(difat.len() * (sector_size / 4));
        for fat_sec in difat {
            let sec = sector_slice(bytes, fat_sec, sector_size)?;
            for i in 0..(sector_size / 4) {
                fat.push(read_u32_le(sec, i * 4)?);
            }
        }

        let dir_bytes = read_chain(bytes, &fat, dir_start, sector_size)?;
        let mut entries = Vec::new();
        for chunk in dir_bytes.chunks_exact(128) {
            let obj_type = chunk[66];
            if obj_type == 0 {
                continue;
            }
            let name_len = usize::from(read_u16_le(chunk, 64)?);
            if !(2..=64).contains(&name_len) || name_len % 2 != 0 {
                continue;
            }
            let units: Vec<u16> = chunk[0..name_len - 2]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let name: String = char::decode_utf16(units)
                .map(|r| r.unwrap_or('\u{FFFD}'))
                .collect();
            let start_sector = read_u32_le(chunk, 116)?;
            let size_lo = u64::from(read_u32_le(chunk, 120)?);
            let stream_size = if major_ver >= 4 {
                let size_hi = u64::from(read_u32_le(chunk, 124)?);
                size_lo | (size_hi << 32)
            } else {
                size_lo
            };
            entries.push(DirEntry {
                name,
                obj_type,
                start_sector,
                stream_size,
            });
        }

        let mini_stream = if let Some(root) = entries.iter().find(|e| e.obj_type == 5) {
            if root.start_sector != ENDOFCHAIN && root.start_sector != FREESECT {
                let mut raw = read_chain(bytes, &fat, root.start_sector, sector_size)?;
                let want = usize::try_from(root.stream_size)
                    .map_err(|_| "cfb: mini stream size overflow".to_string())?;
                raw.truncate(want);
                raw
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        let minifat = if minifat_start != ENDOFCHAIN && minifat_start != FREESECT {
            let raw = read_chain(bytes, &fat, minifat_start, sector_size)?;
            raw.chunks_exact(4)
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect()
        } else {
            Vec::new()
        };

        Ok(Self {
            data: bytes.to_vec(),
            sector_size,
            mini_sector_size,
            mini_cutoff,
            fat,
            minifat,
            mini_stream,
            entries,
        })
    }

    pub fn entries(&self) -> &[DirEntry] {
        &self.entries
    }

    pub fn read_entry(&self, entry: &DirEntry) -> Result<Vec<u8>, String> {
        let want = usize::try_from(entry.stream_size)
            .map_err(|_| format!("cfb: stream {} size overflow", entry.name))?;
        if want == 0 {
            return Ok(Vec::new());
        }
        if entry.obj_type != 5
            && entry.stream_size < self.mini_cutoff
            && !self.mini_stream.is_empty()
            && !self.minifat.is_empty()
        {
            let mut out = Vec::with_capacity(want);
            let mut cur = entry.start_sector;
            let mut seen = BTreeSet::new();
            while cur != ENDOFCHAIN && cur != FREESECT {
                if !seen.insert(cur) {
                    return Err(format!("cfb: MiniFAT cycle at sector {cur}"));
                }
                let start = usize::try_from(cur)
                    .ok()
                    .and_then(|s| s.checked_mul(self.mini_sector_size))
                    .ok_or_else(|| "cfb: mini sector offset overflow".to_string())?;
                let end = start
                    .checked_add(self.mini_sector_size)
                    .ok_or_else(|| "cfb: mini sector end overflow".to_string())?;
                let slice = self.mini_stream.get(start..end).ok_or_else(|| {
                    format!("cfb: mini sector {cur} out of bounds for {}", entry.name)
                })?;
                out.extend_from_slice(slice);
                cur = *self
                    .minifat
                    .get(
                        usize::try_from(cur)
                            .map_err(|_| "cfb: minifat idx overflow".to_string())?,
                    )
                    .ok_or_else(|| format!("cfb: MiniFAT index {cur} out of bounds"))?;
            }
            if out.len() < want {
                return Err(format!(
                    "cfb: mini stream {} truncated ({} < {want})",
                    entry.name,
                    out.len()
                ));
            }
            out.truncate(want);
            return Ok(out);
        }
        let mut raw = read_chain(&self.data, &self.fat, entry.start_sector, self.sector_size)?;
        if raw.len() < want {
            return Err(format!(
                "cfb: stream {} truncated ({} < {want})",
                entry.name,
                raw.len()
            ));
        }
        raw.truncate(want);
        Ok(raw)
    }

    pub fn read_stream_by_name(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        match self
            .entries
            .iter()
            .find(|e| e.obj_type == 2 && e.name == name)
        {
            Some(e) => self.read_entry(e).map(Some),
            None => Ok(None),
        }
    }

    pub fn section_streams(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let mut secs: Vec<(u32, &DirEntry)> = self
            .entries
            .iter()
            .filter_map(|e| {
                if e.obj_type == 2 {
                    e.name
                        .strip_prefix("Section")
                        .and_then(|n| n.parse::<u32>().ok())
                        .map(|idx| (idx, e))
                } else {
                    None
                }
            })
            .collect();
        secs.sort_by_key(|(idx, _)| *idx);
        let mut out = Vec::with_capacity(secs.len());
        for (_, entry) in secs {
            out.push((entry.name.clone(), self.read_entry(entry)?));
        }
        Ok(out)
    }
}
