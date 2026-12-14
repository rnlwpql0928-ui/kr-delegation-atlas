//! 받은 원문으로 맞대기.
//! (1) 자치법규 HTML 조 글 ↔ 같은 조례의 MCP JSON `조문[].내용` (허용 차이 W·Q·I만)
//! (2) 블록 글 불변식: 잘라 낸 노드 글을 문서 순서대로 구분 글자 없이 이으면 조 블록 글과 같다
//! (3) 중앙 법령 파서 ↔ law-atlas 그래프(같은 법령·같은 판 010820 / 291415_20261020)
use lawpro_ordin::compare::{
    classify, drop_angle, img_tokens, mcp_articles, straight_quotes, strip_ws,
};
use lawpro_ordin::{central::parse_central, ordin::parse_ordin, read_jsonl, sha256};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

fn fx(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn read(name: &str) -> String {
    fs::read_to_string(fx(name)).expect("fixture")
}

const DOC: &str = "KR:ordin:0000000:1:20250101";

/// 정규화(W·Q·I)한 두 글의 첫 차이 자리와 앞뒤 글.
fn first_diff(html: &str, mcp: &str) -> String {
    let a: Vec<char> = straight_quotes(&strip_ws(html)).chars().collect();
    let b: Vec<char> = straight_quotes(&strip_ws(&img_tokens(mcp)))
        .chars()
        .collect();
    let i = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let s = i.saturating_sub(15);
    let cut = |v: &[char]| {
        v[s.min(v.len())..(i + 40).min(v.len())]
            .iter()
            .collect::<String>()
    };
    format!(
        "@{i} len {}/{} html=[{}] mcp=[{}]",
        a.len(),
        b.len(),
        cut(&a),
        cut(&b)
    )
}

#[test]
fn html_article_text_matches_mcp_json() {
    let mut bad = Vec::new();
    for (html, json) in [
        ("ordin_2112919.html", "mcp_2112919.json"),
        ("ordin_2187433.html", "mcp_2187433.json"),
    ] {
        let parsed = parse_ordin(&read(html), DOC, "body.html").expect("parse");
        let mcp = mcp_articles(&read(json)).expect("mcp");
        let mine: BTreeMap<&str, &str> = parsed
            .full
            .iter()
            .map(|(l, t)| (l.as_str(), t.as_str()))
            .collect();
        let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
        for (label, text) in &mcp {
            let c = match mine.get(label.as_str()) {
                Some(h) => classify(h, text),
                None => "missing_in_html",
            };
            *classes.entry(c).or_default() += 1;
            if c == "other" || c == "missing_in_html" {
                let h = mine.get(label.as_str()).copied().unwrap_or("");
                println!("  MCP차이 {html} {label} {}", first_diff(h, text));
                bad.push(format!("{html} {label}"));
            }
        }
        println!(
            "MCP맞대기 {html}: html_articles={} mcp_articles={} classes={classes:?}",
            mine.len(),
            mcp.len()
        );
        if mine.len() != mcp.len() {
            bad.push(format!("{html}: 조 수 {} != {}", mine.len(), mcp.len()));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn node_texts_concatenate_to_block() {
    for html in ["ordin_2112919.html", "ordin_2187433.html"] {
        let parsed = parse_ordin(&read(html), DOC, "body.html").expect("parse");
        let mut checked = 0;
        for art in parsed.nodes.iter().filter(|n| n["kind"] == "article") {
            let id = art["id"].as_str().expect("id");
            let prefix = format!("{id}-");
            let mut parts: Vec<(u64, usize, &str)> = parsed
                .nodes
                .iter()
                .filter(|n| {
                    n["id"]
                        .as_str()
                        .is_some_and(|x| x == id || x.starts_with(&prefix))
                })
                .map(|n| {
                    let x = n["id"].as_str().unwrap_or("");
                    (
                        n["source"]["p_index"].as_u64().unwrap_or(0),
                        x.matches('-').count(),
                        n["text"].as_str().unwrap_or(""),
                    )
                })
                .collect();
            parts.sort_by_key(|p| (p.0, p.1));
            let joined: String = parts.iter().map(|p| p.2).collect();
            assert_eq!(
                parsed.blocks.get(id).map(String::as_str),
                Some(joined.as_str()),
                "{html} {id}"
            );
            assert_eq!(
                art["block_sha256"].as_str(),
                Some(sha256(joined.as_bytes()).as_str())
            );
            checked += 1;
        }
        let kinds = parsed
            .nodes
            .iter()
            .fold(BTreeMap::<String, usize>::new(), |mut m, n| {
                *m.entry(n["kind"].as_str().unwrap_or("").to_owned())
                    .or_default() += 1;
                m
            });
        println!(
            "블록불변식 {html}: articles={checked} nodes={} kinds={kinds:?} unparsed={}",
            parsed.nodes.len(),
            parsed.unparsed.len()
        );
        for u in &parsed.unparsed {
            println!("  unparsed {u}");
        }
        assert!(checked >= 37, "{html}: {checked}");
    }
}

#[test]
fn central_parser_matches_law_atlas_graph_same_version() {
    let parsed = parse_central(
        &read("central_291415_20261020.html"),
        "rule",
        "010820",
        "20261020",
        "291415_20261020.html",
    )
    .expect("central");
    let gold = read_jsonl(&fx("lawatlas_nodes_010820_291415.jsonl")).expect("gold");
    let mine: BTreeMap<&str, &Value> = parsed
        .nodes
        .iter()
        .filter_map(|n| Some((n["id"].as_str()?, n)))
        .collect();
    let theirs: BTreeMap<&str, &Value> = gold
        .iter()
        .filter_map(|n| Some((n["id"].as_str()?, n)))
        .collect();
    let only_mine: Vec<&&str> = mine.keys().filter(|k| !theirs.contains_key(**k)).collect();
    let only_theirs: Vec<&&str> = theirs.keys().filter(|k| !mine.contains_key(**k)).collect();
    assert!(
        only_mine.is_empty() && only_theirs.is_empty(),
        "{only_mine:?} / {only_theirs:?}"
    );
    let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
    let mut bad = Vec::new();
    for (id, g) in &theirs {
        if g["kind"] == "law" || g["kind"] == "article" {
            continue;
        }
        let a = mine[id]["text"].as_str().unwrap_or("");
        let b = g["text"].as_str().unwrap_or("");
        let norm = |s: &str| straight_quotes(&strip_ws(s));
        let c = if a == b {
            "exact"
        } else if strip_ws(a) == strip_ws(b) {
            "W"
        } else if norm(a) == norm(b) {
            "Q"
        } else if norm(&drop_angle(a)) == norm(&drop_angle(b)) {
            "D"
        } else {
            "other"
        };
        *classes.entry(c).or_default() += 1;
        if c == "other" {
            bad.push((id.to_string(), a.to_owned(), b.to_owned()));
        }
    }
    println!(
        "중앙맞대기 010820/291415_20261020: common={} classes={classes:?}",
        mine.len()
    );
    assert!(bad.is_empty(), "{bad:#?}");
    assert!(
        parsed
            .nodes
            .iter()
            .all(|n| n["kind"] == "law" || n["status"].is_string())
    );
}
