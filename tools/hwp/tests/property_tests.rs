//! Seeded property tests, synthetic HWP5/HWPX round-trip oracles, positive controls,
//! fail-closed fuzz tests, and spec/ids.md boundary tests for `lawpro-hwp`.

use flate2::Compression;
use flate2::write::DeflateEncoder;
use lawpro_hwp::cfb::OLE2_MAGIC;
use lawpro_hwp::ids::{validate_doc_id, validate_node_id};
use lawpro_hwp::model::{CellStatus, HwpFormat, ManifestEntry};
use lawpro_hwp::table::{normalize_document, sha256_hex};
use lawpro_hwp::{detect_format, parse_bytes, render_csv};
use std::io::Write;

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn range(&mut self, bound: usize) -> usize {
        usize::try_from(self.next_u64() % (bound as u64)).unwrap_or(0)
    }
}

fn push_hwp_record(buf: &mut Vec<u8>, tag: u16, level: u16, payload: &[u8]) {
    let size = payload.len();
    let hdr_size = if size < 0xFFF { size } else { 0xFFF };
    let hdr: u32 =
        u32::from(tag & 0x3FF) | (u32::from(level & 0x3FF) << 10) | ((hdr_size as u32) << 20);
    buf.extend_from_slice(&hdr.to_le_bytes());
    if size >= 0xFFF {
        buf.extend_from_slice(&(size as u32).to_le_bytes());
    }
    buf.extend_from_slice(payload);
}

fn encode_para_text(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for u in text.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

fn build_synthetic_hwp5(
    nrows: u16,
    ncols: u16,
    cells: &[(u16, u16, u16, u16, String)],
    encrypted: bool,
) -> Vec<u8> {
    let mut rec_stream = Vec::new();
    push_hwp_record(&mut rec_stream, 71, 1, b" lbt\x00\x00\x00\x00");
    let mut tbl_payload = Vec::new();
    tbl_payload.extend_from_slice(&0u32.to_le_bytes());
    tbl_payload.extend_from_slice(&nrows.to_le_bytes());
    tbl_payload.extend_from_slice(&ncols.to_le_bytes());
    push_hwp_record(&mut rec_stream, 77, 2, &tbl_payload);

    for (r, c, rs, cs, txt) in cells {
        let mut lh = vec![0u8; 16];
        lh[0..2].copy_from_slice(&1u16.to_le_bytes());
        lh[8..10].copy_from_slice(&c.to_le_bytes());
        lh[10..12].copy_from_slice(&r.to_le_bytes());
        lh[12..14].copy_from_slice(&cs.to_le_bytes());
        lh[14..16].copy_from_slice(&rs.to_le_bytes());
        push_hwp_record(&mut rec_stream, 72, 2, &lh);
        push_hwp_record(&mut rec_stream, 66, 2, &[0u8; 8]);
        push_hwp_record(&mut rec_stream, 67, 3, &encode_para_text(txt));
    }

    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    let _ = enc.write_all(&rec_stream);
    let comp_sec = enc.finish().unwrap_or_default();

    let mut fh = vec![0u8; 256];
    let sig = b"HWP Document File";
    fh[0..sig.len()].copy_from_slice(sig);
    let flags: u32 = 1u32 | if encrypted { 2u32 } else { 0u32 };
    fh[36..40].copy_from_slice(&flags.to_le_bytes());

    // Build minimal valid OLE2 CFBF (512-byte sectors):
    // sector 0 = FAT, sector 1 = Directory, sector 2 = FileHeader (1 sector), sector 3.. = Section0
    let sec_size = 512usize;
    let sec0_sectors = comp_sec.len().div_ceil(sec_size).max(1);
    let total_sectors = 3 + sec0_sectors;
    let mut file = vec![0u8; (total_sectors + 1) * sec_size];

    // Header (512 bytes)
    file[0..8].copy_from_slice(&OLE2_MAGIC);
    file[24..26].copy_from_slice(&0x003Eu16.to_le_bytes());
    file[26..28].copy_from_slice(&0x0003u16.to_le_bytes());
    file[28..30].copy_from_slice(&0xFFFEu16.to_le_bytes());
    file[30..32].copy_from_slice(&9u16.to_le_bytes());
    file[32..34].copy_from_slice(&6u16.to_le_bytes());
    file[44..48].copy_from_slice(&1u32.to_le_bytes()); // num FAT sectors
    file[48..52].copy_from_slice(&1u32.to_le_bytes()); // dir start sector
    file[56..60].copy_from_slice(&0u32.to_le_bytes()); // mini cutoff = 0 (all regular FAT)
    file[60..64].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes()); // no minifat
    file[68..72].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes()); // no difat chain
    file[72..76].copy_from_slice(&0u32.to_le_bytes());
    for i in 0..109usize {
        let val = if i == 0 { 0u32 } else { 0xFFFF_FFFFu32 };
        file[76 + i * 4..80 + i * 4].copy_from_slice(&val.to_le_bytes());
    }

    // Sector 0: FAT
    let fat_off = sec_size;
    let mut fat = vec![0xFFFF_FFFFu32; sec_size / 4];
    fat[0] = 0xFFFF_FFFD; // FATSECT
    fat[1] = 0xFFFF_FFFE; // Directory
    fat[2] = 0xFFFF_FFFE; // FileHeader
    for s in 0..sec0_sectors {
        let idx = 3 + s;
        fat[idx] = if s + 1 < sec0_sectors {
            (idx + 1) as u32
        } else {
            0xFFFF_FFFE
        };
    }
    for (i, v) in fat.iter().enumerate() {
        file[fat_off + i * 4..fat_off + (i + 1) * 4].copy_from_slice(&v.to_le_bytes());
    }

    // Sector 1: Directory entries (Root, FileHeader, Section0)
    let dir_off = 2 * sec_size;
    let write_dir =
        |buf: &mut [u8], slot: usize, name: &str, obj_type: u8, start: u32, size: u32| {
            let base = dir_off + slot * 128;
            let units: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            for (k, u) in units.iter().enumerate() {
                buf[base + k * 2..base + k * 2 + 2].copy_from_slice(&u.to_le_bytes());
            }
            buf[base + 64..base + 66].copy_from_slice(&((units.len() * 2) as u16).to_le_bytes());
            buf[base + 66] = obj_type;
            buf[base + 116..base + 120].copy_from_slice(&start.to_le_bytes());
            buf[base + 120..base + 124].copy_from_slice(&size.to_le_bytes());
        };
    write_dir(&mut file, 0, "Root Entry", 5, 0xFFFF_FFFE, 0);
    write_dir(&mut file, 1, "FileHeader", 2, 2, fh.len() as u32);
    write_dir(&mut file, 2, "Section0", 2, 3, comp_sec.len() as u32);

    // Sector 2: FileHeader
    file[3 * sec_size..3 * sec_size + fh.len()].copy_from_slice(&fh);
    // Sector 3..: Section0
    file[4 * sec_size..4 * sec_size + comp_sec.len()].copy_from_slice(&comp_sec);
    file
}

fn build_synthetic_hwpx(
    nrows: u16,
    ncols: u16,
    cells: &[(u16, u16, u16, u16, String)],
    compress: bool,
) -> Vec<u8> {
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><hs:sec xmlns:hs=\"urn:hs\" xmlns:hp=\"urn:hp\"><hp:tbl rowCnt=\"{nrows}\" colCnt=\"{ncols}\">"
    );
    for r in 0..nrows {
        xml.push_str("<hp:tr>");
        for (cr, cc, rs, cs, txt) in cells.iter().filter(|c| c.0 == r) {
            let esc = txt
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            xml.push_str(&format!(
                "<hp:tc><hp:cellAddr colAddr=\"{cc}\" rowAddr=\"{cr}\"/><hp:cellSpan colSpan=\"{cs}\" rowSpan=\"{rs}\"/><hp:subList><hp:p><hp:run><hp:t>{esc}</hp:t></hp:run></hp:p></hp:subList></hp:tc>"
            ));
        }
        xml.push_str("</hp:tr>");
    }
    xml.push_str("</hp:tbl></hs:sec>");

    let raw = xml.as_bytes();
    let (method, payload) = if compress {
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        let _ = enc.write_all(raw);
        (8u16, enc.finish().unwrap_or_default())
    } else {
        (0u16, raw.to_vec())
    };
    let name = b"Contents/section0.xml";

    let mut zip = Vec::new();
    // Local file header
    let lfh_off = 0u32;
    zip.extend_from_slice(&[0x50, 0x4B, 0x03, 0x04]);
    zip.extend_from_slice(&20u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&method.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u32.to_le_bytes());
    zip.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    zip.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(name);
    zip.extend_from_slice(&payload);

    // Central directory
    let cd_off = zip.len() as u32;
    zip.extend_from_slice(&[0x50, 0x4B, 0x01, 0x02]);
    zip.extend_from_slice(&20u16.to_le_bytes());
    zip.extend_from_slice(&20u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&method.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u32.to_le_bytes());
    zip.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    zip.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u32.to_le_bytes());
    zip.extend_from_slice(&lfh_off.to_le_bytes());
    zip.extend_from_slice(name);
    let cd_size = (zip.len() as u32) - cd_off;

    // EOCD
    zip.extend_from_slice(&[0x50, 0x4B, 0x05, 0x06]);
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&1u16.to_le_bytes());
    zip.extend_from_slice(&1u16.to_le_bytes());
    zip.extend_from_slice(&cd_size.to_le_bytes());
    zip.extend_from_slice(&cd_off.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip
}

#[test]
fn prop_seeded_hwp5_and_hwpx_roundtrip_oracle_120_cases() {
    let mut rng = Rng(0x2026_1214_cafe_babe);
    let rates = [
        "1천분의 3",
        "1천분의 4",
        "1천분의 5",
        "1천분의 6",
        "1천분의 7",
    ];
    let caps = [
        "20만원",
        "25만원",
        "30만원",
        "80만원",
        "250,000원",
        "800,000원",
        "-",
    ];
    let expected_rate_num = [3u64, 4, 5, 6, 7];
    let expected_cap_won = [
        Some(200_000u64),
        Some(250_000),
        Some(300_000),
        Some(800_000),
        Some(250_000),
        Some(800_000),
        None,
    ];

    for case in 0..120usize {
        let data_rows = (rng.range(4) + 2) as u16;
        let nrows = data_rows + 1;
        let ncols = 4u16;
        let mut cells = vec![
            (0, 0, 1, 1, "거래내용".to_string()),
            (0, 1, 1, 1, "거래금액".to_string()),
            (0, 2, 1, 1, "상한요율".to_string()),
            (0, 3, 1, 1, "한도액".to_string()),
        ];
        // Row-spanned col-0 category header covering all data rows
        cells.push((1, 0, data_rows, 1, "1. 매매ㆍ교환".to_string()));
        let mut oracle = Vec::new();
        for r in 1..nrows {
            let ri = rng.range(rates.len());
            let ci = rng.range(caps.len());
            cells.push((r, 1, 1, 1, format!("{r}천만원 미만")));
            cells.push((r, 2, 1, 1, rates[ri].to_string()));
            cells.push((r, 3, 1, 1, caps[ci].to_string()));
            oracle.push((r, expected_rate_num[ri], expected_cap_won[ci]));
        }

        let is_hwpx = case % 2 == 1;
        let bytes = if is_hwpx {
            build_synthetic_hwpx(nrows, ncols, &cells, case % 4 == 1)
        } else {
            build_synthetic_hwp5(nrows, ncols, &cells, false)
        };
        let fmt = detect_format(&bytes).expect("format detected");
        assert_eq!(
            fmt,
            if is_hwpx {
                HwpFormat::Hwpx
            } else {
                HwpFormat::Hwp5
            }
        );

        let raw = parse_bytes(&bytes).expect("synthetic HWP parsed");
        assert_eq!(raw.tables.len(), 1);
        assert_eq!(raw.tables[0].nrows, nrows);
        assert_eq!(raw.tables[0].ncols, ncols);

        let entry = ManifestEntry {
            doc_id: "KR:ordin:6110000:2000188:20221230".into(),
            annex_path: "byeolpyo-1".into(),
            title: "테스트 조례".into(),
            domain: "municipal_brokerage".into(),
            source_path: format!("synthetic/case_{case}.hwp"),
            expected_sha256: Some(sha256_hex(&bytes)),
        };
        let (recs, summary) = normalize_document(&entry, &bytes, &raw).expect("normalize ok");
        assert_eq!(summary.unparsed_count, 0);
        assert_eq!(summary.merged_header_count, 1);

        // Verify deterministic double-run CSV match
        let csv1 = render_csv(&recs);
        let (recs2, _) = normalize_document(&entry, &bytes, &raw).expect("normalize2 ok");
        assert_eq!(csv1, render_csv(&recs2));

        // Verify every data cell against independent oracle
        for (r, exp_rate, exp_cap) in oracle {
            let rate_cell = recs
                .iter()
                .find(|c| c.row == r && c.col == 2)
                .expect("rate cell exists");
            assert_eq!(rate_cell.status, CellStatus::Parsed);
            assert_eq!(rate_cell.header_row, "1. 매매ㆍ교환");
            assert_eq!(rate_cell.header_col, "상한요율");
            assert!(!rate_cell.human_checked);
            assert!(!rate_cell.model_reviewed);
            let pv = rate_cell.parsed_value.as_ref().expect("rate parsed");
            assert_eq!(
                (pv.num, pv.den, pv.unit.as_str()),
                (exp_rate, 1000, "ratio")
            );

            let cap_cell = recs
                .iter()
                .find(|c| c.row == r && c.col == 3)
                .expect("cap cell exists");
            assert_eq!(cap_cell.status, CellStatus::Parsed);
            match exp_cap {
                Some(w) => {
                    let pv = cap_cell.parsed_value.as_ref().expect("cap parsed");
                    assert_eq!((pv.num, pv.den, pv.unit.as_str()), (w, 1, "won"));
                }
                None => assert!(cap_cell.parsed_value.is_none()),
            }
        }
    }
}

#[test]
fn positive_controls_and_fail_closed_boundaries() {
    // 1. Encrypted HWP5 MUST fail closed
    let enc_bytes = build_synthetic_hwp5(1, 1, &[(0, 0, 1, 1, "비밀".into())], true);
    let err = parse_bytes(&enc_bytes).expect_err("encrypted HWP5 must fail closed");
    assert!(err.contains("encrypted"));

    // 2. Out-of-bounds cell geometry MUST emit CellStatus::Unparsed (never silent pass!)
    let bad_geom = build_synthetic_hwp5(
        2,
        2,
        &[
            (0, 0, 1, 1, "구분".into()),
            (0, 1, 1, 1, "상한요율".into()),
            (5, 1, 1, 1, "1천분의 6".into()),
        ],
        false,
    );
    let raw = parse_bytes(&bad_geom).expect("binary decoded");
    let entry = ManifestEntry {
        doc_id: "KR:rule:007292:20260828".into(),
        annex_path: "byeolpyo-1".into(),
        title: "양성 대조".into(),
        domain: "ministerial_brokerage".into(),
        source_path: "synthetic/oob.hwp".into(),
        expected_sha256: None,
    };
    let (recs, sum) = normalize_document(&entry, &bad_geom, &raw).expect("normalized");
    assert_eq!(sum.unparsed_count, 1);
    assert!(recs.iter().any(|c| c.status == CellStatus::Unparsed));

    // 3. Multi-numeric ambiguous cell MUST emit CellStatus::Review (zero silent guessing!)
    let ambig = build_synthetic_hwpx(
        2,
        2,
        &[
            (0, 0, 1, 1, "구분".into()),
            (0, 1, 1, 1, "요금".into()),
            (1, 0, 1, 1, "1급지".into()),
            (1, 1, 1, 1, "500원(심야 300원)".into()),
        ],
        true,
    );
    let raw_amb = parse_bytes(&ambig).expect("ambig parsed");
    let (recs_amb, sum_amb) = normalize_document(&entry, &ambig, &raw_amb).expect("norm");
    assert_eq!(sum_amb.review_count, 1);
    let amb_cell = recs_amb
        .iter()
        .find(|c| c.row == 1 && c.col == 1)
        .expect("cell");
    assert_eq!(amb_cell.status, CellStatus::Review);
    assert!(amb_cell.parsed_value.is_none());

    // 4. spec/ids.md entry-boundary validator MUST reject placeholder 0000000 and bad paths
    assert!(validate_doc_id("KR:ordin:0000000:2000188:20221230").is_err());
    assert!(validate_doc_id("KR:ordin:6110000:2000188:20221230").is_ok());
    assert!(validate_node_id("KR:rule:007292:20260828#byeolpyo-1").is_ok());
    assert!(validate_node_id("KR:rule:007292:20260828#byeolpyo-1/1.2").is_ok());
    assert!(validate_node_id("KR:act:001649:20260701#111-1-1-3-1").is_err());

    // 5. Truncated / random bytes MUST fail cleanly with zero panics
    assert!(parse_bytes(&[]).is_err());
    assert!(parse_bytes(&OLE2_MAGIC).is_err());
    assert!(parse_bytes(b"PK\x03\x04corrupt").is_err());
}
