//! Swiss Modernism × S-1 prospectus plates (Round 2).
//!
//! Every function here is pure: counts in, SVG text out. Geometry is exposed
//! separately (`bar_len`, `honesty_geometry`) so the proportions can be tested
//! without parsing SVG. Each plate is drawn twice — a 1120-unit desktop
//! variant (`s1-svg--wide`) and a 360-unit phone variant (`s1-svg--narrow`) —
//! and CSS shows exactly one, so phone text stays at its drawn size instead of
//! being scaled down to ~4px.

use std::fmt;

use crate::html::escape_html;
use crate::model::{format_usize, CandidateRecord, LeanModuleInfo, Method};

const INK: &str = "#14161A";
const INK_3: &str = "#5D6470";
const PLATE_BG: &str = "#F8F7F3";
const HAIRLINE: &str = "#DAD7CE";
const TRACK: &str = "#E9E7E0";
const PILL: &str = "#26282C";
const NAVY: &str = "#1A3D6B";
const STEEL: &str = "#3B71A8";

/// Smallest drawn length for a non-zero count, so "1" never disappears.
const MIN_VISIBLE_BAR: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlateWidth {
    Wide,
    Narrow,
}

impl PlateWidth {
    pub fn units(self) -> f64 {
        match self {
            PlateWidth::Wide => 1120.0,
            PlateWidth::Narrow => 360.0,
        }
    }

    pub fn class(self) -> &'static str {
        match self {
            PlateWidth::Wide => "s1-svg s1-svg--wide",
            PlateWidth::Narrow => "s1-svg s1-svg--narrow",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            PlateWidth::Wide => "wide",
            PlateWidth::Narrow => "narrow",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlateError {
    NoPanels,
    RaggedRow {
        label: String,
        expected: usize,
        found: usize,
    },
}

impl fmt::Display for PlateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlateError::NoPanels => write!(f, "plate has no panels"),
            PlateError::RaggedRow {
                label,
                expected,
                found,
            } => write!(
                f,
                "plate row '{label}' has {found} values, expected {expected}"
            ),
        }
    }
}

impl std::error::Error for PlateError {}

/// Length of a bar for `value` on a scale whose maximum `max` spans `full`.
pub fn bar_len(value: usize, max: usize, full: f64) -> f64 {
    if value == 0 || max == 0 || full <= 0.0 {
        return 0.0;
    }
    let v = value.min(max) as f64;
    (full * v / max as f64).max(MIN_VISIBLE_BAR).min(full)
}

fn fmt_px(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if (r - r.trunc()).abs() < f64::EPSILON {
        format!("{}", r as i64)
    } else {
        format!("{r:.1}")
    }
}

// ---------------------------------------------------------------- Lean libraries

/// The seven Lean libraries in the order the atlas presents them.
const LEAN_LIBRARIES: [(&str, &str); 7] = [
    ("common", "LawKr"),
    ("taxcus", "TaxCus"),
    ("bldfire", "BldFire"),
    ("housing", "Housing"),
    ("local", "LawProLocal"),
    ("osh", "Osh"),
    ("envfood", "EnvFood"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanLibraryStat {
    pub library: String,
    pub package: String,
    pub modules: usize,
    pub theorems: usize,
    pub forbidden: usize,
}

/// Group modules by package; known libraries first in canonical order,
/// unknown packages after them by name. Packages without modules are omitted.
pub fn lean_library_stats(mods: &[LeanModuleInfo]) -> Vec<LeanLibraryStat> {
    let mut by_pkg: std::collections::BTreeMap<&str, LeanLibraryStat> =
        std::collections::BTreeMap::new();
    for m in mods {
        let entry = by_pkg
            .entry(m.package.as_str())
            .or_insert_with(|| LeanLibraryStat {
                library: LEAN_LIBRARIES
                    .iter()
                    .find(|(pkg, _)| *pkg == m.package)
                    .map(|(_, lib)| (*lib).to_string())
                    .unwrap_or_else(|| m.package.clone()),
                package: m.package.clone(),
                modules: 0,
                theorems: 0,
                forbidden: 0,
            });
        entry.modules += 1;
        entry.theorems += m.theorems.len();
        entry.forbidden += m.forbidden_hits;
    }
    let mut out = Vec::with_capacity(by_pkg.len());
    for (pkg, _) in LEAN_LIBRARIES {
        if let Some(s) = by_pkg.remove(pkg) {
            out.push(s);
        }
    }
    out.extend(by_pkg.into_values());
    out
}

// ---------------------------------------------------------------- horizontal bars

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HBarPanel {
    pub title: String,
    pub color: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HBarRow {
    pub label: String,
    /// Small muted qualifier drawn under the label column (desktop only).
    pub note: String,
    pub values: Vec<usize>,
}

fn panel_max(rows: &[HBarRow], p: usize) -> usize {
    rows.iter()
        .filter_map(|r| r.values.get(p).copied())
        .max()
        .unwrap_or(0)
}

/// Ref 1 small multiples turned on their side: one shared label column, one
/// panel per measure, every panel on its own 0..max scale.
pub fn hbar_panels_svg(
    plate_id: &str,
    aria: &str,
    panels: &[HBarPanel],
    rows: &[HBarRow],
    width: PlateWidth,
) -> Result<String, PlateError> {
    if panels.is_empty() {
        return Err(PlateError::NoPanels);
    }
    if let Some(r) = rows.iter().find(|r| r.values.len() != panels.len()) {
        return Err(PlateError::RaggedRow {
            label: r.label.clone(),
            expected: panels.len(),
            found: r.values.len(),
        });
    }
    let w = width.units();
    let mut body = String::with_capacity(4_096);
    let height = match width {
        PlateWidth::Wide => hbar_wide(&mut body, panels, rows, w),
        PlateWidth::Narrow => hbar_narrow(&mut body, panels, rows, w),
    };
    Ok(format!(
        "<svg class=\"{cls}\" data-plate=\"{id}\" viewBox=\"0 0 {w} {h}\" role=\"img\" aria-label=\"{aria}\">\n\
<rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"{PLATE_BG}\"/>\n{body}</svg>\n",
        cls = width.class(),
        id = escape_html(plate_id),
        w = fmt_px(w),
        h = fmt_px(height),
        aria = escape_html(aria),
    ))
}

fn hbar_wide(out: &mut String, panels: &[HBarPanel], rows: &[HBarRow], w: f64) -> f64 {
    let m = 28.0;
    let label_w = 176.0;
    let gap = 32.0;
    let value_w = 52.0;
    let n = panels.len() as f64;
    let panel_w = (w - 2.0 * m - label_w - gap * (n - 1.0)) / n;
    let bar_full = panel_w - value_w;
    let rows_top = 72.0;
    let row_h = 28.0;
    let bar_h = 12.0;
    let rows_end = rows_top + rows.len() as f64 * row_h;

    out.push_str(&format!(
        "<text class=\"pm\" x=\"{m}\" y=\"50\" font-size=\"10\" font-weight=\"600\" fill=\"{INK_3}\" letter-spacing=\"0.08em\">LIBRARY</text>\n"
    ));
    for (i, r) in rows.iter().enumerate() {
        let top = rows_top + i as f64 * row_h;
        let cy = top + row_h / 2.0;
        out.push_str(&format!(
            "<line x1=\"{m}\" y1=\"{y}\" x2=\"{x2}\" y2=\"{y}\" stroke=\"{HAIRLINE}\" stroke-width=\"1\"/>\n",
            y = fmt_px(top),
            x2 = fmt_px(w - m),
        ));
        out.push_str(&format!(
            "<text class=\"pm\" x=\"{m}\" y=\"{y}\" font-size=\"11.5\" font-weight=\"600\" fill=\"{INK}\">{}</text>\n",
            escape_html(&r.label),
            y = fmt_px(cy + 4.0),
        ));
        if !r.note.is_empty() {
            out.push_str(&format!(
                "<text class=\"pm\" x=\"{x}\" y=\"{y}\" text-anchor=\"end\" font-size=\"10\" fill=\"{INK_3}\">{}</text>\n",
                escape_html(&r.note),
                x = fmt_px(m + label_w - 16.0),
                y = fmt_px(cy + 4.0),
            ));
        }
    }

    for (p, panel) in panels.iter().enumerate() {
        let px = m + label_w + p as f64 * (panel_w + gap);
        let max = panel_max(rows, p);
        out.push_str(&format!(
            "<rect x=\"{x}\" y=\"20\" width=\"{pw}\" height=\"24\" rx=\"2\" fill=\"{PILL}\"/>\n\
<text class=\"pm\" x=\"{tx}\" y=\"36\" font-size=\"10.5\" font-weight=\"600\" fill=\"#FFFFFF\" letter-spacing=\"0.05em\">{}</text>\n\
<line x1=\"{x}\" y1=\"56\" x2=\"{x2}\" y2=\"56\" stroke=\"{PILL}\" stroke-width=\"1\"/>\n",
            escape_html(&panel.title),
            x = fmt_px(px),
            pw = fmt_px(bar_full.min(220.0)),
            tx = fmt_px(px + 10.0),
            x2 = fmt_px(px + panel_w),
        ));
        for (i, r) in rows.iter().enumerate() {
            let v = r.values.get(p).copied().unwrap_or(0);
            let by = rows_top + i as f64 * row_h + (row_h - bar_h) / 2.0;
            let len = bar_len(v, max, bar_full);
            out.push_str(&format!(
                "<rect x=\"{x}\" y=\"{y}\" width=\"{bf}\" height=\"{bar_h}\" fill=\"{TRACK}\"/>\n",
                x = fmt_px(px),
                y = fmt_px(by),
                bf = fmt_px(bar_full),
            ));
            if len > 0.0 {
                out.push_str(&format!(
                    "<rect x=\"{x}\" y=\"{y}\" width=\"{l}\" height=\"{bar_h}\" fill=\"{c}\"/>\n",
                    x = fmt_px(px),
                    y = fmt_px(by),
                    l = fmt_px(len),
                    c = panel.color,
                ));
            }
            out.push_str(&format!(
                "<text class=\"pm\" x=\"{x}\" y=\"{y}\" font-size=\"10.5\" font-weight=\"700\" fill=\"{INK}\">{}</text>\n",
                format_usize(v),
                x = fmt_px(px + bar_full + 8.0),
                y = fmt_px(by + bar_h - 2.0),
            ));
        }
        out.push_str(&format!(
            "<line x1=\"{x}\" y1=\"{y}\" x2=\"{x2}\" y2=\"{y}\" stroke=\"{PILL}\" stroke-width=\"1\"/>\n\
<text class=\"pm\" x=\"{x}\" y=\"{ty}\" font-size=\"9.5\" fill=\"{INK_3}\">0</text>\n\
<text class=\"pm\" x=\"{xe}\" y=\"{ty}\" text-anchor=\"end\" font-size=\"9.5\" fill=\"{INK_3}\">MAX {}</text>\n",
            format_usize(max),
            x = fmt_px(px),
            x2 = fmt_px(px + panel_w),
            xe = fmt_px(px + bar_full),
            y = fmt_px(rows_end),
            ty = fmt_px(rows_end + 16.0),
        ));
    }
    rows_end + 30.0
}

fn hbar_narrow(out: &mut String, panels: &[HBarPanel], rows: &[HBarRow], w: f64) -> f64 {
    let m = 16.0;
    let label_w = 104.0;
    let value_w = 44.0;
    let row_h = 24.0;
    let bar_h = 10.0;
    let x0 = m + label_w;
    let bar_full = w - m - x0 - value_w;
    let mut top = 16.0;

    for (p, panel) in panels.iter().enumerate() {
        let max = panel_max(rows, p);
        out.push_str(&format!(
            "<rect x=\"{m}\" y=\"{y}\" width=\"{pw}\" height=\"22\" rx=\"2\" fill=\"{PILL}\"/>\n\
<text class=\"pm\" x=\"{tx}\" y=\"{ty}\" font-size=\"10\" font-weight=\"600\" fill=\"#FFFFFF\" letter-spacing=\"0.04em\">{}</text>\n\
<line x1=\"{m}\" y1=\"{ly}\" x2=\"{x2}\" y2=\"{ly}\" stroke=\"{PILL}\" stroke-width=\"1\"/>\n",
            escape_html(&panel.title),
            y = fmt_px(top),
            pw = fmt_px((w - 2.0 * m).min(220.0)),
            tx = fmt_px(m + 8.0),
            ty = fmt_px(top + 15.0),
            ly = fmt_px(top + 30.0),
            x2 = fmt_px(w - m),
        ));
        let rows_top = top + 32.0;
        for (i, r) in rows.iter().enumerate() {
            let v = r.values.get(p).copied().unwrap_or(0);
            let rt = rows_top + i as f64 * row_h;
            let by = rt + (row_h - bar_h) / 2.0;
            let len = bar_len(v, max, bar_full);
            out.push_str(&format!(
                "<text class=\"pm\" x=\"{m}\" y=\"{y}\" font-size=\"10.5\" font-weight=\"600\" fill=\"{INK}\">{}</text>\n\
<rect x=\"{x0}\" y=\"{by}\" width=\"{bf}\" height=\"{bar_h}\" fill=\"{TRACK}\"/>\n",
                escape_html(&r.label),
                y = fmt_px(rt + row_h / 2.0 + 4.0),
                x0 = fmt_px(x0),
                by = fmt_px(by),
                bf = fmt_px(bar_full),
            ));
            if len > 0.0 {
                out.push_str(&format!(
                    "<rect x=\"{x0}\" y=\"{by}\" width=\"{l}\" height=\"{bar_h}\" fill=\"{c}\"/>\n",
                    x0 = fmt_px(x0),
                    by = fmt_px(by),
                    l = fmt_px(len),
                    c = panel.color,
                ));
            }
            out.push_str(&format!(
                "<text class=\"pm\" x=\"{x}\" y=\"{y}\" text-anchor=\"end\" font-size=\"10.5\" font-weight=\"700\" fill=\"{INK}\">{}</text>\n",
                format_usize(v),
                x = fmt_px(w - m),
                y = fmt_px(by + bar_h - 1.0),
            ));
        }
        let rows_end = rows_top + rows.len() as f64 * row_h;
        out.push_str(&format!(
            "<line x1=\"{x0}\" y1=\"{y}\" x2=\"{x1}\" y2=\"{y}\" stroke=\"{PILL}\" stroke-width=\"1\"/>\n\
<text class=\"pm\" x=\"{x0}\" y=\"{ty}\" font-size=\"9\" fill=\"{INK_3}\">0</text>\n\
<text class=\"pm\" x=\"{x1}\" y=\"{ty}\" text-anchor=\"end\" font-size=\"9\" fill=\"{INK_3}\">MAX {}</text>\n",
            format_usize(max),
            x0 = fmt_px(x0),
            x1 = fmt_px(x0 + bar_full),
            y = fmt_px(rows_end + 2.0),
            ty = fmt_px(rows_end + 14.0),
        ));
        top = rows_end + 34.0;
    }
    top - 10.0
}

// ---------------------------------------------------------------- honesty ledger

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HonestyCounts {
    pub total: usize,
    pub human: usize,
    pub model: usize,
    pub proof: usize,
    pub machine: usize,
    pub read: usize,
}

pub fn honesty_counts(cands: &[CandidateRecord]) -> HonestyCounts {
    let mut c = HonestyCounts {
        total: cands.len(),
        ..HonestyCounts::default()
    };
    for r in cands {
        c.human += usize::from(r.human_checked);
        c.model += usize::from(r.model_reviewed);
        match r.method {
            Method::Proof => c.proof += 1,
            Method::Machine => c.machine += 1,
            Method::ModelRead => c.read += 1,
        }
    }
    c
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HonestyGeometry {
    pub total_w: f64,
    pub model_w: f64,
    pub human_w: f64,
    pub proof_w: f64,
    pub machine_w: f64,
    pub read_w: f64,
}

/// Exact proportions of every layer against the total, on one shared scale.
pub fn honesty_geometry(c: &HonestyCounts, full: f64) -> HonestyGeometry {
    let share = |n: usize| {
        if c.total == 0 {
            0.0
        } else {
            full * n.min(c.total) as f64 / c.total as f64
        }
    };
    HonestyGeometry {
        total_w: share(c.total),
        model_w: share(c.model),
        human_w: share(c.human),
        proof_w: share(c.proof),
        machine_w: share(c.machine),
        read_w: share(c.read),
    }
}

fn pct_label(n: usize, total: usize) -> String {
    if total == 0 {
        return "0%".to_string();
    }
    format!("{:.1}%", n as f64 * 100.0 / total as f64)
}

struct Lane<'a> {
    label: &'a str,
    count: usize,
    width: f64,
    style: LaneStyle,
}

#[derive(Clone, Copy)]
enum LaneStyle {
    Solid,
    Dashed,
    Dotted,
    ZeroRing,
}

fn lane_segment(out: &mut String, style: LaneStyle, x0: f64, y: f64, w: f64) {
    let w = if w > 0.0 { w.max(1.5) } else { 0.0 };
    match style {
        LaneStyle::ZeroRing => out.push_str(&format!(
            "<circle cx=\"{x}\" cy=\"{y}\" r=\"5\" fill=\"#FFFFFF\" stroke=\"{INK}\" stroke-width=\"1.5\"/>\n",
            x = fmt_px(x0),
            y = fmt_px(y),
        )),
        LaneStyle::Solid if w > 0.0 => out.push_str(&format!(
            "<rect x=\"{x}\" y=\"{t}\" width=\"{w}\" height=\"8\" fill=\"{NAVY}\"/>\n",
            x = fmt_px(x0),
            t = fmt_px(y - 4.0),
            w = fmt_px(w),
        )),
        LaneStyle::Dashed if w > 0.0 => out.push_str(&format!(
            "<rect x=\"{x}\" y=\"{t}\" width=\"{w}\" height=\"8\" fill=\"#FFFFFF\" stroke=\"{INK}\" stroke-width=\"1\" stroke-dasharray=\"4 2\"/>\n",
            x = fmt_px(x0),
            t = fmt_px(y - 4.0),
            w = fmt_px(w),
        )),
        LaneStyle::Dotted if w > 0.0 => out.push_str(&format!(
            "<rect x=\"{x}\" y=\"{t}\" width=\"{w}\" height=\"8\" fill=\"#F0EFE9\" stroke=\"{INK_3}\" stroke-width=\"1\" stroke-dasharray=\"1 2\"/>\n",
            x = fmt_px(x0),
            t = fmt_px(y - 4.0),
            w = fmt_px(w),
        )),
        _ => {}
    }
    if !matches!(style, LaneStyle::ZeroRing) && w > 0.0 {
        out.push_str(&format!(
            "<circle cx=\"{x}\" cy=\"{y}\" r=\"2.5\" fill=\"{INK}\"/>\n",
            x = fmt_px(x0 + w),
            y = fmt_px(y),
        ));
    }
}

/// Ref 2 stippled bar: total frame, stippled model-reviewed share, and status
/// lanes below on the same x-scale. Human confirmation is drawn as an empty
/// ring at zero rather than omitted.
pub fn honesty_ledger_svg(c: &HonestyCounts, width: PlateWidth) -> String {
    let w = width.units();
    let pattern_id = format!("cand-stipple-{}", width.key());
    let mut s = String::with_capacity(4_096);
    let (m, x0, full, frame_y, frame_h, lane_y0, lane_gap, height) = match width {
        PlateWidth::Wide => (
            28.0,
            216.0,
            w - 216.0 - 28.0 - 120.0,
            40.0,
            52.0,
            128.0,
            30.0,
            268.0,
        ),
        PlateWidth::Narrow => (16.0, 16.0, w - 32.0, 52.0, 40.0, 120.0, 38.0, 290.0),
    };
    let g = honesty_geometry(c, full);
    s.push_str(&format!(
        "<svg class=\"{cls}\" viewBox=\"0 0 {w} {h}\" role=\"img\" aria-label=\"불일치 후보 {total}건 중 모델 표본 검수 {model}건, 사람 확인 {human}건 비율\">\n\
<defs><pattern id=\"{pattern_id}\" width=\"5\" height=\"5\" patternUnits=\"userSpaceOnUse\"><rect width=\"5\" height=\"5\" fill=\"#FFFFFF\"/><circle cx=\"1.5\" cy=\"1.5\" r=\"0.85\" fill=\"{INK}\"/></pattern></defs>\n\
<rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"{PLATE_BG}\"/>\n\
<text class=\"pm\" x=\"{m}\" y=\"22\" font-size=\"10\" font-weight=\"600\" fill=\"{INK_3}\" letter-spacing=\"0.08em\">CANDIDATE REVIEW LAYERS · 단위 건</text>\n",
        cls = width.class(),
        w = fmt_px(w),
        h = fmt_px(height),
        total = format_usize(c.total),
        model = format_usize(c.model),
        human = format_usize(c.human),
        m = fmt_px(m),
    ));

    // Frame label: beside the bar on desktop, above it on phones.
    let (fl_x, fl_y) = match width {
        PlateWidth::Wide => (m, frame_y + 22.0),
        PlateWidth::Narrow => (m, frame_y - 8.0),
    };
    s.push_str(&format!(
        "<text class=\"ps\" x=\"{x}\" y=\"{y}\" font-size=\"12\" font-weight=\"700\" fill=\"{INK}\">전체 후보 {total}</text>\n",
        x = fmt_px(fl_x),
        y = fmt_px(fl_y),
        total = format_usize(c.total),
    ));
    if matches!(width, PlateWidth::Wide) {
        s.push_str(&format!(
            "<text class=\"ps\" x=\"{x}\" y=\"{y}\" font-size=\"11\" fill=\"{INK_3}\">점묘 = 모델 표본 검수 {pct}</text>\n",
            x = fmt_px(m),
            y = fmt_px(frame_y + 40.0),
            pct = pct_label(c.model, c.total),
        ));
    }

    // Total frame + stippled model-reviewed share.
    s.push_str(&format!(
        "<rect x=\"{x}\" y=\"{y}\" width=\"{fw}\" height=\"{fh}\" fill=\"#FFFFFF\"/>\n",
        x = fmt_px(x0),
        y = fmt_px(frame_y),
        fw = fmt_px(full),
        fh = fmt_px(frame_h),
    ));
    if g.model_w > 0.0 {
        s.push_str(&format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"{mw}\" height=\"{fh}\" fill=\"url(#{pattern_id})\"/>\n\
<line x1=\"{xe}\" y1=\"{y}\" x2=\"{xe}\" y2=\"{yb}\" stroke=\"{INK}\" stroke-width=\"1\"/>\n",
            x = fmt_px(x0),
            y = fmt_px(frame_y),
            mw = fmt_px(g.model_w.max(1.5)),
            fh = fmt_px(frame_h),
            xe = fmt_px(x0 + g.model_w.max(1.5)),
            yb = fmt_px(frame_y + frame_h),
        ));
    }
    s.push_str(&format!(
        "<rect x=\"{x}\" y=\"{y}\" width=\"{fw}\" height=\"{fh}\" fill=\"none\" stroke=\"{INK}\" stroke-width=\"1.25\"/>\n",
        x = fmt_px(x0),
        y = fmt_px(frame_y),
        fw = fmt_px(full),
        fh = fmt_px(frame_h),
    ));
    let label_y = frame_y + frame_h / 2.0 + 4.5;
    let model_inside = g.model_w >= 44.0;
    s.push_str(&format!(
        "<text class=\"pm\" x=\"{x}\" y=\"{y}\" {anchor}font-size=\"13\" font-weight=\"700\" fill=\"{INK}\" stroke=\"#FFFFFF\" stroke-width=\"3\" paint-order=\"stroke\">{}</text>\n\
<text class=\"pm\" x=\"{xt}\" y=\"{y}\" text-anchor=\"end\" font-size=\"13\" font-weight=\"700\" fill=\"{INK}\">{}</text>\n",
        format_usize(c.model),
        format_usize(c.total),
        x = fmt_px(if model_inside {
            x0 + g.model_w - 8.0
        } else {
            x0 + g.model_w + 8.0
        }),
        anchor = if model_inside {
            "text-anchor=\"end\" "
        } else {
            ""
        },
        xt = fmt_px(x0 + full - 10.0),
        y = fmt_px(label_y),
    ));

    // Status lanes on the same scale (Ref 2 "status of the article" rows).
    let lanes = [
        Lane {
            label: "사람 확인 (human_checked)",
            count: c.human,
            width: g.human_w,
            style: if c.human == 0 {
                LaneStyle::ZeroRing
            } else {
                LaneStyle::Solid
            },
        },
        Lane {
            label: "λ 증명 (Lean 커널)",
            count: c.proof,
            width: g.proof_w,
            style: LaneStyle::Solid,
        },
        Lane {
            label: "기계 검사",
            count: c.machine,
            width: g.machine_w,
            style: LaneStyle::Dashed,
        },
        Lane {
            label: "모델 읽기",
            count: c.read,
            width: g.read_w,
            style: LaneStyle::Dotted,
        },
    ];
    let last_lane_y = lane_y0 + (lanes.len() as f64 - 1.0) * lane_gap;
    s.push_str(&format!(
        "<line x1=\"{x}\" y1=\"{y1}\" x2=\"{x}\" y2=\"{y2}\" stroke=\"{INK}\" stroke-width=\"1\"/>\n",
        x = fmt_px(x0),
        y1 = fmt_px(frame_y + frame_h),
        y2 = fmt_px(last_lane_y + 8.0),
    ));
    for (i, lane) in lanes.iter().enumerate() {
        let y = lane_y0 + i as f64 * lane_gap;
        let ring = matches!(lane.style, LaneStyle::ZeroRing);
        let count_txt = if ring && lane.count == 0 {
            "0건 · 원문 직접 대조 없음".to_string()
        } else {
            format!(
                "{}건 · {}",
                format_usize(lane.count),
                pct_label(lane.count, c.total)
            )
        };
        let (lx, ly) = match width {
            PlateWidth::Wide => (m, y + 4.0),
            PlateWidth::Narrow => (m, y - 11.0),
        };
        s.push_str(&format!(
            "<line x1=\"{x0}\" y1=\"{y}\" x2=\"{x1}\" y2=\"{y}\" stroke=\"#B4B0A5\" stroke-width=\"1.2\" stroke-dasharray=\"1 4\" stroke-linecap=\"round\"/>\n\
<text class=\"ps\" x=\"{lx}\" y=\"{ly}\" font-size=\"11\" font-weight=\"600\" fill=\"{INK}\">{}</text>\n",
            escape_html(lane.label),
            x0 = fmt_px(x0),
            x1 = fmt_px(x0 + full),
            y = fmt_px(y),
            lx = fmt_px(lx),
            ly = fmt_px(ly),
        ));
        lane_segment(&mut s, lane.style, x0, y, lane.width);
        let (cx, cy, anchor) = match width {
            PlateWidth::Wide => {
                let end = if ring {
                    12.0
                } else {
                    lane.width.max(1.5) + 10.0
                };
                (x0 + end, y + 4.0, "")
            }
            PlateWidth::Narrow => (w - m, y - 11.0, "text-anchor=\"end\" "),
        };
        s.push_str(&format!(
            "<text class=\"pm\" x=\"{x}\" y=\"{y}\" {anchor}font-size=\"10.5\" font-weight=\"700\" fill=\"{INK}\" stroke=\"{PLATE_BG}\" stroke-width=\"3\" paint-order=\"stroke\">{}</text>\n",
            escape_html(&count_txt),
            x = fmt_px(cx),
            y = fmt_px(cy),
        ));
    }

    let foot = match width {
        PlateWidth::Wide => {
            "모델 표본 검수는 사람 확인이 아닙니다 · 후보는 원문 대조를 기다리는 검토 목록입니다"
        }
        PlateWidth::Narrow => "모델 표본 검수 ≠ 사람 확인 · 후보는 검토 목록",
    };
    s.push_str(&format!(
        "<text class=\"ps\" x=\"{m}\" y=\"{y}\" font-size=\"10.5\" fill=\"{INK_3}\">{foot}</text>\n</svg>\n",
        m = fmt_px(m),
        y = fmt_px(height - 14.0),
    ));
    s
}

// ---------------------------------------------------------------- delegation tiers

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegationTier {
    pub pill: String,
    pub metric: String,
    pub desc: String,
}

/// Phone variant of PLATE 01: the S-1 milestone tracks stacked on one spine.
pub fn delegation_tiers_narrow_svg(tiers: &[DelegationTier]) -> String {
    let w = PlateWidth::Narrow.units();
    let m = 16.0;
    let block = 80.0;
    let top0 = 16.0;
    let spine_x = m + 8.0;
    let end = top0 + tiers.len() as f64 * block;
    let height = end + 28.0;
    let mut s = format!(
        "<svg class=\"{cls}\" viewBox=\"0 0 {w} {h}\" role=\"img\" aria-label=\"법률에서 Lean 4 검증까지 {n}단계 위임 아키텍처 (세로 배치)\">\n\
<rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"{PLATE_BG}\"/>\n",
        cls = PlateWidth::Narrow.class(),
        w = fmt_px(w),
        h = fmt_px(height),
        n = tiers.len(),
    );
    if !tiers.is_empty() {
        s.push_str(&format!(
            "<line x1=\"{x}\" y1=\"{y1}\" x2=\"{x}\" y2=\"{y2}\" stroke=\"{STEEL}\" stroke-width=\"1.4\"/>\n",
            x = fmt_px(spine_x),
            y1 = fmt_px(top0 + 24.0),
            y2 = fmt_px(end - block + 40.0),
        ));
    }
    for (i, t) in tiers.iter().enumerate() {
        let top = top0 + i as f64 * block;
        s.push_str(&format!(
            "<rect x=\"{m}\" y=\"{y}\" width=\"{pw}\" height=\"24\" rx=\"2\" fill=\"#FFFFFF\" stroke=\"{INK}\" stroke-width=\"1\"/>\n\
<text class=\"pm\" x=\"{tx}\" y=\"{ty}\" font-size=\"10\" font-weight=\"600\" fill=\"{INK}\" letter-spacing=\"0.05em\">{pill}</text>\n\
<circle cx=\"{sx}\" cy=\"{cy}\" r=\"3.5\" fill=\"{NAVY}\"/>\n\
<text class=\"ps\" x=\"{lx}\" y=\"{my}\" font-size=\"13\" font-weight=\"700\" fill=\"{INK}\">{metric}</text>\n\
<text class=\"ps\" x=\"{lx}\" y=\"{dy}\" font-size=\"11\" fill=\"{INK_3}\">{desc}</text>\n",
            m = fmt_px(m),
            y = fmt_px(top),
            pw = fmt_px(w - 2.0 * m),
            tx = fmt_px(m + 10.0),
            ty = fmt_px(top + 16.0),
            sx = fmt_px(spine_x),
            cy = fmt_px(top + 40.0),
            lx = fmt_px(spine_x + 14.0),
            my = fmt_px(top + 44.0),
            dy = fmt_px(top + 62.0),
            pill = escape_html(&t.pill),
            metric = escape_html(&t.metric),
            desc = escape_html(&t.desc),
        ));
    }
    s.push_str(&format!(
        "<line x1=\"{m}\" y1=\"{y}\" x2=\"{x2}\" y2=\"{y}\" stroke=\"{INK}\" stroke-width=\"1\"/>\n\
<text class=\"pm\" x=\"{m}\" y=\"{ty}\" font-size=\"9\" fill=\"{INK_3}\">ACT → RANGE → VALUES → LEAN KERNEL</text>\n</svg>\n",
        m = fmt_px(m),
        x2 = fmt_px(w - m),
        y = fmt_px(end + 4.0),
        ty = fmt_px(end + 18.0),
    ));
    s
}
