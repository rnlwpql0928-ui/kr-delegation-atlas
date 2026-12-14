//! 원본: kr-law-atlas/tools/lawgen/src/parse.rs (parse_html·node·Build·Article·class_depth를 베낌).
//! 바꾼 점: 종류를 act/decree/rule/const로 바로 받고, MST 대신 법령ID(lsId)·시행일(efYd)을 확인하며,
//! 조 아래 노드에도 `status`(inForce/deleted)를 붙인다. 그 밖의 칸·id·글·해시는 lawgen과 같다.
//! 조문 블록 글 = 머리 줄, 그다음 문서 순서대로 항·호·목·세목 글, LF로 잇고 끝 줄바꿈 없음(law-atlas 규칙).
use crate::html::{Line, diag, scan};
use crate::mark::{article_stem, deleted, deletion_range, designation};
use crate::{Result, digits, sha256, write_json, write_jsonl};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

fn node(
    id: &str,
    kind: &str,
    parent: Option<&str>,
    label: &str,
    text: &str,
    line: &Line,
    file: &str,
) -> Value {
    let visible = text.trim_start();
    let body = designation(visible)
        .and_then(|(_, _, mark)| visible.strip_prefix(&mark))
        .unwrap_or(visible);
    json!({"id":id,"kind":kind,"parent":parent,"label":label,"text":text,
        "web_text_sha256":sha256(text.as_bytes()),"chars":text.chars().count(),
        "deleted":deleted(body),
        "web_links":line.links,"images":line.images,
        "source":{"file":file,"p_index":line.index}})
}

#[derive(Debug)]
pub struct Parsed {
    pub nodes: Vec<Value>,
    pub blocks: BTreeMap<String, String>,
    pub addenda: Vec<Value>,
    pub headings: Vec<Value>,
    pub diagnostics: Vec<Value>,
    pub meta: Value,
}

impl Parsed {
    pub fn write(&self, out: &Path) -> Result<()> {
        write_jsonl(&out.join("nodes.jsonl"), &self.nodes)?;
        write_jsonl(&out.join("addenda.jsonl"), &self.addenda)?;
        write_jsonl(&out.join("headings.jsonl"), &self.headings)?;
        write_jsonl(&out.join("diagnostics.jsonl"), &self.diagnostics)?;
        write_json(&out.join("meta.json"), &self.meta)
    }
}

struct Article {
    id: String,
    index: usize,
    lines: Vec<String>,
    notes: Vec<String>,
    parents: [Option<String>; 5],
}

struct Build {
    rows: Vec<Value>,
    ids: BTreeMap<String, usize>,
    blocks: BTreeMap<String, String>,
    diagnostics: Vec<Value>,
}

impl Build {
    fn unique(&mut self, base: &str, p: usize) -> String {
        let n = self.ids.entry(base.to_owned()).or_default();
        *n += 1;
        if *n == 1 {
            base.to_owned()
        } else {
            diag(&mut self.diagnostics, "duplicate_designation", p, base);
            format!("{base}~{n}")
        }
    }
    fn close(&mut self, article: Option<Article>) {
        if let Some(a) = article {
            let moved = a.lines.len() == 1
                && self.rows[a.index]["text"] == self.rows[a.index]["label"]
                && a.notes
                    .iter()
                    .any(|n| n.starts_with("[종전 제") && n.contains("이동"));
            self.rows[a.index]["status"] = json!(if moved {
                "moved"
            } else if self.rows[a.index]["deleted"] == true {
                "deleted"
            } else {
                "inForce"
            });
            if moved {
                self.rows.retain(|n| {
                    !(n["parent"] == a.id.as_str() && n["kind"] == "paragraph" && n["text"] == "")
                });
            }
            let block = a.lines.join("\n");
            self.rows[a.index]["web_block_sha256"] = json!(sha256(block.as_bytes()));
            self.rows[a.index]["notes"] = json!(a.notes);
            self.blocks.insert(a.id, block);
        }
    }
    fn child(
        &mut self,
        a: &mut Article,
        marker: (usize, &str, &str),
        text: &str,
        line: &Line,
        file: &str,
    ) {
        let (depth, n, label) = marker;
        let parent = if depth == 1 {
            a.id.clone()
        } else if let Some(parent) = &a.parents[depth - 2] {
            parent.clone()
        } else {
            diag(&mut self.diagnostics, "missing_parent", line.index, text);
            a.parents[..depth - 1]
                .iter()
                .rev()
                .find_map(Clone::clone)
                .unwrap_or_else(|| a.id.clone())
        };
        let id = self.unique(&format!("{parent}-{n}"), line.index);
        let kind = ["paragraph", "item", "subitem", "subsubitem", "subsubitem"][depth - 1];
        self.rows
            .push(node(&id, kind, Some(&parent), label, text, line, file));
        a.parents[depth - 1] = Some(id);
        for p in &mut a.parents[depth..] {
            *p = None;
        }
    }
}

fn class_depth(class: &str) -> Option<usize> {
    match class {
        "pty1_de2_1" => Some(1),
        "pty1_de2h" => Some(2),
        "pty1_de3" => Some(3),
        "pty1_de4_1" => Some(4),
        _ => None,
    }
}

/// 중앙 법령 웹 본문(`lsInfoR.do`) → 노드. `kind`는 act·decree·rule·const, `law_id`가 비어 있지 않으면 HTML `lsId`와 같아야 한다.
pub fn parse_central(html: &str, kind: &str, law_id: &str, ef: &str, file: &str) -> Result<Parsed> {
    if !matches!(kind, "const" | "act" | "decree" | "rule") {
        return Err(format!("unsupported kind: {kind} (act|decree|rule|const)").into());
    }
    let doc = scan(html)?;
    let input = |k: &str| doc.inputs.get(k).cloned().unwrap_or_default();
    let (id, name, mst, doc_ef) = (input("lsId"), input("lsNm"), input("lsiSeq"), input("efYd"));
    if !digits(&id) || ef.len() != 8 || !digits(ef) {
        return Err("missing/invalid law ID (lsId) or effective date".into());
    }
    if !law_id.is_empty() && law_id != id {
        return Err(format!("HTML lsId {id} does not match --law-id {law_id}").into());
    }
    if !doc_ef.is_empty() && doc_ef != ef {
        return Err(format!("HTML efYd {doc_ef} does not match --ef-yd {ef}").into());
    }
    let law = format!("KR:{kind}:{id}:{ef}");
    let mut b = Build {
        rows: vec![node(&law, "law", None, &name, "", &Line::default(), file)],
        ids: BTreeMap::new(),
        blocks: BTreeMap::new(),
        diagnostics: doc.diagnostics,
    };
    let mut article: Option<Article> = None;
    let mut headings = Vec::new();
    let mut addenda = Vec::new();
    let lines = doc.lines.into_iter().filter(|p| {
        p.lawcon
            || p.class
                .split_ascii_whitespace()
                .any(|c| c == "gtit" || c.starts_with("pty3"))
    });
    for p in lines {
        if p.class == "gtit" {
            headings.push(json!({"text":p.text,"data_joidfull":p.data_jo,"source":{"file":file,"p_index":p.index}}));
            continue;
        }
        if p.class.starts_with("pty3") {
            b.close(article.take());
            addenda.push(json!({"text":p.text,"class":p.class,"web_links":p.links,"images":p.images,"source":{"file":file,"p_index":p.index}}));
            continue;
        }
        if !p.lawcon || p.text.is_empty() {
            continue;
        }
        if p.class == "pty1_p4" || !p.jo.is_empty() {
            b.close(article.take());
            let (stem, label, title, head_label) = article_stem(&p)?;
            let expected = stem.replace('_', ":");
            let expected = if expected.contains(':') {
                expected
            } else {
                format!("{expected}:0")
            };
            if (!p.anchor.is_empty() && p.anchor != format!("J{expected}"))
                || (!p.jo.is_empty() && !p.jo.starts_with(&format!("{expected}:")))
            {
                diag(
                    &mut b.diagnostics,
                    "article_designation_mismatch",
                    p.index,
                    &p.text,
                );
            }
            let suffix = p
                .text
                .strip_prefix(&head_label)
                .ok_or_else(|| format!("heading prefix mismatch at p {}", p.index))?
                .trim_start();
            if let Some((first, last)) = deletion_range(&stem, suffix) {
                diag(
                    &mut b.diagnostics,
                    "deleted_article_range",
                    p.index,
                    &p.text,
                );
                for k in first..=last {
                    let id = b.unique(&format!("{law}#{k}"), p.index);
                    let mut n = node(
                        &id,
                        "article",
                        Some(&law),
                        &format!("제{k}조"),
                        &p.text,
                        &p,
                        file,
                    );
                    n["title"] = json!("");
                    n["deleted"] = json!(true);
                    n["status"] = json!("deleted");
                    n["web_block_sha256"] = json!(sha256(p.text.as_bytes()));
                    n["notes"] = json!([]);
                    n["range_source"] = json!(format!("{first}-{last}"));
                    b.rows.push(n);
                    b.blocks.insert(id, p.text.clone());
                }
                continue;
            }
            let leading = designation(suffix).filter(|(depth, _, _)| *depth == 1);
            let head = if leading.is_some() {
                head_label.as_str()
            } else {
                p.text.as_str()
            };
            let id = b.unique(&format!("{law}#{stem}"), p.index);
            let mut head_line = p.clone();
            if leading.is_some() {
                head_line.links.clear();
                head_line.images.clear();
            }
            let mut n = node(&id, "article", Some(&law), &label, head, &head_line, file);
            n["title"] = json!(title);
            n["deleted"] = json!(deleted(suffix));
            let index = b.rows.len();
            b.rows.push(n);
            let mut a = Article {
                id,
                index,
                lines: vec![head.to_owned()],
                notes: vec![],
                parents: Default::default(),
            };
            if let Some((_, num, mark)) = leading {
                a.lines.push(suffix.to_owned());
                b.child(&mut a, (1, &num, &mark), suffix, &p, file);
            } else {
                b.child(&mut a, (1, "0", "본문"), suffix, &p, file);
            }
            article = Some(a);
            continue;
        }
        let Some(a) = article.as_mut() else {
            diag(&mut b.diagnostics, "orphan_line", p.index, &p.text);
            continue;
        };
        if p.class == "pty1_de2"
            && p.text.starts_with('[')
            && p.text.ends_with(']')
            && !p.text.starts_with("[그림:")
        {
            a.notes.push(p.text);
            continue;
        }
        a.lines.push(p.text.clone());
        if let Some((depth, num, mark)) = designation(&p.text) {
            if class_depth(&p.class) != Some(depth)
                && !(depth == 5 && class_depth(&p.class) == Some(4))
            {
                diag(
                    &mut b.diagnostics,
                    "class_designation_mismatch",
                    p.index,
                    &format!("{}: {}", p.class, p.text),
                );
            }
            b.child(a, (depth, &num, &mark), &p.text, &p, file);
        } else {
            diag(
                &mut b.diagnostics,
                "unrecognized_designation",
                p.index,
                &p.text,
            );
        }
    }
    b.close(article);
    for r in &mut b.rows {
        let k = r["kind"].as_str().unwrap_or("");
        if k != "law" && k != "article" {
            let gone = r["deleted"] == true;
            r["status"] = json!(if gone { "deleted" } else { "inForce" });
        }
    }
    b.rows
        .sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let meta = json!({"law_id":id,"law_name":name,"kind":kind,"mst":mst,"ef_yd":ef,"id":law,
        "articles":b.blocks.len(),"nodes":b.rows.len(),"diagnostics":b.diagnostics.len(),
        "headings":headings.len(),"addenda":addenda.len(),"block_rule":"lf_join (law-atlas SPEC 웹 정본 글)"});
    Ok(Parsed {
        nodes: b.rows,
        blocks: b.blocks,
        addenda,
        headings,
        diagnostics: b.diagnostics,
        meta,
    })
}
