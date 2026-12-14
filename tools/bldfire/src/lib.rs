//! bfscan: deterministic reader of Korean statute annex texts.
//!
//! The library is pure: functions take text and return data or JSONL strings.
//! File reading lives in `cli` behind the `TextSource` trait.

#![forbid(unsafe_code)]

pub mod cites;
pub mod cli;
pub mod dates;
pub mod items;
pub mod names;
pub mod organs;
pub mod quotes;
pub mod scan;

/// Hand-written JSON output and a small string-array reader.
pub mod json {
    /// Quote and escape one JSON string.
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
                    out.push_str(&format!("\\u{:04x}", u32::from(c)));
                }
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    /// JSON array of strings.
    pub fn str_array(v: &[String]) -> String {
        let parts: Vec<String> = v.iter().map(|x| esc(x)).collect();
        format!("[{}]", parts.join(","))
    }

    /// Builder for one flat JSON object.
    pub struct Obj {
        buf: String,
    }

    /// Start an object.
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
        pub fn os(mut self, k: &str, v: Option<&str>) -> Self {
            self.key(k);
            match v {
                Some(v) => self.buf.push_str(&esc(v)),
                None => self.buf.push_str("null"),
            }
            self
        }
        pub fn n(mut self, k: &str, v: usize) -> Self {
            self.key(k);
            self.buf.push_str(&v.to_string());
            self
        }
        pub fn on(mut self, k: &str, v: Option<usize>) -> Self {
            self.key(k);
            match v {
                Some(v) => self.buf.push_str(&v.to_string()),
                None => self.buf.push_str("null"),
            }
            self
        }
        pub fn b(mut self, k: &str, v: bool) -> Self {
            self.key(k);
            self.buf.push_str(if v { "true" } else { "false" });
            self
        }
        pub fn arr(mut self, k: &str, v: &[String]) -> Self {
            self.key(k);
            self.buf.push_str(&str_array(v));
            self
        }
        /// Insert already-encoded JSON.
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

    /// Parse a JSON array whose elements are all strings.
    pub fn parse_string_array(src: &str) -> Result<Vec<String>, String> {
        let cs: Vec<char> = src.chars().collect();
        let mut p = Reader { cs: &cs, i: 0 };
        p.ws();
        p.expect('[')?;
        let mut out = Vec::new();
        p.ws();
        if p.peek() == Some(']') {
            p.i += 1;
        } else {
            loop {
                p.ws();
                out.push(p.string()?);
                p.ws();
                match p.next() {
                    Some(',') => continue,
                    Some(']') => break,
                    _ => return Err(format!("expected ',' or ']' at char {}", p.i)),
                }
            }
        }
        p.ws();
        if p.i != cs.len() {
            return Err(format!("trailing data at char {}", p.i));
        }
        Ok(out)
    }

    struct Reader<'a> {
        cs: &'a [char],
        i: usize,
    }

    impl Reader<'_> {
        fn peek(&self) -> Option<char> {
            self.cs.get(self.i).copied()
        }
        fn next(&mut self) -> Option<char> {
            let c = self.peek();
            if c.is_some() {
                self.i += 1;
            }
            c
        }
        fn ws(&mut self) {
            while self
                .peek()
                .is_some_and(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
            {
                self.i += 1;
            }
        }
        fn expect(&mut self, c: char) -> Result<(), String> {
            if self.next() == Some(c) {
                Ok(())
            } else {
                Err(format!("expected '{c}' at char {}", self.i))
            }
        }
        fn hex4(&mut self) -> Result<u32, String> {
            let mut v = 0u32;
            for _ in 0..4 {
                let d = self
                    .next()
                    .and_then(|c| c.to_digit(16))
                    .ok_or_else(|| format!("bad \\u escape at char {}", self.i))?;
                v = v * 16 + d;
            }
            Ok(v)
        }
        fn string(&mut self) -> Result<String, String> {
            self.expect('"')?;
            let mut s = String::new();
            loop {
                let c = self
                    .next()
                    .ok_or_else(|| "unterminated string".to_string())?;
                match c {
                    '"' => return Ok(s),
                    '\\' => {
                        let e = self
                            .next()
                            .ok_or_else(|| "unterminated escape".to_string())?;
                        match e {
                            '"' => s.push('"'),
                            '\\' => s.push('\\'),
                            '/' => s.push('/'),
                            'b' => s.push('\u{8}'),
                            'f' => s.push('\u{c}'),
                            'n' => s.push('\n'),
                            'r' => s.push('\r'),
                            't' => s.push('\t'),
                            'u' => {
                                let hi = self.hex4()?;
                                let code = if (0xD800..0xDC00).contains(&hi) {
                                    self.expect('\\')?;
                                    self.expect('u')?;
                                    let lo = self.hex4()?;
                                    if !(0xDC00..0xE000).contains(&lo) {
                                        return Err("bad surrogate pair".to_string());
                                    }
                                    0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)
                                } else {
                                    hi
                                };
                                s.push(
                                    char::from_u32(code)
                                        .ok_or_else(|| "bad code point".to_string())?,
                                );
                            }
                            other => return Err(format!("bad escape \\{other}")),
                        }
                    }
                    c if u32::from(c) < 0x20 => {
                        return Err("raw control character in string".to_string())
                    }
                    c => s.push(c),
                }
            }
        }
    }
}

/// Lines and whitespace-stripped views with a char-to-line map.
pub mod text {
    /// Split into lines (handles CRLF and a leading BOM).
    pub fn split_lines(src: &str) -> Vec<String> {
        let s = src.strip_prefix('\u{feff}').unwrap_or(src);
        s.lines().map(str::to_string).collect()
    }

    /// Collapse whitespace runs to one space and trim.
    pub fn collapse_ws(s: &str) -> String {
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Remove all whitespace.
    pub fn strip_ws(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// True when `pat` occurs in `cs` starting at `i`.
    pub fn at(cs: &[char], i: usize, pat: &str) -> bool {
        pat.chars()
            .enumerate()
            .all(|(n, p)| cs.get(i + n) == Some(&p))
    }

    /// Find `needle` in `hay`, both as chars.
    pub fn find_chars(hay: &[char], needle: &[char]) -> Option<usize> {
        if needle.is_empty() || needle.len() > hay.len() {
            return None;
        }
        hay.windows(needle.len()).position(|w| w == needle)
    }

    /// Whitespace-free text of a line range with per-char line numbers.
    #[derive(Debug, Clone, Default)]
    pub struct Stripped {
        pub chars: Vec<char>,
        /// 1-based source line of each char.
        pub lines: Vec<usize>,
        /// The source had whitespace or a line break right before this char.
        pub ws_before: Vec<bool>,
    }

    impl Stripped {
        /// Lines `first..=last` (1-based); the first `skip` non-space chars are dropped.
        pub fn of_lines(lines: &[String], first: usize, last: usize, skip: usize) -> Stripped {
            let mut out = Stripped::default();
            let mut pending = true;
            let mut skipped = 0usize;
            for ln in first.max(1)..=last {
                let Some(line) = lines.get(ln - 1) else {
                    break;
                };
                for c in line.chars() {
                    if c.is_whitespace() {
                        pending = true;
                        continue;
                    }
                    if skipped < skip {
                        skipped += 1;
                        continue;
                    }
                    out.chars.push(c);
                    out.lines.push(ln);
                    out.ws_before.push(pending);
                    pending = false;
                }
                pending = true;
            }
            out
        }

        pub fn text(&self) -> String {
            self.chars.iter().collect()
        }

        pub fn slice(&self, a: usize, b: usize) -> String {
            let b = b.min(self.chars.len());
            if a >= b {
                return String::new();
            }
            self.chars[a..b].iter().collect()
        }

        pub fn line(&self, i: usize) -> usize {
            self.lines.get(i).copied().unwrap_or(0)
        }

        pub fn ws_at(&self, i: usize) -> bool {
            self.ws_before.get(i).copied().unwrap_or(true)
        }
    }
}
