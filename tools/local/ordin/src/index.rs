//! 자치법규 본문 머리 칸 읽기와 같은 날 판 가르기(순수 함수).
//!
//! 읽는 자리(자치법규 본문 `ordinInfoR.do` HTML):
//! - `ordin_id`·`ordin_seq`·`title`·`promulgated`·`promulgation_no`: 숨은 칸 `ordinId`·`ordinSeq`·`ordinNm`·`ancYd`·`ancNo`.
//! - `lg_name`: `div.cont_subtit` 안 첫 <p>의 「(」 앞 글(예: 「서울특별시 광진구(교통지도과 주차관리팀), 02-…」). `ordinNm`에는 광역 이름이 빠질 때가 있어(「광명시 …」) 쓰지 않는다.
//! - `kind`·`ef_yd`·`revision_kind`: `div.subtit1` 「[시행 2026. 2. 27.] [서울특별시광진구조례 제1579호, 2026. 2. 27., 일부개정]」. 종류는 발령 주체 글에서 지자체 이름(공백 뺌)을 떼고 남은 글.
//! - 별표·서식: `a.blu`의 `bylInfoDiv('bylSeq')`와 그 글(꺾쇠 제목), `div.d_cont_bx`의 `name`(= flSeq).
use crate::html::{Document, normalize};
use crate::mark::number;
use crate::{Result, digits, sha256, sv};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LgRow {
    pub code: String,
    pub full_name: String,
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') => {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            }
            (false, '"') => quoted = true,
            (false, ',') => out.push(std::mem::take(&mut cur)),
            (_, c) => cur.push(c),
        }
    }
    out.push(cur);
    out
}

pub fn read_lg_codes(text: &str) -> Result<Vec<LgRow>> {
    let mut lines = text.lines();
    let head = split_csv_line(
        lines
            .next()
            .ok_or("empty lg_codes.csv")?
            .trim_start_matches('\u{feff}'),
    );
    let ci = head
        .iter()
        .position(|h| h == "lg_code")
        .ok_or("lg_codes.csv: no lg_code column")?;
    let ni = head
        .iter()
        .position(|h| h == "full_name")
        .ok_or("lg_codes.csv: no full_name column")?;
    Ok(lines
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| {
            let f = split_csv_line(l);
            Some(LgRow {
                code: f.get(ci)?.trim().to_owned(),
                full_name: f.get(ni)?.trim().to_owned(),
            })
        })
        .collect())
}

/// 이름 → 기관코드. `full_name`과 정확히 같은 줄이 하나일 때만 코드, 아니면 (None, 이유).
pub fn lg_lookup(name: &str, rows: &[LgRow]) -> (Option<String>, Option<String>) {
    let hits: Vec<&LgRow> = rows.iter().filter(|r| r.full_name == name).collect();
    match hits.as_slice() {
        [one] => (Some(one.code.clone()), None),
        [] => (None, Some("lg_code_unresolved: not_found".to_owned())),
        many => (
            None,
            Some(format!(
                "lg_code_unresolved: multiple ({})",
                many.iter()
                    .map(|r| r.code.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            )),
        ),
    }
}

/// 「2026. 2. 27.」 → "20260227".
pub fn ymd(s: &str) -> Option<String> {
    let nums: Vec<&str> = s
        .split(|c: char| !c.is_ascii_digit())
        .filter(|x| !x.is_empty())
        .collect();
    let [y, m, d, ..] = nums.as_slice() else {
        return None;
    };
    let (m, d): (u32, u32) = (m.parse().ok()?, d.parse().ok()?);
    (y.len() == 4 && (1..=12).contains(&m) && (1..=31).contains(&d))
        .then(|| format!("{y}{m:02}{d:02}"))
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Subtit {
    pub ef_yd: Option<String>,
    pub issuer: String,
    pub prom_no: Option<String>,
    pub prom_date: Option<String>,
    pub revision: Option<String>,
}

pub fn parse_subtit(s: &str) -> Subtit {
    let mut out = Subtit::default();
    let mut rest = s;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else {
            break;
        };
        let group = after[..close].trim();
        rest = &after[close + 1..];
        if let Some(r) = group.strip_prefix("시행") {
            out.ef_yd = ymd(r);
            continue;
        }
        let parts: Vec<&str> = group
            .split(',')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .collect();
        let Some(first) = parts.first() else {
            continue;
        };
        match first.rsplit_once(" 제") {
            Some((issuer, no)) => {
                out.issuer = issuer.trim().to_owned();
                let n: String = no.chars().take_while(char::is_ascii_digit).collect();
                if !n.is_empty() {
                    out.prom_no = Some(n);
                }
            }
            None => out.issuer = (*first).to_owned(),
        }
        out.prom_date = parts.get(1).copied().and_then(ymd);
        out.revision = parts
            .last()
            .filter(|_| parts.len() >= 3)
            .map(|x| (*x).to_owned());
    }
    out
}

/// 발령 주체 글(「서울특별시광진구조례」)에서 지자체 이름(공백 뺌)을 떼고 남은 글, 안 되면 알려진 끝말.
pub fn ordin_kind(issuer: &str, lg_name: Option<&str>) -> Option<String> {
    let squeezed: String = lg_name
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if !squeezed.is_empty()
        && let Some(k) = issuer.strip_prefix(squeezed.as_str())
        && !k.is_empty()
    {
        return Some(k.to_owned());
    }
    ["조례", "규칙", "훈령", "예규", "고시", "규정"]
        .iter()
        .find(|k| issuer.ends_with(**k))
        .map(|k| (*k).to_owned())
}

/// 별표·서식 꺾쇠 제목 → (종류, 번호). spec/ids.md §5.
pub fn annex_kind(title: &str) -> Option<(&'static str, String)> {
    let inner = title.trim().strip_prefix('[')?;
    let inner = &inner[..inner.find(']')?];
    let sq: String = inner.chars().filter(|c| !c.is_whitespace()).collect();
    if let Some(r) = sq.strip_prefix("별표") {
        return number(r).map(|n| ("byeolpyo", n));
    }
    if let Some(r) = sq.strip_prefix("별지제") {
        let r = r.strip_suffix("서식").unwrap_or(r);
        let r = match r.split_once("호의") {
            Some((a, b)) => format!("{a}의{b}"),
            None => r.strip_suffix('호')?.to_owned(),
        };
        return number(&r).map(|n| ("seosik", n));
    }
    if let Some(r) = sq.strip_prefix("서식") {
        return number(r).map(|n| ("seosik", n));
    }
    if let Some(r) = sq.strip_prefix("부록") {
        return number(r).map(|n| ("burok", n));
    }
    None
}

pub fn lg_name_of(doc: &Document) -> Option<String> {
    let line = doc.lines.iter().find(|l| {
        l.container
            .split_ascii_whitespace()
            .any(|c| c == "cont_subtit")
            && !l.text.is_empty()
    })?;
    let name = line.text.split(['(', ',']).next()?.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// 본문 하나 → 색인 한 줄. 줄을 못 만들면 이유.
pub fn header_row(
    doc: &Document,
    seq_dir: &str,
    bytes: &[u8],
    lg: &[LgRow],
) -> std::result::Result<Value, String> {
    let input = |k: &str| {
        doc.inputs
            .get(k)
            .map(|v| v.trim().to_owned())
            .unwrap_or_default()
    };
    let ordin_id = input("ordinId");
    if !digits(&ordin_id) {
        return Err("missing_ordinId".to_owned());
    }
    let seq = input("ordinSeq");
    if !seq.is_empty() && seq != seq_dir {
        return Err(format!("ordin_seq_mismatch: html {seq}"));
    }
    let subtit = normalize(&doc.subtit1);
    let sub = parse_subtit(&subtit);
    let ef = sub
        .ef_yd
        .clone()
        .ok_or_else(|| "missing_ef_yd".to_owned())?;
    let lgn = lg_name_of(doc);
    let (lg_code, lg_note) = match &lgn {
        Some(n) => lg_lookup(n, lg),
        None => (None, Some("lg_code_unresolved: lg_name_missing".to_owned())),
    };
    let anc = input("ancYd");
    let promulgated = if anc.len() == 8 && digits(&anc) {
        Some(anc)
    } else {
        sub.prom_date.clone()
    };
    let anc_no = input("ancNo");
    let prom_no = if digits(&anc_no) {
        Some(anc_no)
    } else {
        sub.prom_no.clone()
    };
    let title = crate::ordin::doc_title(doc);
    let doc_id = lg_code
        .as_ref()
        .map(|c| format!("KR:ordin:{c}:{ordin_id}:{ef}"));
    let annexes: Vec<Value> = doc
        .annexes
        .iter()
        .map(|a| {
            let t = normalize(&a.title);
            let k = annex_kind(&t);
            let path = k.as_ref().map(|(kind, n)| format!("{kind}-{n}"));
            let id = doc_id
                .as_ref()
                .zip(path.as_ref())
                .map(|(d, p)| format!("{d}#{p}"));
            json!({"title":t,"byl_seq":a.byl_seq,"fl_seq":a.fl_seq,
                "annex_kind":k.as_ref().map(|x| x.0),"annex_no":k.as_ref().map(|x| x.1.clone()),
                "path":path,"id":id})
        })
        .collect();
    Ok(json!({
        "ordin_seq": seq_dir, "ordin_id": ordin_id, "title": title,
        "lg_name": lgn, "lg_code": lg_code, "lg_note": lg_note,
        "kind": ordin_kind(&sub.issuer, lgn.as_deref()),
        "ef_yd": ef, "promulgated": promulgated, "promulgation_no": prom_no,
        "revision_kind": sub.revision, "subtit1": subtit,
        "doc_id": doc_id, "superseded_by": null, "mst_list": [seq_dir],
        "byeolpyo": annexes, "sha256": sha256(bytes), "bytes": bytes.len()
    }))
}

fn num(v: &Value, k: &str) -> u64 {
    v[k].as_str().and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// spec/ids.md §2 「같은 날 판 가르기」: 같은 `ordin_id`·`ef_yd` 판이 둘 이상이면 공포일 → 공포번호 → ordinSeq가 큰 판 하나만 `doc_id`를 갖는다.
pub fn supersede(rows: &mut [Value]) {
    let mut groups: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        groups
            .entry((sv(r, "ordin_id"), sv(r, "ef_yd")))
            .or_default()
            .push(i);
    }
    for idx in groups.values() {
        let key = |i: usize| {
            (
                sv(&rows[i], "promulgated"),
                num(&rows[i], "promulgation_no"),
                num(&rows[i], "ordin_seq"),
            )
        };
        let Some(&win) = idx.iter().max_by_key(|&&i| key(i)) else {
            continue;
        };
        let mut seqs: Vec<(u64, String)> = idx
            .iter()
            .map(|&i| (num(&rows[i], "ordin_seq"), sv(&rows[i], "ordin_seq")))
            .collect();
        seqs.sort();
        let list: Vec<String> = seqs.into_iter().map(|x| x.1).collect();
        let win_seq = sv(&rows[win], "ordin_seq");
        for &i in idx {
            if i == win {
                rows[i]["mst_list"] = json!(list);
                continue;
            }
            rows[i]["superseded_by"] = json!(win_seq);
            rows[i]["doc_id"] = Value::Null;
            rows[i]["mst_list"] = Value::Null;
            if let Some(arr) = rows[i]["byeolpyo"].as_array_mut() {
                for a in arr {
                    a["id"] = Value::Null;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtit_and_dates() {
        let s = parse_subtit(
            "[시행 2026. 2. 27.] [서울특별시광진구조례 제1579호, 2026. 2. 27., 일부개정]",
        );
        assert_eq!(s.ef_yd.as_deref(), Some("20260227"));
        assert_eq!(s.issuer, "서울특별시광진구조례");
        assert_eq!(s.prom_no.as_deref(), Some("1579"));
        assert_eq!(s.prom_date.as_deref(), Some("20260227"));
        assert_eq!(s.revision.as_deref(), Some("일부개정"));
        assert_eq!(
            ordin_kind(&s.issuer, Some("서울특별시 광진구")).as_deref(),
            Some("조례")
        );
        assert_eq!(
            ordin_kind("가상시규칙", Some("다른시")).as_deref(),
            Some("규칙")
        );
        assert_eq!(ymd("2026. 13. 1."), None);
        assert_eq!(ymd("26. 1. 1."), None);
        assert_eq!(parse_subtit(""), Subtit::default());
    }

    #[test]
    fn annex_kinds() {
        assert_eq!(
            annex_kind("[별표 1] 공영주차장 주차요금표"),
            Some(("byeolpyo", "1".into()))
        );
        assert_eq!(
            annex_kind("[별표4]과징금 가감기준"),
            Some(("byeolpyo", "4".into()))
        );
        assert_eq!(
            annex_kind("[별표 1의2] 표"),
            Some(("byeolpyo", "1_2".into()))
        );
        assert_eq!(
            annex_kind("[별지 제1호서식] 표지판"),
            Some(("seosik", "1".into()))
        );
        assert_eq!(
            annex_kind("[별지 제10호 서식] 표"),
            Some(("seosik", "10".into()))
        );
        assert_eq!(
            annex_kind("[별지 제3호의2서식] 표"),
            Some(("seosik", "3_2".into()))
        );
        assert_eq!(annex_kind("[서식 3] 표"), Some(("seosik", "3".into())));
        assert_eq!(annex_kind("[부록 2] 표"), Some(("burok", "2".into())));
        assert_eq!(annex_kind("공영주차장 주차요금표"), None);
        assert_eq!(annex_kind("[참고] 표"), None);
    }

    #[test]
    fn lg_lookup_cases() {
        let rows = read_lg_codes("lg_code,level,full_name\n3040000,기초,서울특별시 광진구\n1,기초,\"가 시, 나\"\n2,기초,\"가 시, 나\"\n")
            .expect("csv");
        assert_eq!(
            lg_lookup("서울특별시 광진구", &rows),
            (Some("3040000".into()), None)
        );
        assert_eq!(
            lg_lookup("가상시 가상구", &rows),
            (None, Some("lg_code_unresolved: not_found".into()))
        );
        assert_eq!(
            lg_lookup("가 시, 나", &rows),
            (None, Some("lg_code_unresolved: multiple (1,2)".into()))
        );
        assert!(read_lg_codes("").is_err());
        assert!(read_lg_codes("a,b\n1,2\n").is_err());
    }

    #[test]
    fn same_day_supersede() {
        let row = |seq: &str, id: &str, prom: &str, no: &str| {
            json!({"ordin_seq":seq,"ordin_id":id,"ef_yd":"20250101","promulgated":prom,"promulgation_no":no,
                "doc_id":format!("KR:ordin:3040000:{id}:20250101"),"superseded_by":null,"mst_list":[seq],
                "byeolpyo":[{"id":format!("KR:ordin:3040000:{id}:20250101#byeolpyo-1")}]})
        };
        let mut rows = vec![
            row("10", "1", "20241201", "5"),
            row("11", "1", "20241215", "3"),
            row("9", "1", "20241215", "4"),
            row("12", "2", "20241201", "1"),
        ];
        supersede(&mut rows);
        assert_eq!(rows[2]["doc_id"], "KR:ordin:3040000:1:20250101");
        assert_eq!(rows[2]["mst_list"], json!(["9", "10", "11"]));
        for i in [0, 1] {
            assert_eq!(rows[i]["superseded_by"], "9");
            assert_eq!(rows[i]["doc_id"], Value::Null);
            assert_eq!(rows[i]["byeolpyo"][0]["id"], Value::Null);
        }
        assert_eq!(rows[3]["superseded_by"], Value::Null);
        assert_eq!(rows[3]["mst_list"], json!(["12"]));
    }
}
