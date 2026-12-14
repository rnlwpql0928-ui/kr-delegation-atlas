//! 실제 원문 판정 시험.
//!
//! 문구는 `tests/data/real_wordings.json`에 받은 응답에서 글자 그대로 옮겨 두었다(옮긴 도구: 일회용 추출 조각).
//! 원문 출처(읽기만 함):
//! - upstream/delegation\by_name\주차장법\list.json
//! - upstream/delegation\by_name\지방세법\list.json
//! - upstream/delegation\by_name\지방세특례제한법\list.json
//! - upstream/delegation\by_name\건축법\list.json
//! - upstream/delegation\by_name\건축법 시행령\list.json
//! - upstream/delegation\by_name\건축물관리법\list.json
//! - upstream/delegation\by_name\국토의 계획 및 이용에 관한 법률\list.json
//! - upstream/delegation\by_name\국토의 계획 및 이용에 관한 법률 시행령\list.json
//! - upstream/delegation/by_name/주차장법/articles/9.json (원 응답 사본: tests/data/deleg_001814_9.json)
//!
//! 목록 응답의 문구는 앞부분만이라(「…」) 판정을 가르는 낱말이 「…」 앞에 있는 줄만 골랐다.

use lawpro_chains::article::{Marker, leading_marker};
use lawpro_chains::judge::{Class, Judgment, LocalKind, RangeOp, judge};
use serde_json::Value;
use std::collections::BTreeMap;

fn fixture() -> BTreeMap<String, (String, String)> {
    let v: Value =
        serde_json::from_str(include_str!("data/real_wordings.json")).expect("fixture json");
    let mut m = BTreeMap::new();
    for e in v.as_array().expect("array") {
        let id = e["id"].as_str().expect("id").to_string();
        let w = e["wording"].as_str().expect("wording").to_string();
        let src = e["src"].as_str().expect("src").to_string();
        m.insert(id, (w, src));
    }
    m
}

fn j(id: &str) -> (Judgment, String) {
    let f = fixture();
    let (w, _) = f.get(id).unwrap_or_else(|| panic!("fixture has no {id}"));
    (judge(w), w.clone())
}

/// 숫자 범위 판정: op·lo·hi·unit.
fn num(id: &str, op: RangeOp, lo: &str, hi: &str, unit: &str) -> Judgment {
    let (jd, w) = j(id);
    assert_eq!(jd.class, Class::NumericRange, "{id}: {w}");
    let r = jd.range.clone().unwrap_or_else(|| panic!("{id}: no range"));
    assert_eq!(
        (r.op, r.lo.as_str(), r.hi.as_str(), r.unit.as_str()),
        (op, lo, hi, unit),
        "{id}: {w}"
    );
    assert!(
        w.contains(&r.text),
        "{id}: range_text must be a substring: {}",
        r.text
    );
    jd
}

fn class(id: &str, c: Class) -> Judgment {
    let (jd, w) = j(id);
    assert_eq!(jd.class, c, "{id}: {w}");
    assert!(jd.range.is_none(), "{id}: unexpected range {:?}", jd.range);
    jd
}

fn has_note(jd: &Judgment, n: &str) -> bool {
    jd.notes.iter().any(|x| x == n)
}

#[test]
fn fixture_has_enough_real_lines() {
    let f = fixture();
    assert!(f.len() >= 30, "need 30+ real lines, have {}", f.len());
    for (id, (w, src)) in &f {
        assert!(!w.is_empty(), "{id}");
        assert!(
            src.contains("upstream") || src.contains("l1_probe"),
            "{id}: {src}"
        );
    }
}

// ---- 주차장법 (발주문이 꼭 넣으라 한 것)

#[test]
fn parking_9_3_four_times() {
    let jd = num("pj9_3", RangeOp::Le, "", "4/1", "ratio");
    assert_eq!(
        jd.range.map(|r| r.text),
        Some("4배 이내의 금액".to_string())
    );
    num("probe9_3", RangeOp::Le, "", "4/1", "ratio");
    assert_eq!(jd.local_kind, LocalKind::Ordinance);
}

#[test]
fn parking_19_13_half_scope() {
    let jd = num("pj19_13", RangeOp::Scope, "", "1/2", "ratio");
    assert_eq!(
        jd.range.map(|r| r.text),
        Some("2분의 1의 범위에서".to_string())
    );
}

#[test]
fn parking_21_2_item_8() {
    num("pj21_2_8", RangeOp::Scope, "", "1/100", "ratio");
    let (_, w) = j("pj21_2_8");
    assert_eq!(leading_marker(&w), Marker::Item("8".to_string()));
}

#[test]
fn parking_matter_and_other() {
    class("pj8_2", Class::Matter);
    class("pj9_2", Class::Matter);
    class("pj24_2", Class::Matter);
    class("pj4_2", Class::Matter);
    class("pj6_2", Class::Other);
    let jd = class("pj19_4", Class::Other);
    assert!(has_note(&jd, "range_in_lower_law"), "{:?}", jd.notes);
}

#[test]
fn parking_19_question_mark_marker() {
    let (_, w) = j("pj19_q");
    assert_eq!(leading_marker(&w), Marker::Unreadable);
    class("pj19_q", Class::Matter);
}

// ---- 지방세법

#[test]
fn local_tax_pm_fifty_percent() {
    for id in ["js14", "js28_6", "js111_3", "js146_5"] {
        let jd = num(id, RangeOp::Pm, "", "50/100", "ratio");
        let text = jd.range.map(|r| r.text).unwrap_or_default();
        assert_eq!(text, "100분의 50의 범위에서 가감", "{id}");
    }
    // 「의」 없이 「100분의 50 범위에서 가감」
    num("js81_2", RangeOp::Pm, "", "50/100", "ratio");
}

#[test]
fn local_tax_caps() {
    let jd = num("js78_1", RangeOp::Le, "", "10000/1", "won");
    assert_eq!(
        jd.range.map(|r| r.text),
        Some("1만원을 초과하지 아니하는 범위에서".to_string())
    );
    num("js112_2", RangeOp::Le, "", "23/10000", "ratio");
    let jd = num("js127_3", RangeOp::Le, "", "50/100", "ratio");
    assert!(has_note(&jd, "review:upto_bound"), "{:?}", jd.notes);
}

#[test]
fn local_tax_dates_and_conditions_are_not_bounds() {
    let jd = class("js115_3", Class::Matter);
    assert!(has_note(&jd, "review:truncated"));
    class("js35_2", Class::Matter);
    class("js44", Class::Matter);
}

// ---- 지방세특례제한법

#[test]
fn special_tax_scope() {
    num("jt22_4", RangeOp::Scope, "", "50/100", "ratio");
    let jd = num("jt78_6", RangeOp::Scope, "", "25/100", "ratio");
    let text = jd.range.map(|r| r.text).unwrap_or_default();
    assert!(
        text.starts_with("100분의 25(") && text.ends_with(")의 범위에서"),
        "{text}"
    );
    num("jt75_5_5", RangeOp::Scope, "", "25/100", "ratio");
}

// ---- 건축법·건축법 시행령·건축물관리법

#[test]
fn building_bounds() {
    num("ga80_2", RangeOp::Scope, "", "100/100", "ratio");
    num("ga80_5", RangeOp::Le, "", "2/1", "count");
    num("ga58", RangeOp::Le, "", "6/1", "m");
    num("gs6_na", RangeOp::Le, "", "140/100", "ratio");
    num("gs27_2_2", RangeOp::Le, "", "10/100", "ratio");
    num("gs86_ga", RangeOp::Ge, "5/10", "", "ratio");
}

#[test]
fn building_conditions_are_not_bounds() {
    // 「2층 이하로서 높이가 8미터 이하인」은 조건, 「적용하지 아니할 수」는 other.
    class("ga61_4", Class::Other);
    class("ga13_2", Class::Matter);
    class("ga42_1", Class::Matter);
    class("gm15_1", Class::Matter);
    let jd = class("ga20_3", Class::Other);
    assert!(has_note(&jd, "range_in_lower_law"));
}

#[test]
fn building_markers() {
    let f = fixture();
    let m = |id: &str| leading_marker(&f[id].0);
    assert_eq!(m("gs6_na"), Marker::SubItem("나".to_string()));
    assert_eq!(m("gs27_2_2"), Marker::Paragraph(2));
    assert_eq!(m("ga58"), Marker::Plain);
    assert_eq!(m("gm15_1"), Marker::Item("1".to_string()));
}

// ---- 국토의 계획 및 이용에 관한 법률·시행령

#[test]
fn land_use_percent_bounds() {
    num("gk68_1", RangeOp::Scope, "", "4/10", "");
    num("gk75_3_3", RangeOp::Le, "", "125/100", "ratio");
    num("gk77_3", RangeOp::Le, "", "80/100", "ratio");
    num("gk78_3", RangeOp::Le, "", "200/100", "ratio");
    num("gks84_7", RangeOp::Le, "", "60/100", "ratio");
    let jd = num("gks84_9", RangeOp::Scope, "", "30/100", "ratio");
    assert!(has_note(&jd, "review:multiple_bounds:2"), "{:?}", jd.notes);
    let jd = num("gks57_3p", RangeOp::Le, "", "50/1", "m");
    assert_eq!(jd.range.map(|r| r.text), Some("50미터 이내로".to_string()));
}

#[test]
fn land_use_bounds_in_items() {
    for id in ["gks84_1", "gks85_1"] {
        let (jd, w) = j(id);
        assert_eq!(jd.class, Class::NumericRange, "{id}: {w}");
        assert!(jd.range.is_none(), "{id}");
        assert!(has_note(&jd, "bounds_in_items"), "{id}: {:?}", jd.notes);
    }
    let f = fixture();
    assert_eq!(leading_marker(&f["gks84_1"].0), Marker::Paragraph(1));
    assert_eq!(
        leading_marker(&f["gks57_3p"].0),
        Marker::SubItem("3)".to_string())
    );
}

// ---- 틀린 판정 막기(지어낸 짧은 문구)

#[test]
fn guard_cases() {
    assert_eq!(
        judge("제1항제3호에 따른 시설의 기준은 조례로 정한다.").class,
        Class::Matter
    );
    let jd = judge("제1항에 따른 수수료는 10,000원 이하의 범위에서 조례로 정한다.");
    assert_eq!(
        jd.range.map(|r| (r.op, r.hi, r.unit)),
        Some((RangeOp::Le, "10000/1".to_string(), "won".to_string()))
    );
    let jd = judge("세율은 1천분의 2부터 1천분의 4까지의 범위에서 조례로 정한다.");
    let r = jd.range.unwrap_or_else(|| panic!("between"));
    assert_eq!(
        (r.op, r.lo.as_str(), r.hi.as_str()),
        (RangeOp::Between, "2/1000", "4/1000")
    );
    let jd = judge("가산금은 100분의 150 이내에서 조례로 정한다.");
    assert_eq!(jd.range.map(|r| r.hi), Some("150/100".to_string()));
    let jd = judge("허가의 유효기간은 5년 이내로 하며 그 밖의 사항은 조례로 정한다.");
    assert_eq!(
        jd.range.map(|r| (r.hi, r.unit)),
        Some(("5/1".to_string(), "year".to_string()))
    );
    let jd = judge("부과금은 3천만원 이하의 범위에서 조례로 정한다.");
    assert_eq!(jd.range.map(|r| r.hi), Some("30000000/1".to_string()));
    assert_eq!(judge("").class, Class::Matter);
    assert_eq!(judge("   ").local_kind, LocalKind::Unknown);
}
