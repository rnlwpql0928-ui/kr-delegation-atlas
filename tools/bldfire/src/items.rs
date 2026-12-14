//! Splitting an annex text into numbered items (levels 1 to 6, plus 비고).
//!
//! Markers are accepted only when they continue the open numbering: the next
//! sibling of an open item at the same level, or the first child of the
//! deepest open item one level up. Everything else is continuation text.

use crate::json::obj;
use crate::text::{collapse_ws, Stripped};

/// Korean item letters in order (가 = 1).
pub const LETTERS: [char; 28] = [
    '가', '나', '다', '라', '마', '바', '사', '아', '자', '차', '카', '타', '파', '하', '거', '너',
    '더', '러', '머', '버', '서', '어', '저', '처', '커', '터', '퍼', '허',
];

pub fn letter_index(c: char) -> Option<u8> {
    LETTERS
        .iter()
        .position(|&x| x == c)
        .and_then(|p| u8::try_from(p).ok())
}

/// Number of an item inside its level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ordinal {
    /// `N` or the branch `N의M` (branch 0 = none).
    Num { main: u32, branch: u32 },
    /// Index into `LETTERS`.
    Letter(u8),
}

impl Ordinal {
    pub fn num(main: u32) -> Self {
        Ordinal::Num { main, branch: 0 }
    }

    pub fn is_first(self) -> bool {
        matches!(
            self,
            Ordinal::Num { main: 1, branch: 0 } | Ordinal::Letter(0)
        )
    }

    /// True when `self` may directly follow `prev` as a sibling.
    pub fn follows(self, prev: Ordinal) -> bool {
        match (prev, self) {
            (Ordinal::Num { main: a, branch: b }, Ordinal::Num { main: c, branch: d }) => {
                let next_branch = if b == 0 { 2 } else { b + 1 };
                (c == a + 1 && d == 0) || (c == a && d == next_branch)
            }
            (Ordinal::Letter(a), Ordinal::Letter(b)) => u16::from(b) == u16::from(a) + 1,
            _ => false,
        }
    }

    /// Sort key: (main, branch) or (letter index + 1, 0).
    pub fn key(self) -> (u32, u32) {
        match self {
            Ordinal::Num { main, branch } => (main, branch),
            Ordinal::Letter(k) => (u32::from(k) + 1, 0),
        }
    }

    pub fn is_branch(self) -> bool {
        matches!(self, Ordinal::Num { branch, .. } if branch > 0)
    }

    /// Numeric cell segment per spec/ids.md §5 (가 = 1, `27의2` = `27_2`).
    pub fn cell(self) -> String {
        match self {
            Ordinal::Num { main, branch: 0 } => main.to_string(),
            Ordinal::Num { main, branch } => format!("{main}_{branch}"),
            Ordinal::Letter(k) => (u32::from(k) + 1).to_string(),
        }
    }
}

/// Human label of one path segment.
pub fn label(level: u8, ord: Ordinal) -> String {
    let core = match ord {
        Ordinal::Num { main, branch: 0 } => main.to_string(),
        Ordinal::Num { main, branch } => format!("{main}의{branch}"),
        Ordinal::Letter(k) => LETTERS
            .get(usize::from(k))
            .map(|c| c.to_string())
            .unwrap_or_default(),
    };
    match level {
        1 | 2 => core,
        3 | 4 => format!("{core})"),
        _ => format!("({core})"),
    }
}

/// Append a segment label to a path (`.` after level 1 and 2 segments).
pub fn join_path(base: &str, base_level: u8, label: &str) -> String {
    if base.is_empty() {
        label.to_string()
    } else if base_level <= 2 {
        format!("{base}.{label}")
    } else {
        format!("{base}{label}")
    }
}

/// A marker found at the start of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marker {
    pub level: u8,
    pub ord: Ordinal,
    /// Marker length in chars (it contains no whitespace).
    pub len: usize,
}

/// 1 to 3 ASCII digits, value >= 1, not followed by a fourth digit.
fn read_num(cs: &[char], i: usize) -> Option<(u32, usize)> {
    let mut j = i;
    let mut v: u32 = 0;
    while let Some(d) = cs
        .get(j)
        .filter(|c| c.is_ascii_digit())
        .and_then(|c| c.to_digit(10))
    {
        v = v * 10 + d;
        j += 1;
        if j - i > 3 {
            return None;
        }
    }
    if j == i || v == 0 {
        None
    } else {
        Some((v, j))
    }
}

/// Parse a candidate marker. It must be followed by whitespace and more text
/// on the same line, which rejects wraps such as `1)에 해당하지` or a lone `다.`.
pub fn parse_marker(line: &str) -> Option<Marker> {
    let cs: Vec<char> = line.trim_start().chars().collect();
    let first = *cs.first()?;
    let (level, ord, len) = if first == '(' {
        if let Some((n, j)) = read_num(&cs, 1) {
            if cs.get(j) != Some(&')') {
                return None;
            }
            (5, Ordinal::num(n), j + 1)
        } else {
            let k = letter_index(*cs.get(1)?)?;
            if cs.get(2) != Some(&')') {
                return None;
            }
            (6, Ordinal::Letter(k), 3)
        }
    } else if let Some((n, j)) = read_num(&cs, 0) {
        match cs.get(j) {
            Some('.') => (1, Ordinal::num(n), j + 1),
            Some(')') => (3, Ordinal::num(n), j + 1),
            Some('의') => {
                let (m, k) = read_num(&cs, j + 1)?;
                if cs.get(k) != Some(&'.') {
                    return None;
                }
                (1, Ordinal::Num { main: n, branch: m }, k + 1)
            }
            _ => return None,
        }
    } else {
        let k = letter_index(first)?;
        match cs.get(1) {
            Some('.') => (2, Ordinal::Letter(k), 2),
            Some(')') => (4, Ordinal::Letter(k), 2),
            _ => return None,
        }
    };
    if !cs.get(len).is_some_and(|c| c.is_whitespace()) {
        return None;
    }
    if cs[len..].iter().all(|c| c.is_whitespace()) {
        return None;
    }
    Some(Marker { level, ord, len })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Header,
    Main,
    Notes,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub path: String,
    /// Numeric cell; None for the header, the 비고 heading and 비고 items.
    pub cell: Option<String>,
    /// 0 for the header and the 비고 heading.
    pub level: u8,
    pub ord: Option<Ordinal>,
    pub line_start: usize,
    pub line_end: usize,
    pub parent: Option<usize>,
    pub section: Section,
    /// Chars of the marker at the start of the item's first line.
    pub marker_len: usize,
}

impl Item {
    pub fn is_empty(&self) -> bool {
        self.line_end < self.line_start
    }

    /// Own text including the marker.
    pub fn own(&self, lines: &[String]) -> Stripped {
        Stripped::of_lines(lines, self.line_start, self.line_end, 0)
    }

    /// Own text after the marker.
    pub fn body(&self, lines: &[String]) -> Stripped {
        Stripped::of_lines(lines, self.line_start, self.line_end, self.marker_len)
    }
}

fn close_last(items: &mut [Item], next_line: usize, lines: &[String]) {
    let Some(last) = items.last_mut() else {
        return;
    };
    let mut end = next_line.saturating_sub(1);
    while end > last.line_start && lines.get(end - 1).is_some_and(|l| l.trim().is_empty()) {
        end -= 1;
    }
    last.line_end = if end >= last.line_start {
        end
    } else {
        last.line_start.saturating_sub(1)
    };
}

fn accepts(items: &[Item], stack: &[usize], m: Marker) -> bool {
    let deepest = stack
        .last()
        .and_then(|&i| items.get(i))
        .map_or(0, |it| it.level);
    let sibling = stack
        .iter()
        .filter_map(|&i| items.get(i))
        .any(|it| it.level == m.level && it.ord.is_some_and(|p| m.ord.follows(p)));
    sibling || (m.level == deepest + 1 && m.ord.is_first())
}

/// Split lines into items. Index 0 is always the header (possibly empty).
pub fn parse_items(lines: &[String]) -> Vec<Item> {
    let mut items = vec![Item {
        path: String::new(),
        cell: None,
        level: 0,
        ord: None,
        line_start: 1,
        line_end: 0,
        parent: None,
        section: Section::Header,
        marker_len: 0,
    }];
    let mut stack: Vec<usize> = Vec::new();
    let mut section = Section::Main;
    for (idx, line) in lines.iter().enumerate() {
        let ln = idx + 1;
        if line.trim() == "비고" {
            close_last(&mut items, ln, lines);
            items.push(Item {
                path: "비고".to_string(),
                cell: None,
                level: 0,
                ord: None,
                line_start: ln,
                line_end: ln,
                parent: None,
                section: Section::Notes,
                marker_len: 2,
            });
            stack.clear();
            section = Section::Notes;
            continue;
        }
        let Some(m) = parse_marker(line) else {
            continue;
        };
        if !accepts(&items, &stack, m) {
            continue;
        }
        close_last(&mut items, ln, lines);
        while let Some(&top) = stack.last() {
            if items.get(top).is_some_and(|it| it.level >= m.level) {
                stack.pop();
            } else {
                break;
            }
        }
        let parent = stack.last().copied();
        let lab = label(m.level, m.ord);
        let (path, cell) = match parent.and_then(|p| items.get(p)) {
            Some(p) => (
                join_path(&p.path, p.level, &lab),
                p.cell.as_ref().map(|c| format!("{c}.{}", m.ord.cell())),
            ),
            None if section == Section::Notes => (join_path("비고", 0, &lab), None),
            None => (lab, Some(m.ord.cell())),
        };
        items.push(Item {
            path,
            cell,
            level: m.level,
            ord: Some(m.ord),
            line_start: ln,
            line_end: ln,
            parent,
            section,
            marker_len: m.len,
        });
        stack.push(items.len() - 1);
    }
    close_last(&mut items, lines.len() + 1, lines);
    items
}

/// Self or nearest ancestor at `level`.
pub fn ancestor_at(items: &[Item], idx: usize, level: u8) -> Option<usize> {
    let mut cur = Some(idx);
    while let Some(i) = cur {
        let it = items.get(i)?;
        if it.level == level {
            return Some(i);
        }
        if it.level < level {
            return None;
        }
        cur = it.parent;
    }
    None
}

/// Parent chain, nearest first.
pub fn ancestors(items: &[Item], idx: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut cur = items.get(idx).and_then(|it| it.parent);
    while let Some(i) = cur {
        out.push(i);
        cur = items.get(i).and_then(|it| it.parent);
    }
    out
}

/// Numbered children of `parent` (None = section root) at `level`.
pub fn children(items: &[Item], parent: Option<usize>, level: u8, section: Section) -> Vec<usize> {
    items
        .iter()
        .enumerate()
        .filter(|(_, it)| {
            it.parent == parent && it.level == level && it.section == section && it.ord.is_some()
        })
        .map(|(i, _)| i)
        .collect()
}

/// JSONL for `bfscan items`.
pub fn render_items(lines: &[String], items: &[Item]) -> String {
    let mut out = String::new();
    for it in items.iter().filter(|it| !it.is_empty()) {
        let raw: Vec<&str> = (it.line_start..=it.line_end)
            .filter_map(|ln| lines.get(ln - 1).map(String::as_str))
            .collect();
        let joined = raw.join(" ");
        let nows: String = joined.chars().filter(|c| !c.is_whitespace()).collect();
        let line = obj()
            .s("path", &it.path)
            .os("cell", it.cell.as_deref())
            .n("level", usize::from(it.level))
            .n("line_start", it.line_start)
            .n("line_end", it.line_end)
            .s("text", &collapse_ws(&joined))
            .s("nows", &nows)
            .end();
        out.push_str(&line);
        out.push('\n');
    }
    out
}
