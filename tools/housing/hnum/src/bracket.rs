//! 수 조건 묶음(A) 찾기와 검사. 검사 함수는 `lean/housing/Housing/Core/Bracket.lean`을 그대로 옮긴 거울이다.

use crate::doc::{is_border, item_label, table_cells, Doc, Line, LineKind};
use crate::num::{parse_lead, Bound, Cmp, Lead};

/// Lean `Cond`와 같은 꼴: 원문 비교말과 (배율을 곱한) 수, 적힌 순서대로.
pub type Cond = Vec<(Cmp, u64)>;

/// 묶음의 한 칸(호·목·표 칸 하나).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub line: usize,
    pub raw: String,
    pub cell: String,
    pub bounds: Vec<Bound>,
}

/// 묶음이 나온 자리.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Item1,
    Item2,
    Table(usize),
}

impl Origin {
    pub fn label(self) -> String {
        match self {
            Origin::Item1 => "호".to_string(),
            Origin::Item2 => "목".to_string(),
            Origin::Table(c) => format!("표 {}열", c + 1),
        }
    }
}

/// 이웃한 칸들이 모두 같은 단위의 수 조건으로 시작하는 묶음.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub rel: String,
    pub title: String,
    pub node_id: String,
    pub article: Option<String>,
    pub para: u32,
    pub origin: Origin,
    pub unit: &'static str,
    pub rows: Vec<Row>,
    pub bad: Option<String>,
}

fn close(run: &mut Option<Group>, out: &mut Vec<Group>) {
    if let Some(g) = run.take() {
        if g.rows.len() >= 2 {
            out.push(g);
        }
    }
}

fn close_all(runs: &mut [Option<Group>], out: &mut Vec<Group>) {
    for r in runs.iter_mut() {
        close(r, out);
    }
}

fn feed(
    run: &mut Option<Group>,
    out: &mut Vec<Group>,
    doc: &Doc,
    line: &Line,
    cell: &str,
    origin: Origin,
) {
    let (unit, bounds, bad) = match parse_lead(cell) {
        Lead::No => {
            close(run, out);
            return;
        }
        Lead::Cond(b) => {
            let Some(unit) = b.first().map(|f| f.unit) else {
                close(run, out);
                return;
            };
            (unit, b, None)
        }
        Lead::Bad { unit, why } => (unit, Vec::new(), Some(why)),
    };
    let same = matches!(run, Some(g) if g.unit == unit);
    if !same {
        close(run, out);
        *run = Some(Group {
            rel: doc.rel.clone(),
            title: doc.title.clone(),
            node_id: doc.node_id(line),
            article: line.article.clone(),
            para: line.para,
            origin,
            unit,
            rows: Vec::new(),
            bad: None,
        });
    }
    if let Some(g) = run.as_mut() {
        g.rows.push(Row {
            line: line.no,
            raw: line.text.clone(),
            cell: cell.trim().to_string(),
            bounds,
        });
        if g.bad.is_none() {
            g.bad = bad;
        }
    }
}

/// 상자 표의 논리 행 하나(줄바꿈된 칸은 이어 붙인다).
struct TableRow {
    line: Line,
    cells: Vec<String>,
    last: usize,
}

fn flush_row(
    pending: &mut Option<TableRow>,
    cols: &mut Vec<Option<Group>>,
    out: &mut Vec<Group>,
    doc: &Doc,
) {
    let Some(p) = pending.take() else {
        return;
    };
    if cols.len() < p.cells.len() {
        cols.resize_with(p.cells.len(), || None);
    }
    for (c, cell) in p.cells.iter().enumerate() {
        if cell.is_empty() {
            continue;
        }
        if let Some(slot) = cols.get_mut(c) {
            feed(slot, out, doc, &p.line, cell, Origin::Table(c));
        }
    }
}

/// 문서 한 벌에서 묶음을 모두 찾는다(본칙만, 첫 칸 줄 순서).
/// 같은 항의 이웃한 호, 같은 호 아래 이웃한 목, 표의 한 열을 따로 본다. 수 조건이 아닌 칸이 끼면 끊긴다.
pub fn find_groups(doc: &Doc) -> Vec<Group> {
    let mut out = Vec::new();
    let mut r1: Option<Group> = None;
    let mut r2: Option<Group> = None;
    let mut cols: Vec<Option<Group>> = Vec::new();
    let mut pending: Option<TableRow> = None;
    for line in &doc.lines {
        if line.kind != LineKind::Table {
            flush_row(&mut pending, &mut cols, &mut out, doc);
        }
        match &line.kind {
            LineKind::Heading | LineKind::Para => {
                close(&mut r1, &mut out);
                close(&mut r2, &mut out);
                close_all(&mut cols, &mut out);
            }
            LineKind::Item1(_) => {
                close(&mut r2, &mut out);
                close_all(&mut cols, &mut out);
                let content = item_label(&line.text).map(|(_, _, c)| c).unwrap_or("");
                feed(&mut r1, &mut out, doc, line, content, Origin::Item1);
            }
            LineKind::Item2(_) => {
                close_all(&mut cols, &mut out);
                let content = item_label(&line.text).map(|(_, _, c)| c).unwrap_or("");
                feed(&mut r2, &mut out, doc, line, content, Origin::Item2);
            }
            LineKind::Table => {
                let cells = table_cells(&line.text);
                let boxed = line.text.contains('│') || line.text.contains('┃');
                let content = !is_border(&line.text) && cells.iter().any(|c| !c.trim().is_empty());
                if !content {
                    flush_row(&mut pending, &mut cols, &mut out, doc);
                    continue;
                }
                let partial = cells.iter().any(|c| c.trim().is_empty());
                let follows = pending.as_ref().is_some_and(|p| {
                    boxed && p.last + 1 == line.no && p.cells.len() == cells.len()
                });
                if follows && partial {
                    // 상자 표에서 테두리 없이 바로 이어지고 빈 칸이 있는 줄은 앞 줄 칸의 줄바꿈이다.
                    if let Some(p) = pending.as_mut() {
                        for (slot, piece) in p.cells.iter_mut().zip(cells.iter()) {
                            let t = piece.trim();
                            if !t.is_empty() {
                                if !slot.is_empty() {
                                    slot.push(' ');
                                }
                                slot.push_str(t);
                            }
                        }
                        p.line.text.push('\n');
                        p.line.text.push_str(&line.text);
                        p.last = line.no;
                    }
                } else {
                    flush_row(&mut pending, &mut cols, &mut out, doc);
                    pending = Some(TableRow {
                        line: line.clone(),
                        cells: cells.iter().map(|c| c.trim().to_string()).collect(),
                        last: line.no,
                    });
                }
            }
            LineKind::Blank => {}
            LineKind::Other => close_all(&mut cols, &mut out),
        }
    }
    flush_row(&mut pending, &mut cols, &mut out, doc);
    close(&mut r1, &mut out);
    close(&mut r2, &mut out);
    close_all(&mut cols, &mut out);
    out.sort_by_key(|g| g.rows.first().map(|r| r.line).unwrap_or(0));
    out
}

/// Lean `Ival`: 반열린 구간 `[lo, hi)`(`hi = None`은 위가 열림).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ival {
    pub lo: u64,
    pub hi: Option<u64>,
}

/// Lean `Cmp.toIval`.
pub fn cmp_ival(c: Cmp, t: u64) -> Ival {
    match c {
        Cmp::Ge => Ival { lo: t, hi: None },
        Cmp::Gt => Ival {
            lo: t.saturating_add(1),
            hi: None,
        },
        Cmp::Le => Ival {
            lo: 0,
            hi: Some(t.saturating_add(1)),
        },
        Cmp::Lt => Ival { lo: 0, hi: Some(t) },
    }
}

fn min_hi(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (None, b) => b,
        (Some(a), None) => Some(a),
        (Some(a), Some(b)) => Some(a.min(b)),
    }
}

/// Lean `Ival.inter`.
pub fn inter(i: Ival, j: Ival) -> Ival {
    Ival {
        lo: i.lo.max(j.lo),
        hi: min_hi(i.hi, j.hi),
    }
}

/// Lean `Cond.toIval`.
pub fn cond_ival(c: &[(Cmp, u64)]) -> Ival {
    match c.split_first() {
        None => Ival { lo: 0, hi: None },
        Some((&(k, t), rest)) => inter(cmp_ival(k, t), cond_ival(rest)),
    }
}

/// Lean `chainFrom`(순서를 본다).
pub fn chain_from(s: u64, l: &[Ival]) -> bool {
    match l {
        [] => false,
        [i] => i.lo == s && i.hi.is_none(),
        [i, j, ..] => i.lo == s && i.hi == Some(j.lo) && s < j.lo && chain_from(j.lo, &l[1..]),
    }
}

/// Lean `Cond.tilesFrom`.
pub fn tiles_from(s: u64, rows: &[Cond]) -> bool {
    let iv: Vec<Ival> = rows.iter().map(|r| cond_ival(r)).collect();
    chain_from(s, &iv)
}

/// Lean `Cond.holds`.
pub fn holds(c: &[(Cmp, u64)], x: u64) -> bool {
    c.iter().all(|&(k, t)| k.holds(t, x))
}

/// Lean `Cond.hits`.
pub fn hits(rows: &[Cond], x: u64) -> usize {
    rows.iter().filter(|r| holds(r, x)).count()
}

/// 묶음 검사 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Tiles,
    Gap(u64),
    Overlap(u64, usize),
    Cumulative(u64, usize),
    NotTiles,
    Unparsed(String),
}

impl Status {
    pub fn name(&self) -> &'static str {
        match self {
            Status::Tiles => "tiles",
            Status::Gap(_) => "gap",
            Status::Overlap(..) => "overlap",
            Status::Cumulative(..) => "cumulative",
            Status::NotTiles => "not_tiles",
            Status::Unparsed(_) => "unparsed",
        }
    }

    /// 불일치 후보로 낼 상태(누적 목록의 겹침은 설계로 보아 빼고, 못 읽은 묶음도 뺀다).
    pub fn is_candidate(&self) -> bool {
        matches!(
            self,
            Status::Gap(_) | Status::Overlap(..) | Status::NotTiles
        )
    }

    pub fn at(&self) -> Option<u64> {
        match self {
            Status::Gap(x) | Status::Overlap(x, _) | Status::Cumulative(x, _) => Some(*x),
            _ => None,
        }
    }

    pub fn hit_count(&self) -> Option<usize> {
        match self {
            Status::Gap(_) => Some(0),
            Status::Overlap(_, h) | Status::Cumulative(_, h) => Some(*h),
            _ => None,
        }
    }
}

/// 묶음 하나의 검사.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Analysis {
    pub scale_exp: u32,
    /// 원문 순서의 칸.
    pub text_rows: Vec<Cond>,
    /// Lean `def`에 넣는 칸(구간 아래 끝 순 + 덧붙인 칸).
    pub rows: Vec<Cond>,
    /// `rows`의 각 칸이 원문 몇 번째 칸인지(0부터).
    pub order: Vec<usize>,
    pub sentinel: Option<u64>,
    pub s: u64,
    pub status: Status,
}

fn unparsed(why: &str) -> Analysis {
    Analysis {
        scale_exp: 0,
        text_rows: Vec::new(),
        rows: Vec::new(),
        order: Vec::new(),
        sentinel: None,
        s: 0,
        status: Status::Unparsed(why.to_string()),
    }
}

/// 묶음을 검사한다. 소수가 있으면 묶음 전체에 10^d를 곱한다.
pub fn analyze(g: &Group) -> Analysis {
    if let Some(why) = &g.bad {
        return unparsed(why);
    }
    let scale_exp = g
        .rows
        .iter()
        .flat_map(|r| r.bounds.iter())
        .map(|b| b.value.d)
        .max()
        .unwrap_or(0);
    let mut text_rows = Vec::new();
    for r in &g.rows {
        let mut c = Vec::new();
        for b in &r.bounds {
            match b.value.scaled(scale_exp) {
                Some(v) => c.push((b.cmp, v)),
                None => return unparsed("배율을 곱하면 수가 넘친다"),
            }
        }
        if c.is_empty() {
            return unparsed("조건 없는 칸");
        }
        text_rows.push(c);
    }
    analyze_rows(text_rows, scale_exp)
}

/// 칸 목록(원문 순서)을 검사한다.
/// s = 가장 작은 아래 끝. 모든 칸의 위가 막혀 있으면 가장 큰 위 끝 e에서 「그 밖」 칸 `[(ge, e)]`을 덧붙인다.
/// `def` 칸은 구간 아래 끝 순으로 늘어놓는다(Lean `chainFrom`이 순서를 보기 때문).
pub fn analyze_rows(text_rows: Vec<Cond>, scale_exp: u32) -> Analysis {
    let ivals: Vec<Ival> = text_rows.iter().map(|r| cond_ival(r)).collect();
    let s = ivals.iter().map(|i| i.lo).min().unwrap_or(0);
    let cumulative = text_rows
        .iter()
        .all(|r| matches!(r.as_slice(), [(Cmp::Ge, _)]));
    let sentinel = if ivals.iter().all(|i| i.hi.is_some()) {
        ivals.iter().filter_map(|i| i.hi).max()
    } else {
        None
    };
    let mut order: Vec<usize> = (0..text_rows.len()).collect();
    order.sort_by_key(|&k| {
        ivals
            .get(k)
            .map(|i| (i.lo, i.hi.unwrap_or(u64::MAX)))
            .unwrap_or((u64::MAX, u64::MAX))
    });
    let mut rows: Vec<Cond> = order
        .iter()
        .filter_map(|&k| text_rows.get(k).cloned())
        .collect();
    if let Some(e) = sentinel {
        rows.push(vec![(Cmp::Ge, e)]);
    }
    let mut pts = vec![s];
    for r in &rows {
        let i = cond_ival(r);
        pts.push(i.lo);
        if let Some(h) = i.hi {
            pts.push(h);
        }
    }
    pts.retain(|&p| p >= s);
    pts.sort_unstable();
    pts.dedup();
    let defect = pts
        .iter()
        .map(|&x| (x, hits(&rows, x)))
        .find(|&(_, h)| h != 1);
    let status = match defect {
        Some((x, 0)) => Status::Gap(x),
        Some((x, h)) if cumulative => Status::Cumulative(x, h),
        Some((x, h)) => Status::Overlap(x, h),
        None if tiles_from(s, &rows) => Status::Tiles,
        None => Status::NotTiles,
    };
    Analysis {
        scale_exp,
        text_rows,
        rows,
        order,
        sentinel,
        s,
        status,
    }
}
