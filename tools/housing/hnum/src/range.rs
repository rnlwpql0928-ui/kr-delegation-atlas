//! 위임 범위(B): 위 법령의 「N단위 이내의 범위에서 대통령령으로 정하는 X」와
//! 같은 조·항을 인용하며 「…으로 정하는 X」를 되받는 아래 법령 항의 같은 단위 수를 견준다.

use std::collections::{HashMap, HashSet};

use crate::doc::{article_label, Doc, Line, LineKind};
use crate::num::{is_hangul, scan_quantities, skip_ws, Dec};

const RANGE_TAILS: [&str; 3] = ["이내의 범위에서", "이하의 범위에서", "의 범위에서"];
const DELEGATES: [&str; 2] = ["대통령령으로 정하", "국토교통부령으로 정하"];
const PARTICLES: [&str; 17] = [
    "으로", "에서", "까지", "부터", "을", "를", "이", "가", "은", "는", "의", "에", "로", "와",
    "과", "도", "만",
];

/// 위 법령 문장에서 찾은 위임 범위.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deleg {
    pub value: Dec,
    pub unit: &'static str,
    pub phrase: String,
    pub delegate: &'static str,
    /// 「범위에서」 바로 뒤가 「…령으로 정하」인가.
    pub strict: bool,
    /// 「정하는 X」의 X.
    pub noun: Option<String>,
}

fn ryeong(d: &str) -> &'static str {
    if d.starts_with("대통령령") {
        "대통령령"
    } else {
        "국토교통부령"
    }
}

/// 「정하」 뒤의 「는 명사」에서 명사(조사를 뗀 두 글자 이상).
pub fn noun_after(s: &str) -> Option<String> {
    let r = s.strip_prefix("는 ")?;
    let word: String = r.chars().take_while(|c| is_hangul(*c)).collect();
    let mut stem = word.as_str();
    for p in PARTICLES {
        if let Some(st) = stem.strip_suffix(p) {
            if !st.is_empty() {
                stem = st;
                break;
            }
        }
    }
    (stem.chars().count() >= 2).then(|| stem.to_string())
}

/// 한 줄에서 위임 범위 문구를 모두 찾는다.
pub fn delegations(text: &str) -> Vec<Deleg> {
    let mut out = Vec::new();
    for f in scan_quantities(text) {
        let after = skip_ws(&text[f.end..]);
        let Some(tail) = RANGE_TAILS.iter().find(|t| after.starts_with(**t)) else {
            continue;
        };
        let tail_end = text.len() - after.len() + tail.len();
        let phrase = text[f.start..tail_end].to_string();
        let rest = skip_ws(&after[tail.len()..]);
        if let Some(d) = DELEGATES.iter().find(|d| rest.starts_with(**d)) {
            out.push(Deleg {
                value: f.value,
                unit: f.unit,
                phrase,
                delegate: ryeong(d),
                strict: true,
                noun: noun_after(&rest[d.len()..]),
            });
        } else {
            let window: String = rest.chars().take(80).collect();
            if let Some(d) = DELEGATES.iter().find(|d| window.contains(**d)) {
                out.push(Deleg {
                    value: f.value,
                    unit: f.unit,
                    phrase,
                    delegate: ryeong(d),
                    strict: false,
                    noun: None,
                });
            }
        }
    }
    out
}

/// 글이 위 법령의 그 조(·항)를 인용하는가. `alias`는 「법」·「영」, `title`은 「」 안 제목.
/// 「같은 법」, 다른 조(「제5조의2」·「제55조」), 다른 항(「제5조제3항」)은 아니다.
pub fn cites(text: &str, alias: &str, title: &str, art: &str, para: u32) -> bool {
    let art_txt = article_label(art);
    let n1 = format!("{alias} {art_txt}");
    let n2 = format!("「{title}」 {art_txt}");
    for (needle, check_before) in [(n1.as_str(), true), (n2.as_str(), false)] {
        for (idx, _) in text.match_indices(needle) {
            if check_before {
                let before = &text[..idx];
                if before.chars().next_back().is_some_and(is_hangul) || before.ends_with("같은 ")
                {
                    continue;
                }
            }
            let after = &text[idx + needle.len()..];
            if after
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit() || c == '의')
            {
                continue;
            }
            if para > 0 {
                if let Some(r) = after.strip_prefix('제') {
                    let n = r.bytes().take_while(u8::is_ascii_digit).count();
                    if n > 0 && r[n..].starts_with('항') && r[..n] != para.to_string() {
                        continue;
                    }
                }
            }
            return true;
        }
    }
    false
}

/// 같은 가족의 아래 법령 파일들(`폴더/파일`).
pub fn family_lower(rel: &str, kind: &str, delegate: &str) -> Vec<String> {
    let Some((folder, file)) = rel.split_once('/') else {
        return Vec::new();
    };
    let v: Vec<&str> = match (rel, kind, delegate) {
        ("주택법/법률.md", _, "대통령령") => {
            vec!["주택법/시행령.md", "주택건설기준등에관한규정/대통령령.md"]
        }
        ("주택법/법률.md", _, "국토교통부령") => vec![
            "주택법/시행규칙.md",
            "주택건설기준등에관한규칙/국토교통부령.md",
            "주택공급에관한규칙/국토교통부령.md",
            "공동주택분양가격의산정등에관한규칙/국토교통부령.md",
        ],
        ("주택법/시행령.md", _, "국토교통부령") => vec![
            "주택법/시행규칙.md",
            "주택공급에관한규칙/국토교통부령.md",
            "공동주택분양가격의산정등에관한규칙/국토교통부령.md",
        ],
        ("주택건설기준등에관한규정/대통령령.md", _, "국토교통부령") => {
            vec!["주택건설기준등에관한규칙/국토교통부령.md"]
        }
        (_, "act", "대통령령") if file == "법률.md" => {
            return vec![format!("{folder}/시행령.md")]
        }
        (_, "act", "국토교통부령") if file == "법률.md" => {
            return vec![format!("{folder}/시행규칙.md")]
        }
        (_, "decree", "국토교통부령") if file == "시행령.md" => {
            return vec![format!("{folder}/시행규칙.md")]
        }
        _ => Vec::new(),
    };
    v.into_iter().map(str::to_string).collect()
}

/// 근거 줄 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub rel: String,
    pub line: usize,
    pub node_id: String,
    pub text: String,
}

impl Evidence {
    pub fn of(doc: &Doc, l: &Line) -> Evidence {
        Evidence {
            rel: doc.rel.clone(),
            line: l.no,
            node_id: doc.node_id(l),
            text: l.text.clone(),
        }
    }
}

/// 위임 범위 검사 결과.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RStatus {
    Within,
    Exceeds,
    Unclear,
    NoLowerValue,
    UnclearSentence,
}

impl RStatus {
    pub fn name(self) -> &'static str {
        match self {
            RStatus::Within => "within",
            RStatus::Exceeds => "exceeds",
            RStatus::Unclear => "unclear",
            RStatus::NoLowerValue => "no_lower_value",
            RStatus::UnclearSentence => "unclear_sentence",
        }
    }

    /// Lean 정리로 내는 검사(기계가 위임된 수라고 가린 것).
    pub fn is_check(self) -> bool {
        matches!(self, RStatus::Within | RStatus::Exceeds)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeCheck {
    pub unit: &'static str,
    pub scale_exp: u32,
    pub cap: Dec,
    pub cap_scaled: u64,
    pub value: Option<Dec>,
    pub value_scaled: Option<u64>,
    pub delegate: &'static str,
    pub noun: Option<String>,
    pub phrase: String,
    pub cap_ev: Evidence,
    pub value_ev: Option<Evidence>,
    pub status: RStatus,
    pub why: String,
}

struct Para<'a> {
    article: &'a str,
    para: u32,
    lines: Vec<&'a Line>,
}

impl Para<'_> {
    fn text(&self) -> String {
        self.lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn paragraphs(doc: &Doc) -> Vec<Para<'_>> {
    let mut out: Vec<Para> = Vec::new();
    for l in &doc.lines {
        if l.kind == LineKind::Heading {
            continue;
        }
        let Some(a) = l.article.as_deref() else {
            continue;
        };
        let same = out
            .last()
            .is_some_and(|p| p.article == a && p.para == l.para);
        if same {
            if let Some(p) = out.last_mut() {
                p.lines.push(l);
            }
        } else {
            out.push(Para {
                article: a,
                para: l.para,
                lines: vec![l],
            });
        }
    }
    out
}

/// 법률·시행령의 위임 범위를 모두 찾아 아래 법령 값과 견준다.
pub fn find_ranges(docs: &[Doc]) -> Vec<RangeCheck> {
    let by_rel: HashMap<&str, &Doc> = docs.iter().map(|d| (d.rel.as_str(), d)).collect();
    let mut out = Vec::new();
    for d in docs {
        let alias = match d.kind() {
            "act" => "법",
            "decree" => "영",
            _ => continue,
        };
        for line in &d.lines {
            if line.kind == LineKind::Heading {
                continue;
            }
            let Some(art) = line.article.as_deref() else {
                continue;
            };
            for dl in delegations(&line.text) {
                let base = RangeCheck {
                    unit: dl.unit,
                    scale_exp: dl.value.d,
                    cap: dl.value,
                    cap_scaled: dl.value.m,
                    value: None,
                    value_scaled: None,
                    delegate: dl.delegate,
                    noun: dl.noun.clone(),
                    phrase: dl.phrase.clone(),
                    cap_ev: Evidence::of(d, line),
                    value_ev: None,
                    status: RStatus::NoLowerValue,
                    why: String::new(),
                };
                if !dl.strict {
                    out.push(RangeCheck {
                        status: RStatus::UnclearSentence,
                        why: "「범위에서」 바로 뒤가 위임 문구가 아니다(위임된 수인지 기계로 가리지 않음)"
                            .to_string(),
                        ..base
                    });
                    continue;
                }
                let lowers = family_lower(&d.rel, d.kind(), dl.delegate);
                let mut found = 0usize;
                for lr in &lowers {
                    let Some(ld) = by_rel.get(lr.as_str()) else {
                        continue;
                    };
                    let paras = paragraphs(ld);
                    let cited: HashSet<&str> = paras
                        .iter()
                        .filter(|p| cites(&p.text(), alias, &d.title, art, line.para))
                        .map(|p| p.article)
                        .collect();
                    for p in paras.iter().filter(|p| cited.contains(p.article)) {
                        let text = p.text();
                        let para_cites = cites(&text, alias, &d.title, art, line.para);
                        let phrase_ok = dl.noun.as_ref().is_some_and(|n| {
                            text.contains(&format!("{}으로 정하는 {n}", dl.delegate))
                        });
                        for l in &p.lines {
                            for f in scan_quantities(&l.text) {
                                if f.unit != dl.unit {
                                    continue;
                                }
                                found += 1;
                                let scale = dl.value.d.max(f.value.d);
                                let (Some(cs), Some(vs)) =
                                    (dl.value.scaled(scale), f.value.scaled(scale))
                                else {
                                    continue;
                                };
                                let (status, why) = if para_cites && phrase_ok {
                                    let st = if vs <= cs {
                                        RStatus::Within
                                    } else {
                                        RStatus::Exceeds
                                    };
                                    (st, "같은 조·항을 인용하고 위임 문구(「…으로 정하는 X」)를 되받는 항의 같은 단위 수".to_string())
                                } else if para_cites {
                                    (
                                        RStatus::Unclear,
                                        "같은 조를 인용하지만 위임 문구를 되받지 않는 항"
                                            .to_string(),
                                    )
                                } else {
                                    (
                                        RStatus::Unclear,
                                        "같은 조를 인용한 조의 다른 항".to_string(),
                                    )
                                };
                                out.push(RangeCheck {
                                    scale_exp: scale,
                                    cap_scaled: cs,
                                    value: Some(f.value),
                                    value_scaled: Some(vs),
                                    value_ev: Some(Evidence::of(ld, l)),
                                    status,
                                    why,
                                    ..base.clone()
                                });
                            }
                        }
                    }
                }
                if found == 0 {
                    let why = if lowers.is_empty() {
                        "같은 가족의 아래 법령을 정하지 않은 문서(시행령이 대통령령에 맡김 등)"
                            .to_string()
                    } else {
                        format!(
                            "아래 법령({})에서 이 조를 인용하며 같은 단위 수를 담은 곳을 못 찾음",
                            lowers.join(", ")
                        )
                    };
                    out.push(RangeCheck { why, ..base });
                }
            }
        }
    }
    out
}
