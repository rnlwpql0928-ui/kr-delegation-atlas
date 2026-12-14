//! Argument handling. All file reads go through `TextSource`; every failure
//! comes back as `Err(message)` and the binary maps it to exit code 2.

use crate::cites::{
    html_parts, parse_known, scan as scan_cites, strip_html, summary as cites_summary,
};
use crate::dates::scan_text as scan_dates;
use crate::items::{parse_items, render_items};
use crate::json::parse_string_array;
use crate::names::{parse_tsv, scan_text, valid_date};
use crate::organs::{parse_rules, scan_text as scan_organs};
use crate::quotes::{check, AnnexDoc};
use crate::scan::{render_refs, render_ths, scan_refs, scan_ths};
use crate::text::split_lines;

pub const USAGE: &str = "usage:
  bfscan items <txt>
  bfscan ths <txt>
  bfscan refs <txt>
  bfscan quotes <lean> --doc 별표N=<txt> [--doc 별표M=<txt> ...]
  bfscan names (<txt> | --text-json <file>) --renames <tsv> --as-of YYYYMMDD
  bfscan cites (<txt> | --html <page> | --text-json <file>) --known <names.txt> [--all]
  bfscan organs (<txt> | --text-json <file>) --rules <tsv> --as-of YYYYMMDD
  bfscan dates (<txt> | --text-json <file>) --as-of YYYYMMDD";

/// Source of UTF-8 text files.
pub trait TextSource {
    fn read(&self, path: &str) -> Result<String, String>;
}

/// The real file system.
pub struct Fs;

impl TextSource for Fs {
    fn read(&self, path: &str) -> Result<String, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        String::from_utf8(bytes).map_err(|_| format!("{path}: not valid UTF-8"))
    }
}

fn usage(msg: &str) -> String {
    format!("{msg}\n{USAGE}")
}

/// Run one subcommand; returns the JSONL text for stdout.
pub fn run(args: &[String], src: &dyn TextSource) -> Result<String, String> {
    let Some((cmd, rest)) = args.split_first() else {
        return Err(usage("missing subcommand"));
    };
    match cmd.as_str() {
        "items" | "ths" | "refs" => {
            let [path] = rest else {
                return Err(usage("expected exactly one <txt>"));
            };
            let text = src.read(path)?;
            let lines = split_lines(&text);
            let items = parse_items(&lines);
            Ok(match cmd.as_str() {
                "items" => render_items(&lines, &items),
                "ths" => render_ths(&items, &scan_ths(&lines, &items)),
                _ => render_refs(&items, &scan_refs(&lines, &items)),
            })
        }
        "quotes" => run_quotes(rest, src),
        "names" => run_names(rest, src),
        "cites" => run_cites(rest, src),
        "organs" => run_organs(rest, src),
        "dates" => run_dates(rest, src),
        other => Err(usage(&format!("unknown subcommand: {other}"))),
    }
}

fn run_quotes(rest: &[String], src: &dyn TextSource) -> Result<String, String> {
    let mut lean: Option<&str> = None;
    let mut docs: Vec<(String, String)> = Vec::new();
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        if a == "--doc" {
            let v = it.next().ok_or_else(|| usage("--doc needs 별표N=<txt>"))?;
            let (name, path) = v
                .split_once('=')
                .filter(|(n, p)| n.starts_with("별표") && !p.is_empty())
                .ok_or_else(|| usage(&format!("bad --doc value: {v}")))?;
            docs.push((name.to_string(), path.to_string()));
        } else if lean.is_none() && !a.starts_with("--") {
            lean = Some(a);
        } else {
            return Err(usage(&format!("unexpected argument: {a}")));
        }
    }
    let lean = lean.ok_or_else(|| usage("missing <lean>"))?;
    if docs.is_empty() {
        return Err(usage("at least one --doc is required"));
    }
    let lean_src = src.read(lean)?;
    let mut annexes = Vec::new();
    for (name, path) in &docs {
        annexes.push(AnnexDoc::new(name, &src.read(path)?));
    }
    Ok(check(&lean_src, &annexes).0)
}

fn run_names(rest: &[String], src: &dyn TextSource) -> Result<String, String> {
    let mut txt: Option<&str> = None;
    let mut json: Option<&str> = None;
    let mut tsv: Option<&str> = None;
    let mut as_of: Option<&str> = None;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        let mut value = |flag: &str| {
            it.next()
                .map(String::as_str)
                .ok_or_else(|| usage(&format!("{flag} needs a value")))
        };
        match a.as_str() {
            "--text-json" => json = Some(value("--text-json")?),
            "--renames" => tsv = Some(value("--renames")?),
            "--as-of" => as_of = Some(value("--as-of")?),
            s if !s.starts_with("--") && txt.is_none() => txt = Some(s),
            s => return Err(usage(&format!("unexpected argument: {s}"))),
        }
    }
    let tsv = tsv.ok_or_else(|| usage("missing --renames <tsv>"))?;
    let as_of = as_of.ok_or_else(|| usage("missing --as-of YYYYMMDD"))?;
    if !valid_date(as_of) {
        return Err(usage("--as-of must be YYYYMMDD"));
    }
    let renames = parse_tsv(&src.read(tsv)?)?;
    match (txt, json) {
        (Some(t), None) => Ok(scan_text(&src.read(t)?, &renames, as_of, None)),
        (None, Some(j)) => {
            let texts = parse_string_array(&src.read(j)?).map_err(|e| format!("{j}: {e}"))?;
            Ok(texts
                .iter()
                .enumerate()
                .map(|(i, t)| scan_text(t, &renames, as_of, Some(i)))
                .collect())
        }
        _ => Err(usage("give exactly one of <txt> or --text-json <file>")),
    }
}

fn run_cites(rest: &[String], src: &dyn TextSource) -> Result<String, String> {
    let mut txt: Option<&str> = None;
    let mut html: Option<&str> = None;
    let mut json: Option<&str> = None;
    let mut known: Option<&str> = None;
    let mut all = false;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        let mut value = |flag: &str| {
            it.next()
                .map(String::as_str)
                .ok_or_else(|| usage(&format!("{flag} needs a value")))
        };
        match a.as_str() {
            "--html" => html = Some(value("--html")?),
            "--text-json" => json = Some(value("--text-json")?),
            "--known" => known = Some(value("--known")?),
            "--all" => all = true,
            s if !s.starts_with("--") && txt.is_none() => txt = Some(s),
            s => return Err(usage(&format!("unexpected argument: {s}"))),
        }
    }
    let known = known.ok_or_else(|| usage("missing --known <names.txt>"))?;
    let known = parse_known(&src.read(known)?);
    if known.is_empty() {
        return Err(usage("--known list is empty"));
    }
    let mut parts: Option<Vec<&str>> = None;
    let docs: Vec<(Option<usize>, Vec<String>)> = match (txt, html, json) {
        (Some(t), None, None) => vec![(None, split_lines(&src.read(t)?))],
        (None, Some(h), None) => {
            let page = src.read(h)?;
            parts = Some(html_parts(&page));
            vec![(None, strip_html(&page))]
        }
        (None, None, Some(j)) => parse_string_array(&src.read(j)?)
            .map_err(|e| format!("{j}: {e}"))?
            .iter()
            .enumerate()
            .map(|(i, t)| (Some(i), split_lines(t)))
            .collect(),
        _ => {
            return Err(usage(
                "give exactly one of <txt>, --html <page>, --text-json <file>",
            ))
        }
    };
    let mut out = String::new();
    let mut total = crate::cites::Counts::default();
    let mut unique = std::collections::HashSet::new();
    for (item, lines) in &docs {
        let (rows, n) = scan_cites(lines, parts.as_deref(), &known, *item, all, &mut unique);
        out.push_str(&rows);
        total.spans += n.spans;
        total.skipped += n.skipped;
        total.known += n.known;
        total.unknown += n.unknown;
        total.unknown_body += n.unknown_body;
        total.unknown_body_unmarked += n.unknown_body_unmarked;
    }
    out.push_str(&cites_summary(total, unique.len()));
    Ok(out)
}

fn run_organs(rest: &[String], src: &dyn TextSource) -> Result<String, String> {
    let mut txt: Option<&str> = None;
    let mut json: Option<&str> = None;
    let mut rules_path: Option<&str> = None;
    let mut as_of: Option<&str> = None;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        let mut value = |flag: &str| {
            it.next()
                .map(String::as_str)
                .ok_or_else(|| usage(&format!("{flag} needs a value")))
        };
        match a.as_str() {
            "--text-json" => json = Some(value("--text-json")?),
            "--rules" => rules_path = Some(value("--rules")?),
            "--as-of" => as_of = Some(value("--as-of")?),
            s if !s.starts_with("--") && txt.is_none() => txt = Some(s),
            s => return Err(usage(&format!("unexpected argument: {s}"))),
        }
    }
    let rules_path = rules_path.ok_or_else(|| usage("missing --rules <tsv>"))?;
    let as_of = as_of.ok_or_else(|| usage("missing --as-of YYYYMMDD"))?;
    if !valid_date(as_of) {
        return Err(usage("--as-of must be YYYYMMDD"));
    }
    let rules = parse_rules(&src.read(rules_path)?)?;
    match (txt, json) {
        (Some(t), None) => Ok(scan_organs(&src.read(t)?, &rules, as_of, None)),
        (None, Some(j)) => {
            let texts = parse_string_array(&src.read(j)?).map_err(|e| format!("{j}: {e}"))?;
            Ok(texts
                .iter()
                .enumerate()
                .map(|(i, t)| scan_organs(t, &rules, as_of, Some(i)))
                .collect())
        }
        _ => Err(usage("give exactly one of <txt> or --text-json <file>")),
    }
}

fn run_dates(rest: &[String], src: &dyn TextSource) -> Result<String, String> {
    let mut txt: Option<&str> = None;
    let mut json: Option<&str> = None;
    let mut as_of: Option<&str> = None;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        let mut value = |flag: &str| {
            it.next()
                .map(String::as_str)
                .ok_or_else(|| usage(&format!("{flag} needs a value")))
        };
        match a.as_str() {
            "--text-json" => json = Some(value("--text-json")?),
            "--as-of" => as_of = Some(value("--as-of")?),
            s if !s.starts_with("--") && txt.is_none() => txt = Some(s),
            s => return Err(usage(&format!("unexpected argument: {s}"))),
        }
    }
    let as_of = as_of.ok_or_else(|| usage("missing --as-of YYYYMMDD"))?;
    if !valid_date(as_of) {
        return Err(usage("--as-of must be YYYYMMDD"));
    }
    match (txt, json) {
        (Some(t), None) => Ok(scan_dates(&src.read(t)?, as_of, None)),
        (None, Some(j)) => {
            let texts = parse_string_array(&src.read(j)?).map_err(|e| format!("{j}: {e}"))?;
            Ok(texts
                .iter()
                .enumerate()
                .map(|(i, t)| scan_dates(t, as_of, Some(i)))
                .collect())
        }
        _ => Err(usage("give exactly one of <txt> or --text-json <file>")),
    }
}
