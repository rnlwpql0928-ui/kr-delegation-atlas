//! 공통: 오류, 정규식 묶음, 꼬리표 지우기, 글자 자르기, 해시, CSV 칸, 날짜, 노드 id 검사.

use regex::Regex;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug)]
pub enum Error {
    Io { path: String, msg: String },
    Parse { what: String, msg: String },
    Input(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, msg } => write!(f, "파일 오류 {path}: {msg}"),
            Error::Parse { what, msg } => write!(f, "읽기 오류 {what}: {msg}"),
            Error::Input(m) => write!(f, "입력 오류: {m}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

pub fn read_text(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| Error::Io {
        path: path.display().to_string(),
        msg: e.to_string(),
    })
}

/// 임시 파일에 쓴 뒤 이름을 바꿔 원자적으로 쓴다.
pub fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let io = |e: std::io::Error| Error::Io {
        path: path.display().to_string(),
        msg: e.to_string(),
    };
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, text).map_err(io)?;
    std::fs::rename(&tmp, path).map_err(io)?;
    Ok(())
}

/// 한 번 만들어 두고 같이 쓰는 정규식 묶음.
pub struct Pat {
    pub tag_angle: Regex,
    pub tag_square: Regex,
    pub art_head: Regex,
    pub para: Regex,
    pub item: Regex,
    pub mok: Regex,
    pub table_ho_header: Regex,
    pub table_ho_row: Regex,
    pub table_dot_item: Regex,
    pub bracket_block_start: Regex,
    pub cite: Regex,
    pub chain_gap: Regex,
    pub annex_prefix: Regex,
    pub byeolpyo_prefix: Regex,
    pub bare_law_art_prefix: Regex,
    pub typo_art_prefix: Regex,
    pub deleg: Regex,
    pub date_kr: Regex,
    pub date_dot: Regex,
    pub date_range_before: Regex,
    pub expired_past_qual: Regex,
    pub agency_use: Regex,
    pub gov_set: Regex,
    pub gov_item: Regex,
    pub gov_minister: Regex,
    pub paren: Regex,
    pub arabic_tail: Regex,
    pub arabic_inner: Regex,
    pub commit_kind: Regex,
    pub commit_mst: Regex,
    pub commit_date: Regex,
    /// `spec/ids.md` §1 중앙 법령 머리(판 id + 선택 `#자리`).
    pub node_doc: Regex,
    /// `spec/ids.md` §1 `#` 뒤 자리.
    pub node_path: Regex,
}

static PAT: OnceLock<std::result::Result<Pat, String>> = OnceLock::new();

pub fn pat() -> Result<&'static Pat> {
    match PAT.get_or_init(build_pat) {
        Ok(p) => Ok(p),
        Err(e) => Err(Error::Input(format!("정규식 오류: {e}"))),
    }
}

fn build_pat() -> std::result::Result<Pat, String> {
    let r = |s: &str| Regex::new(s).map_err(|e| e.to_string());
    Ok(Pat {
        tag_angle: r(r"<[^<>]*>")?,
        tag_square: r(
            r"\[(?:본조|종전|전문개정|제목개정|시행일|헌법|단순위헌|한정위헌|한정합헌|법률|대통령령|총리령|[가-힣]*부령|제\d+(?:조|장|절|관|항))[^\]]*\]",
        )?,
        art_head: r(r"^#####\s*제(\d+)조(?:의(\d+))?\s*(?:\((.*)\))?\s*$")?,
        para: r(r"^\*\*(?:([①-⑳㉑-㉟㊱-㊿])|<(\d+)>)\*\*\s*(.*)$")?,
        item: r(r"^(\d+)(?:의(\d+))?\\\.\s*(.*)$")?,
        mok: r(r"^([가-힣])(?:의(\d+))?\\\.\s*(.*)$")?,
        table_ho_header: r(r"^\s*[│┃]\s*호\s*별\s*[│┃]")?,
        table_ho_row: r(r"^\s*[│┃]\s*([1-9]\d*)(?:의(\d+))?\s*[│┃]([^│┃]*)[│┃]")?,
        table_dot_item: r(r"^\s*┃\s*([1-9]\d*)(?:의(\d+))?\.(?:\s+(\S.*)|([^\d.\s].*))$")?,
        bracket_block_start: r(
            r"^\[(?:법률|대통령령|총리령|[가-힣]*부령|헌법|20\d{2}헌|19\d{2}헌)",
        )?,
        // 「동조」「동항」은 앞 글자가 한글이면(「협동조합」) 인용이 아니다. 그 판단은 refs::extract가 한다.
        // 조약·협정의 소수점 조문(제2.11조, 제2.11.1조)은 통째로 잡아 뒤의 제N항이 bare-hang으로 새지 않게 한다.
        cite: r(
            r"(같은\s?조|같은\s?항|동조|동항|제\d+\.\d+(?:\.\d+)?조(?:\d+|의\s?\d+)?|제(\d+)조(?:의\s?(\d+))?|제(\d+)항)(?:\s?제(\d+)항)?(?:\s?제(\d+)호(?:의(\d+))?)?",
        )?,
        // 「에서」는 「제A조에서 제B조까지」 범위 꼴일 때만 refs.rs에서 별도로 허용한다.
        chain_gap: r(
            r"^(?:\s|,|ㆍ|·|및|또는|와|과|부터|까지|내지|이나|나|그리고|제\d+호(?:의\s?\d+)?|제\d+항|\d+조(?:의\s?\d+)?|제\d+장|제\d+절|제\d+관|[가-힣]목|\d+\)|의\s?표|의\s?규정|규정|계산식|단서|본문|전단|후단|각\s?호|각\s?목|외의\s?부분)*$",
        )?,
        annex_prefix: r(r"부속서\s*[A-Za-z0-9가-하Ⅰ-Ⅻ-]+(?:\s*제\d+[부편장절관])?$")?,
        byeolpyo_prefix: r(
            r"(?:별표\s*\d+(?:의\d+)?|별지\s*제?\d+호(?:의\d+)?(?:서식)?|관세율표)(?:\s*제\d+[류부편장절관])?$",
        )?,
        bare_law_art_prefix: r(r"(?:^|[\s(\[,ㆍ·:「『“])(법|영)\s+(\d+)조(?:의\s?(\d+))?\s*$")?,
        typo_art_prefix: r(r"제\d+(?:조\d+|의\d+)\s*$")?,
        deleg: r(r"(대통령령|총리령|[가-힣]{2,12}부령)(?:으로|이)\s?정(?:하|한|할|함|해)")?,
        date_kr: r(r"(\d{4})년\s?(\d{1,2})월\s?(\d{1,2})일\s?까지")?,
        date_dot: r(r"(\d{4})\.\s?(\d{1,2})\.\s?(\d{1,2})\.?\s?까지")?,
        date_range_before: r(
            r"(?:\d{4}(?:년\s*\d{1,2}월\s*\d{1,2}일|\.\s*\d{1,2}\.\s*\d{1,2}\.?)|날|일|시점|개시일|종료일|취득일|양도일)\s*(?:부터|에서)[^.;\n]{0,40}$",
        )?,
        expired_past_qual: r(
            r"^(?:의\s*(?:기간|매출|소득|수입|분)|[^.;\n]{0,50}?(?:하였을\s?것|아니하였을\s?것|않았을\s?것|매매계약을\s*체결하고\s*계약금을\s*납부한\s*경우|(?:신축된|폐업한|체결한|체결된|아니한|않은|준공된|완료한|착공한|보유한|거주한|가입한|취득한|공급받은|공급한|발생한|지급한|출자한|양도한|수입신고한|매입한|기부한|지출한|신고한|신청한|등록한|설립된|지정된|승인된|승인받은|인가된|허가받은|확인받은|결정을\s*받은|임대한|분양받은|개시한|납부한)\s))",
        )?,
        agency_use: r(r"([가-힣]{1,15})(부장관|부령|처장|청장)")?,
        gov_set: r(r"([가-힣]{2,15}(?:부|처|청))(?:을|를)\s?둔다")?,
        gov_item: r(r"^\d+\\\.\s*([가-힣]{2,15}부)\s*$")?,
        gov_minister: r(r"([가-힣]{2,15}부)장관")?,
        paren: r(r"\(([^()]{1,30})\)")?,
        arabic_tail: r(
            r"(?:(\d[\d,]*)\s?분의\s?(\d[\d,]*)|(\d[\d,]*(?:\.\d+)?))\s?([가-힣]{0,2})$",
        )?,
        arabic_inner: r(
            r"^\s*(?:(\d[\d,]*)\s?분의\s?(\d[\d,]*)|(\d[\d,]*(?:\.\d+)?))\s?([가-힣]{0,2})\s*$",
        )?,
        commit_kind: r(r"\(([^()]+)\)\s*$")?,
        commit_mst: r(r"법령MST:\s*(\d+)")?,
        commit_date: r(r"공포일자:\s*(\d{4}-\d{2}-\d{2})")?,
        node_doc: r(r"^KR:(act|decree|rule):[0-9]{6}:[0-9]{8}(#.+)?$")?,
        node_path: r(
            r"^([0-9]+(_[0-9]+)?(-[0-9]+(_[0-9]+)?){0,3}|(byeolpyo|seosik|burok)-[0-9]+(_[0-9]+)?(/[0-9]+(\.[0-9]+)*)?|buchik-[0-9]+-[0-9]+(_[0-9]+)?(-[0-9]+(_[0-9]+)?){0,3}|reason)$",
        )?,
    })
}

/// 원문자 항 번호(①~⑳, ㉑~㉟, ㊱~㊿)를 1..=50 숫자로 바꾼다.
pub fn circled_para_num(ch: char) -> Option<u32> {
    match ch {
        '\u{2460}'..='\u{2473}' => Some((ch as u32) - 0x2460 + 1),
        '\u{3251}'..='\u{325F}' => Some((ch as u32) - 0x3251 + 21),
        '\u{32B1}'..='\u{32BF}' => Some((ch as u32) - 0x32B1 + 36),
        _ => None,
    }
}

/// 지시어(`이 영`, `이 법`, `이 규칙`, `같은 법`, `동법` 등) 바로 앞이 단어 경계인지 본다.
/// 한글이나 닫는 괄호·따옴표(`)`, `]`, `」`, `"`) 뒤는 조사(`~이`)일 수 있으므로 제외한다.
pub fn is_word_start_before(prefix: &str) -> bool {
    match prefix.chars().next_back() {
        None => true,
        Some(c) => {
            c.is_whitespace()
                || matches!(
                    c,
                    '(' | '[' | '「' | '『' | '“' | ',' | 'ㆍ' | '·' | ':' | ';'
                )
        }
    }
}

/// `spec/ids.md` 정규식에 맞는 중앙 법령 노드 id인지 본다. `#`가 있으면 그 뒤 자리도 본다.
pub fn node_id_ok(p: &Pat, s: &str) -> bool {
    if !p.node_doc.is_match(s) {
        return false;
    }
    match s.split_once('#') {
        Some((_, path)) => p.node_path.is_match(path),
        None => true,
    }
}

/// `<개정 …>` 같은 꺾쇠 꼬리표와 `[본조신설 …]` 같은 대괄호 꼬리표를 지운다.
pub fn strip_tags(p: &Pat, s: &str) -> String {
    let a = p.tag_square.replace_all(s, "");
    p.tag_angle.replace_all(&a, "").into_owned()
}

pub fn truncate_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// FNV-1a 64비트. 후보 id의 글 해시로 쓴다(암호용 아님).
pub fn fnv64(parts: &[&str]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        for b in part.bytes().chain(std::iter::once(0xffu8)) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

/// FIPS 180-4 SHA-256 (외부 크레이트 없이 원문 파일 바이트 해시 계산).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut buf = data.to_vec();
    buf.push(0x80);
    while (buf.len() % 64) != 56 {
        buf.push(0);
    }
    buf.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in buf.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).map_err(|e| Error::Io {
        path: path.display().to_string(),
        msg: e.to_string(),
    })?;
    Ok(sha256_hex(&bytes))
}

pub fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn parse_ymd(s: &str) -> Result<(u32, u32, u32)> {
    let parts: Vec<&str> = s.trim().split('-').collect();
    if parts.len() != 3 {
        return Err(Error::Input(format!("날짜 꼴이 아님(YYYY-MM-DD): {s}")));
    }
    let n = |x: &str| {
        x.parse::<u32>()
            .map_err(|_| Error::Input(format!("날짜 꼴이 아님: {s}")))
    };
    let (y, m, d) = (n(parts[0])?, n(parts[1])?, n(parts[2])?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return Err(Error::Input(format!("날짜 범위 밖: {s}")));
    }
    Ok((y, m, d))
}
