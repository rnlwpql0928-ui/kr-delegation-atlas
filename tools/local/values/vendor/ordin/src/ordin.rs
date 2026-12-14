//! 자치법규 본문 HTML(`ordinInfoR.do`) → 조·항·호·목 노드.
//!
//! - 조 블록 글(spec/record.md §7): 잘라 낸 노드 글을 문서 순서대로 **구분 글자 없이** 이은 글.
//!   조 머리 줄 「제N조(제목)」 뒤 공백은 조 노드 글 끝에 남겨, 이은 글이 원래 줄과 같게 한다.
//! - [제목개정 …]·〔본조신설 …〕 같은 꺾쇠 주석 줄은 블록 글에 넣지 않고 조 `notes`에 담는다(law-atlas SPEC 「웹 정본 글」과 같은 자리).
//! - 그림만 있는 줄([그림:N])은 바로 앞 노드 글에 잇는다. 1)·가) 같은 4단 이하 번호 줄도 앞 노드 글에 잇고 `unparsed`에 적는다.
//! - 번호를 못 읽은 줄·부모 없는 번호·겹친 번호가 있는 조는 조 노드만 만들고(글 = 블록 전체) `unparsed`에 적는다. 번호를 지어내지 않는다.
//! - 항 없이 바로 호가 오면 항 0(빈 글)을 둔다(spec/ids.md §4 「번호가 없는 조의 글은 항 0」).
use crate::html::{Document, Line, diag, normalize, scan};
use crate::mark::{article_stem, deleted_ordin, designation};
use crate::{Result, digits, sha256};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// 인용을 찾을 글 조각(노드 하나의 글). 문서 순서로 쌓는다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frag {
    pub node: String,
    /// 조 번호 줄기("8_2").
    pub article: String,
    /// 이 조각이 속한 항 번호(조 노드 자신이면 None).
    pub para: Option<String>,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct OrdinParsed {
    pub title: String,
    pub nodes: Vec<Value>,
    pub blocks: BTreeMap<String, String>,
    /// (조 표시 「제4조의2」, 주석 줄까지 넣은 조 글) — MCP `조문[].내용`과 맞대기용.
    pub full: Vec<(String, String)>,
    pub frags: Vec<Frag>,
    pub unparsed: Vec<Value>,
    pub diagnostics: Vec<Value>,
    pub addenda: usize,
    pub headings: usize,
}

enum Piece {
    Child {
        depth: usize,
        num: String,
        mark: String,
        text: String,
        p: usize,
    },
    Cont {
        text: String,
    },
    Note {
        text: String,
    },
    Bad {
        text: String,
        p: usize,
        reason: &'static str,
    },
}

impl Piece {
    fn text(&self) -> &str {
        match self {
            Piece::Child { text, .. }
            | Piece::Cont { text }
            | Piece::Note { text }
            | Piece::Bad { text, .. } => text,
        }
    }
}

struct Art {
    id: String,
    stem: String,
    label: String,
    title: String,
    head: String,
    p: usize,
    pieces: Vec<Piece>,
}

struct Draft {
    id: String,
    kind: &'static str,
    parent: String,
    label: String,
    text: String,
    p: usize,
    para: Option<String>,
}

/// (만든 노드, 앞 노드에 이은 4단 이하 줄, 조 머리 뒤에 바로 이은 그림 줄)
type Built = (Vec<Draft>, Vec<(usize, String)>, String);
/// (이유, 줄 번호, 줄 글)
type Failure = (&'static str, usize, String);

/// 꺾쇠 주석 줄: 「[제목개정 …]」「〔본조신설 …〕」「[전문신설, 2014. 5. 14.] <신설 2025.2.28.>」처럼
/// [ 또는 〔로 시작하고, 끝의 <…>·〈…〉 개정 표시를 떼면 ] 또는 〕로 끝난다.
fn is_note(t: &str) -> bool {
    if !(t.starts_with('[') || t.starts_with('〔')) || t.starts_with("[그림:") {
        return false;
    }
    let mut rest = t.trim_end();
    while let Some(r) = rest.strip_suffix(['>', '〉']) {
        match r.rfind(['<', '〈']) {
            Some(i) => rest = r[..i].trim_end(),
            None => break,
        }
    }
    rest.ends_with(']') || rest.ends_with('〕')
}

fn is_image_only(t: &str) -> bool {
    let mut rest = t.trim();
    if rest.is_empty() {
        return false;
    }
    while let Some(r) = rest.strip_prefix("[그림:") {
        let Some(close) = r.find(']') else {
            return false;
        };
        if !digits(&r[..close]) {
            return false;
        }
        rest = r[close + 1..].trim_start();
    }
    rest.is_empty()
}

fn classify(p: &Line) -> Piece {
    let t = p.text.as_str();
    if is_note(t) {
        return Piece::Note { text: t.to_owned() };
    }
    if is_image_only(t) {
        return Piece::Cont { text: t.to_owned() };
    }
    match designation(t) {
        Some((depth, num, mark)) => Piece::Child {
            depth,
            num,
            mark,
            text: t.to_owned(),
            p: p.index,
        },
        None => Piece::Bad {
            text: t.to_owned(),
            p: p.index,
            reason: "unrecognized_line",
        },
    }
}

fn start_article(
    p: &Line,
    doc_id: &str,
    diags: &mut Vec<Value>,
) -> std::result::Result<Art, &'static str> {
    let (stem, label, title, head_label) = article_stem(p).map_err(|_| "no_article_heading")?;
    let suffix = p
        .text
        .strip_prefix(head_label.as_str())
        .ok_or("heading_prefix_mismatch")?;
    let rest = suffix.trim_start();
    let head = p.text[..p.text.len() - rest.len()].to_owned();
    let expected = {
        let e = stem.replace('_', ":");
        if e.contains(':') { e } else { format!("{e}:0") }
    };
    if !p.jo.is_empty() && p.jo != expected {
        diag(diags, "article_designation_mismatch", p.index, &p.text);
    }
    let mut pieces = Vec::new();
    if !rest.is_empty() {
        pieces.push(match designation(rest) {
            Some((depth, num, mark)) => Piece::Child {
                depth,
                num,
                mark,
                text: rest.to_owned(),
                p: p.index,
            },
            None => Piece::Child {
                depth: 1,
                num: "0".to_owned(),
                mark: "본문".to_owned(),
                text: rest.to_owned(),
                p: p.index,
            },
        });
    }
    Ok(Art {
        id: format!("{doc_id}#{stem}"),
        stem,
        label,
        title,
        head,
        p: p.index,
        pieces,
    })
}

fn build(a: &Art) -> std::result::Result<Built, Failure> {
    let mut drafts: Vec<Draft> = Vec::new();
    let mut parents: [Option<usize>; 3] = [None, None, None];
    let mut seen = BTreeSet::new();
    let mut merged = Vec::new();
    let mut head_extra = String::new();
    for pc in &a.pieces {
        match pc {
            Piece::Note { .. } => {}
            Piece::Bad { text, p, reason } => return Err((*reason, *p, text.clone())),
            Piece::Cont { text } => match drafts.last_mut() {
                Some(d) => d.text.push_str(text),
                None => head_extra.push_str(text),
            },
            Piece::Child {
                depth,
                num,
                mark,
                text,
                p,
            } => {
                let depth = *depth;
                if depth >= 4 {
                    match drafts.last_mut() {
                        Some(d) => d.text.push_str(text),
                        None => return Err(("missing_parent", *p, text.clone())),
                    }
                    merged.push((*p, text.clone()));
                    continue;
                }
                let (parent_id, para) = if depth == 1 {
                    (a.id.clone(), Some(num.clone()))
                } else if let Some(ix) = parents[depth - 2] {
                    (drafts[ix].id.clone(), drafts[ix].para.clone())
                } else if depth == 2 && drafts.is_empty() {
                    let id = format!("{}-0", a.id);
                    seen.insert(id.clone());
                    drafts.push(Draft {
                        id: id.clone(),
                        kind: "paragraph",
                        parent: a.id.clone(),
                        label: "본문".to_owned(),
                        text: String::new(),
                        p: *p,
                        para: Some("0".to_owned()),
                    });
                    parents[0] = Some(drafts.len() - 1);
                    (id, Some("0".to_owned()))
                } else {
                    return Err(("missing_parent", *p, text.clone()));
                };
                let id = format!("{parent_id}-{num}");
                if !seen.insert(id.clone()) {
                    return Err(("duplicate_designation", *p, text.clone()));
                }
                drafts.push(Draft {
                    id,
                    kind: ["paragraph", "item", "subitem"][depth - 1],
                    parent: parent_id,
                    label: mark.clone(),
                    text: text.clone(),
                    p: *p,
                    para,
                });
                parents[depth - 1] = Some(drafts.len() - 1);
                for q in parents.iter_mut().skip(depth) {
                    *q = None;
                }
            }
        }
    }
    Ok((drafts, merged, head_extra))
}

fn node_json(
    id: &str,
    kind: &str,
    parent: Option<&str>,
    label: &str,
    text: &str,
    src: (&str, usize),
    deleted: bool,
) -> Value {
    json!({"id":id,"kind":kind,"parent":parent,"label":label,"text":text,
        "text_sha256":sha256(text.as_bytes()),"chars":text.chars().count(),
        "deleted":deleted,"status":if deleted {"deleted"} else {"inForce"},
        "source":{"file":src.0,"p_index":src.1}})
}

fn close(a: Art, doc_id: &str, file: &str, out: &mut OrdinParsed) {
    let full: String = std::iter::once(a.head.as_str())
        .chain(a.pieces.iter().map(Piece::text))
        .collect();
    out.full.push((a.label.clone(), full));
    let notes: Vec<&str> = a
        .pieces
        .iter()
        .filter_map(|pc| match pc {
            Piece::Note { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    match build(&a) {
        Ok((drafts, merged, extra)) => {
            for (p, text) in merged {
                out.unparsed.push(json!({"article":a.id,"reason":"deep_designation_merged","p_index":p,"text":text}));
            }
            let art_text = format!("{}{}", a.head, extra);
            let mut block = art_text.clone();
            for d in &drafts {
                block.push_str(&d.text);
            }
            let p0 = format!("{}-0", a.id);
            let art_deleted = drafts
                .iter()
                .find(|d| d.id == p0)
                .is_some_and(|d| deleted_ordin(&d.text));
            let mut n = node_json(
                &a.id,
                "article",
                Some(doc_id),
                &a.label,
                &art_text,
                (file, a.p),
                art_deleted,
            );
            n["title"] = json!(a.title);
            n["block_sha256"] = json!(sha256(block.as_bytes()));
            n["notes"] = json!(notes);
            out.nodes.push(n);
            // 조 머리 「제N조(제목)」는 인용이 아니다(자기 자신을 가리키는 선이 생긴다). 머리 뒤 글만 찾는다.
            out.frags.push(Frag {
                node: a.id.clone(),
                article: a.stem.clone(),
                para: None,
                text: extra,
            });
            for d in drafts {
                let body = d.text.trim_start();
                let body = body.strip_prefix(d.label.as_str()).unwrap_or(body);
                let gone = deleted_ordin(body);
                out.nodes.push(node_json(
                    &d.id,
                    d.kind,
                    Some(&d.parent),
                    &d.label,
                    &d.text,
                    (file, d.p),
                    gone,
                ));
                out.frags.push(Frag {
                    node: d.id,
                    article: a.stem.clone(),
                    para: d.para,
                    text: d.text,
                });
            }
            out.blocks.insert(a.id, block);
        }
        Err((reason, p, text)) => {
            let all: String = std::iter::once(a.head.as_str())
                .chain(
                    a.pieces
                        .iter()
                        .filter(|pc| !matches!(pc, Piece::Note { .. }))
                        .map(Piece::text),
                )
                .collect();
            out.unparsed
                .push(json!({"article":a.id,"reason":reason,"p_index":p,"text":text}));
            let mut n = node_json(
                &a.id,
                "article",
                Some(doc_id),
                &a.label,
                &all,
                (file, a.p),
                false,
            );
            n["title"] = json!(a.title);
            n["block_sha256"] = json!(sha256(all.as_bytes()));
            n["notes"] = json!(notes);
            out.nodes.push(n);
            out.frags.push(Frag {
                node: a.id.clone(),
                article: a.stem.clone(),
                para: None,
                text: all.get(a.head.len()..).unwrap_or("").to_owned(),
            });
            out.blocks.insert(a.id, all);
        }
    }
}

pub fn doc_title(doc: &Document) -> String {
    match doc.inputs.get("ordinNm") {
        Some(t) if !t.trim().is_empty() => t.trim().to_owned(),
        _ => normalize(&doc.h2),
    }
}

pub fn parse_ordin(html: &str, doc_id: &str, file: &str) -> Result<OrdinParsed> {
    let doc = scan(html)?;
    Ok(parse_doc(&doc, doc_id, file))
}

pub fn parse_doc(doc: &Document, doc_id: &str, file: &str) -> OrdinParsed {
    let mut out = OrdinParsed {
        title: doc_title(doc),
        ..Default::default()
    };
    out.nodes.push(
        json!({"id":doc_id,"kind":"law","parent":null,"label":out.title,"text":"",
        "text_sha256":sha256(b""),"chars":0,"deleted":false,"status":"inForce",
        "source":{"file":file,"p_index":0}}),
    );
    let mut art: Option<Art> = None;
    let mut seen = BTreeSet::new();
    for p in &doc.lines {
        if !p.lawcon {
            if p.class
                .split_ascii_whitespace()
                .any(|c| c.starts_with("pty3"))
            {
                out.addenda += 1;
            }
            if p.class.split_ascii_whitespace().any(|c| c == "gtit") {
                out.headings += 1;
            }
            continue;
        }
        if p.text.is_empty() {
            continue;
        }
        if p.class == "pty1_p2" || p.class == "pty1_p4" || !p.jo.is_empty() {
            if let Some(a) = art.take() {
                close(a, doc_id, file, &mut out);
            }
            match start_article(p, doc_id, &mut out.diagnostics) {
                Ok(a) if seen.insert(a.id.clone()) => art = Some(a),
                Ok(a) => out.unparsed.push(json!({"article":a.id,"reason":"duplicate_article","p_index":p.index,"text":p.text})),
                Err(reason) => out.unparsed.push(json!({"article":null,"reason":reason,"p_index":p.index,"text":p.text})),
            }
            continue;
        }
        match art.as_mut() {
            Some(a) => a.pieces.push(classify(p)),
            None => out.unparsed.push(
                json!({"article":null,"reason":"orphan_line","p_index":p.index,"text":p.text}),
            ),
        }
    }
    if let Some(a) = art.take() {
        close(a, doc_id, file, &mut out);
    }
    out.nodes
        .sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    out
}
