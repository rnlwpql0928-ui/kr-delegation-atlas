//! 실제 원 응답 사본(`tests\data`)으로 전체 길을 돈다: 읽기 → 뽑기 → 바이트.
use lawpro_values::pipeline::{extract, load, render, sha256_hex, Inputs, Outputs};
use std::path::Path;

fn run() -> (Inputs, Outputs) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let inp = load(&dir).unwrap_or_else(|e| panic!("load: {e}"));
    let out = extract(&inp);
    (inp, out)
}

#[test]
fn central_bounds_84_85_have_21_items_each() {
    let (_, o) = run();
    let b84: Vec<_> = o
        .bounds
        .iter()
        .filter(|b| b.chain_id.starts_with("009419_84_1_i"))
        .collect();
    let b85: Vec<_> = o
        .bounds
        .iter()
        .filter(|b| b.chain_id.starts_with("009419_85_1_i"))
        .collect();
    assert_eq!((b84.len(), b85.len()), (21, 21), "84={b84:?}");
    assert!(b84.iter().all(|b| b.op == "le"));
    assert!(b85.iter().all(|b| b.op == "between"));
    let i1 = b84
        .iter()
        .find(|b| b.chain_id == "009419_84_1_i1")
        .unwrap_or_else(|| panic!("i1"));
    assert_eq!(i1.upper_node_id, "KR:decree:009419:20261203#84-1-1");
    assert_eq!(
        (i1.key.as_str(), i1.hi_num, i1.hi_den),
        ("제1종전용주거지역", Some(50), Some(100))
    );
    let i7 = b85
        .iter()
        .find(|b| b.chain_id == "009419_85_1_i7")
        .unwrap_or_else(|| panic!("i7"));
    assert_eq!((i7.lo_num, i7.hi_num), (Some(200), Some(1500)));
}

#[test]
fn parking_and_tax_upper_nodes() {
    let (inp, o) = run();
    let park = inp
        .chains
        .iter()
        .find(|c| c.target.article == "9")
        .unwrap_or_else(|| panic!("park"));
    assert_eq!(park.upper_node_id, "KR:act:001814:20260828#9-3");
    assert_eq!(park.chain_id, "001814_9_2");
    let b = o
        .bounds
        .iter()
        .find(|b| b.chain_id == park.chain_id)
        .unwrap_or_else(|| panic!("bound"));
    assert_eq!(
        (b.op.as_str(), b.hi_num, b.hi_den),
        ("le", Some(4), Some(1))
    );
    let t111 = inp
        .chains
        .iter()
        .find(|c| c.target.article == "111")
        .unwrap_or_else(|| panic!("111"));
    assert_eq!(t111.upper_node_id, "KR:act:001649:20260701#111-3");
    for c in &inp.chains {
        if !c.csv_upper_node_id.is_empty() {
            assert_eq!(c.upper_node_id, c.csv_upper_node_id, "{}", c.chain_id);
        }
    }
}

#[test]
fn parking_values_from_real_ordinance() {
    let (_, o) = run();
    let v: Vec<_> = o
        .values
        .iter()
        .filter(|v| v.ordin_seq == "2112919")
        .collect();
    assert!(!v.is_empty(), "no parking values for 2112919");
    assert!(
        v.iter()
            .all(|r| r.chain_id == "001814_9_2" && (r.num, r.den) == (4, 1)),
        "{v:?}"
    );
}

#[test]
fn tax_values_from_real_ordinances() {
    let (_, o) = run();
    let has = |seq: &str, chain_tail: &str, num: u64, den: u64, op: &str| {
        o.values.iter().any(|v| {
            v.ordin_seq == seq
                && v.chain_id.ends_with(chain_tail)
                && (v.num, v.den) == (num, den)
                && v.note.contains(&format!("op={op}"))
        })
    };
    assert!(has("1592305", "_81_1", 50, 100, "add"));
    assert!(has("1596007", "_81_1", 150, 100, "of"));
    assert!(has("1718241", "_111_1", 80, 100, "of"));
}

#[test]
fn every_quote_is_contiguous_part_of_site_text() {
    let (inp, o) = run();
    for v in &o.values {
        assert!(!v.quote.is_empty());
        assert_eq!(v.quote_sha256, sha256_hex(v.quote.as_bytes()));
        let doc = inp
            .docs
            .iter()
            .find(|d| d.seq == v.ordin_seq)
            .unwrap_or_else(|| panic!("doc {}", v.ordin_seq));
        let node = doc
            .nodes
            .iter()
            .find(|n| n.id == v.site)
            .unwrap_or_else(|| panic!("site {}", v.site));
        assert!(
            node.text.contains(&v.quote),
            "quote not in node {}: {}",
            v.site,
            v.quote
        );
        assert_eq!(v.read_by, "machine");
        for w in ["위반", "적법"] {
            assert!(!v.note.contains(w));
        }
    }
}

#[test]
fn same_input_same_bytes() {
    let (_, o1) = run();
    let (_, o2) = run();
    let r1 = render(&o1).unwrap_or_else(|e| panic!("render: {e}"));
    let r2 = render(&o2).unwrap_or_else(|e| panic!("render: {e}"));
    assert_eq!(r1, r2);
}
