use std::collections::BTreeMap;

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(&mut out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn csv_field(s: &str) -> String {
    let clean = s.replace(['\r', '\n'], " ");
    if clean.contains([',', '"']) {
        format!("\"{}\"", clean.replace('"', "\"\""))
    } else {
        clean
    }
}

pub struct Obj {
    buf: String,
}

pub fn obj() -> Obj {
    Obj {
        buf: String::from("{"),
    }
}

impl Obj {
    fn key(&mut self, k: &str) {
        if self.buf.len() > 1 {
            self.buf.push(',');
        }
        self.buf.push_str(&esc(k));
        self.buf.push(':');
    }

    pub fn s(mut self, k: &str, v: &str) -> Self {
        self.key(k);
        self.buf.push_str(&esc(v));
        self
    }

    pub fn n(mut self, k: &str, v: usize) -> Self {
        self.key(k);
        self.buf.push_str(&v.to_string());
        self
    }

    pub fn b(mut self, k: &str, v: bool) -> Self {
        self.key(k);
        self.buf.push_str(if v { "true" } else { "false" });
        self
    }

    pub fn raw(mut self, k: &str, v: &str) -> Self {
        self.key(k);
        self.buf.push_str(v);
        self
    }

    pub fn end(mut self) -> String {
        self.buf.push('}');
        self.buf
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Val>),
    Obj(BTreeMap<String, Val>),
}

impl Val {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Val::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[Val]> {
        match self {
            Val::Arr(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    pub fn as_obj(&self) -> Option<&BTreeMap<String, Val>> {
        match self {
            Val::Obj(o) => Some(o),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Val> {
        self.as_obj()?.get(key)
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\r' | b'\n') {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn val(&mut self) -> Result<Val, String> {
        self.ws();
        match self.peek().ok_or("unexpected EOF")? {
            b'"' => self.str_lit().map(Val::Str),
            b'{' => self.obj(),
            b'[' => self.arr(),
            b't' => self.expect_bytes(b"true").map(|()| Val::Bool(true)),
            b'f' => self.expect_bytes(b"false").map(|()| Val::Bool(false)),
            b'n' => self.expect_bytes(b"null").map(|()| Val::Null),
            b'-' | b'0'..=b'9' => self.num(),
            other => Err(format!("unexpected byte 0x{other:02x} at {}", self.i)),
        }
    }

    fn expect_bytes(&mut self, pat: &[u8]) -> Result<(), String> {
        if self.b.get(self.i..self.i + pat.len()) == Some(pat) {
            self.i += pat.len();
            Ok(())
        } else {
            Err(format!("expected token at {}", self.i))
        }
    }

    fn str_lit(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("expected '\"' at {}", self.i));
        }
        self.i += 1;
        let mut out = String::new();
        while self.i < self.b.len() {
            let start = self.i;
            while self.i < self.b.len() && self.b[self.i] != b'"' && self.b[self.i] != b'\\' {
                self.i += 1;
            }
            let chunk = std::str::from_utf8(&self.b[start..self.i])
                .map_err(|e| format!("invalid utf-8: {e}"))?;
            out.push_str(chunk);
            if self.i >= self.b.len() {
                return Err("unterminated string".to_string());
            }
            if self.b[self.i] == b'"' {
                self.i += 1;
                return Ok(out);
            }
            self.i += 1;
            let esc = *self.b.get(self.i).ok_or("unterminated escape")?;
            self.i += 1;
            match esc {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000C}'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'u' => {
                    let hex = std::str::from_utf8(
                        self.b
                            .get(self.i..self.i + 4)
                            .ok_or("truncated \\u escape")?,
                    )
                    .map_err(|_| "invalid \\u escape")?;
                    self.i += 4;
                    let code = u16::from_str_radix(hex, 16).map_err(|_| "bad \\u hex")?;
                    if (0xD800..=0xDBFF).contains(&code) {
                        self.expect_bytes(b"\\u")?;
                        let hex2 = std::str::from_utf8(
                            self.b
                                .get(self.i..self.i + 4)
                                .ok_or("truncated surrogate")?,
                        )
                        .map_err(|_| "invalid surrogate")?;
                        self.i += 4;
                        let low = u16::from_str_radix(hex2, 16).map_err(|_| "bad low surrogate")?;
                        let combined = 0x10000
                            + (((u32::from(code) - 0xD800) << 10) | (u32::from(low) - 0xDC00));
                        let ch = char::from_u32(combined).ok_or("invalid unicode scalar")?;
                        out.push(ch);
                    } else {
                        let ch = char::from_u32(u32::from(code)).ok_or("invalid unicode scalar")?;
                        out.push(ch);
                    }
                }
                other => return Err(format!("bad escape 0x{other:02x}")),
            }
        }
        Err("unterminated string".to_string())
    }

    fn num(&mut self) -> Result<Val, String> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-'))
        {
            self.i += 1;
        }
        let s = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| "bad number")?;
        let n: f64 = s.parse().map_err(|_| format!("bad number {s}"))?;
        Ok(Val::Num(n))
    }

    fn arr(&mut self) -> Result<Val, String> {
        self.i += 1;
        let mut out = Vec::new();
        self.ws();
        if self.peek() == Some(b']') {
            self.i += 1;
            return Ok(Val::Arr(out));
        }
        loop {
            out.push(self.val()?);
            self.ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b']') => {
                    self.i += 1;
                    return Ok(Val::Arr(out));
                }
                _ => return Err(format!("expected ',' or ']' at {}", self.i)),
            }
        }
    }

    fn obj(&mut self) -> Result<Val, String> {
        self.i += 1;
        let mut map = BTreeMap::new();
        self.ws();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(Val::Obj(map));
        }
        loop {
            self.ws();
            let k = self.str_lit()?;
            self.ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' at {}", self.i));
            }
            self.i += 1;
            let v = self.val()?;
            map.insert(k, v);
            self.ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Val::Obj(map));
                }
                _ => return Err(format!("expected ',' or '}}' at {}", self.i)),
            }
        }
    }
}

pub fn parse(src: &str) -> Result<Val, String> {
    let mut p = Parser {
        b: src.as_bytes(),
        i: 0,
    };
    let v = p.val()?;
    p.ws();
    if p.i != p.b.len() {
        return Err(format!("trailing bytes at {}", p.i));
    }
    Ok(v)
}
