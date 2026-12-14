//! 범위 모듈(`lean-gen --values <values.jsonl> --chains <chains.csv>`): 위임 사슬 테두리와 지자체 값 →
//! `LawPro.Chain`·`LawPro.LocalValue`(`LawProLocal/Range.lean`).
//!
//! `Range.lean`의 `Frac.le`·`Frac.lt`·`Bound.wf`·`Bound.holds`를 그대로 셈해 범위 안(`inside`)·범위 밖 후보(`outside`)로
//! 나누고, 둘 다 아닌 값(분모 0 등)과 테두리를 만들 수 없는 사슬(`pm`은 기준값 칸이 없음)은 `review.jsonl`로 보낸다.
//! `range_op` 낱말 짝: `le`·`scope`(「…의 범위에서」, `Range.lean`의 `Bound` 설명) → `.le`, `lt`·`ge`·`gt`·`between`은 같은 이름.
use crate::lean::{MARKER, comment_safe, ident_part, lean_str};
use crate::{Result, digits, sv};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// `LawPro.Frac` (음이 아닌 분수).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frac {
    pub num: u128,
    pub den: u128,
}

impl Frac {
    /// `분자/분모` 또는 자연수 하나.
    pub fn parse(s: &str) -> Option<Frac> {
        let s = s.trim();
        let (a, b) = s.split_once('/').unwrap_or((s, "1"));
        let (a, b) = (a.trim(), b.trim());
        if !digits(a) || !digits(b) {
            return None;
        }
        Some(Frac {
            num: a.parse().ok()?,
            den: b.parse().ok()?,
        })
    }
    fn wf(self) -> bool {
        self.den != 0
    }
    /// `Frac.le` (넘치면 없음)
    fn le(self, b: Frac) -> Option<bool> {
        Some(self.num.checked_mul(b.den)? <= b.num.checked_mul(self.den)?)
    }
    /// `Frac.lt`
    fn lt(self, b: Frac) -> Option<bool> {
        Some(self.num.checked_mul(b.den)? < b.num.checked_mul(self.den)?)
    }
    /// `Frac.scaleDown` (`base × (1 - r)`, `r ≤ 1`)
    fn scale_down(self, r: Frac) -> Option<Frac> {
        let diff = r.den.checked_sub(r.num)?;
        Some(Frac {
            num: self.num.checked_mul(diff)?,
            den: self.den.checked_mul(r.den)?,
        })
    }
    /// `Frac.scaleUp` (`base × (1 + r)`)
    fn scale_up(self, r: Frac) -> Option<Frac> {
        let sum = r.den.checked_add(r.num)?;
        Some(Frac {
            num: self.num.checked_mul(sum)?,
            den: self.den.checked_mul(r.den)?,
        })
    }
    fn lean(self) -> String {
        format!("⟨{}, {}⟩", self.num, self.den)
    }
}

/// `LawPro.Bound` — `Range.lean`과 1:1 짝.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    Le(Frac),
    Lt(Frac),
    Ge(Frac),
    Gt(Frac),
    Between(Frac, Frac),
    Pm(Frac, Frac),
}

impl Bound {
    /// `range_op`·`range_lo`·`range_hi` → 테두리. 못 만들면 검토 사유.
    pub fn parse(op: &str, lo: &str, hi: &str) -> std::result::Result<Bound, &'static str> {
        let f = |s: &str| Frac::parse(s).ok_or("bad_fraction");
        match op {
            "le" | "scope" => Ok(Bound::Le(f(hi)?)),
            "lt" => Ok(Bound::Lt(f(hi)?)),
            "ge" => Ok(Bound::Ge(f(lo)?)),
            "gt" => Ok(Bound::Gt(f(lo)?)),
            "between" => Ok(Bound::Between(f(lo)?, f(hi)?)),
            "pm" => Err("pm_base_missing"),
            "" => Err("no_bound"),
            _ => Err("unknown_range_op"),
        }
    }
    /// `bounds.jsonl` 한 줄 → 테두리(`pm`은 `base_num`/`base_den`이 있으면 그 값, 없으면 `1/1`).
    pub fn from_json(v: &Value) -> std::result::Result<Bound, &'static str> {
        let f = |nk: &str, dk: &str| -> std::result::Result<Frac, &'static str> {
            match (nat(&v[nk]), nat(&v[dk])) {
                (Some(num), Some(den)) => Ok(Frac { num, den }),
                _ => Err("bad_fraction"),
            }
        };
        match v["op"].as_str().unwrap_or("") {
            "le" | "scope" => Ok(Bound::Le(f("hi_num", "hi_den")?)),
            "lt" => Ok(Bound::Lt(f("hi_num", "hi_den")?)),
            "ge" => Ok(Bound::Ge(f("lo_num", "lo_den")?)),
            "gt" => Ok(Bound::Gt(f("lo_num", "lo_den")?)),
            "between" => Ok(Bound::Between(
                f("lo_num", "lo_den")?,
                f("hi_num", "hi_den")?,
            )),
            "pm" => {
                let base = match (nat(&v["base_num"]), nat(&v["base_den"])) {
                    (Some(num), Some(den)) => Frac { num, den },
                    _ => Frac { num: 1, den: 1 },
                };
                Ok(Bound::Pm(base, f("hi_num", "hi_den")?))
            }
            "" => Err("no_bound"),
            _ => Err("unknown_range_op"),
        }
    }
    /// `Bound.wf`
    pub fn wf(self) -> Option<bool> {
        Some(match self {
            Bound::Le(h) | Bound::Lt(h) => h.wf(),
            Bound::Ge(l) | Bound::Gt(l) => l.wf(),
            Bound::Between(l, h) => l.wf() && h.wf() && l.le(h)?,
            Bound::Pm(b, r) => b.wf() && r.wf() && r.le(Frac { num: 1, den: 1 })?,
        })
    }
    /// `Bound.holds`
    pub fn holds(self, v: Frac) -> Option<bool> {
        Some(
            v.wf()
                && match self {
                    Bound::Le(h) => v.le(h)?,
                    Bound::Lt(h) => v.lt(h)?,
                    Bound::Ge(l) => l.le(v)?,
                    Bound::Gt(l) => l.lt(v)?,
                    Bound::Between(l, h) => l.le(v)? && v.le(h)?,
                    Bound::Pm(b, r) => b.scale_down(r)?.le(v)? && v.le(b.scale_up(r)?)?,
                },
        )
    }
    fn lean(self) -> String {
        match self {
            Bound::Le(h) => format!(".le {}", h.lean()),
            Bound::Lt(h) => format!(".lt {}", h.lean()),
            Bound::Ge(l) => format!(".ge {}", l.lean()),
            Bound::Gt(l) => format!(".gt {}", l.lean()),
            Bound::Between(l, h) => format!(".between {} {}", l.lean(), h.lean()),
            Bound::Pm(b, r) => format!(".pm {} {}", b.lean(), r.lean()),
        }
    }
}

/// RFC 4180 꼴 CSV(따옴표 안 쉼표·줄바꿈·겹따옴표). 앞 BOM은 뗀다.
pub fn read_csv(text: &str) -> Result<Vec<Vec<String>>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut pending = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c != '"' {
                field.push(c);
            } else if chars.peek() == Some(&'"') {
                chars.next();
                field.push('"');
            } else {
                quoted = false;
            }
            continue;
        }
        match c {
            '"' => {
                quoted = true;
                pending = true;
            }
            ',' => {
                row.push(std::mem::take(&mut field));
                pending = true;
            }
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                pending = false;
            }
            c => {
                field.push(c);
                pending = true;
            }
        }
    }
    if quoted {
        return Err("CSV 따옴표가 닫히지 않았다".into());
    }
    if pending {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

fn nat(v: &Value) -> Option<u128> {
    match v {
        Value::Number(n) => n.as_u64().map(u128::from),
        Value::String(s) if digits(s) => s.parse().ok(),
        _ => None,
    }
}

/// 값 이름: 자치법규 노드 id `KR:ordin:{lg}:{ordinId}:…`면 `v_<lg>_<ordinId>`, 같은 이름이 또 나오면 `_2`, `_3`.
fn value_ident(site: &str, taken: &mut BTreeSet<String>) -> String {
    let parts: Vec<&str> = site.split('#').next().unwrap_or("").split(':').collect();
    let base = match parts.as_slice() {
        ["KR", "ordin", lg, id, ..] => format!("v_{}_{}", ident_part(lg), ident_part(id)),
        _ => format!("v_{}", ident_part(site)),
    };
    let mut name = base.clone();
    let mut k = 1;
    while !taken.insert(name.clone()) {
        k += 1;
        name = format!("{base}_{k}");
    }
    name
}

pub struct RangeOut {
    pub chain_id: String,
    pub rel: String,
    pub module: String,
    pub text: String,
    pub inside: usize,
    pub outside: usize,
}

fn review_value(v: &Value, why: &str) -> Value {
    json!({"chain_id":v["chain_id"],"site":v["site"],"num":v["num"],"den":v["den"],"why":why})
}

struct BoundSpec {
    upper: String,
    op: String,
    lo: String,
    hi: String,
    unit: String,
    quote: String,
    bound: std::result::Result<Bound, &'static str>,
}

const CHUNK_SIZE: usize = 20;

fn frac_label(n: Option<u128>, d: Option<u128>) -> String {
    match (n, d) {
        (Some(a), Some(b)) => format!("{a}/{b}"),
        _ => String::new(),
    }
}

fn render_range_list(prefix: &str, pred: &str, check: &str, list: &[String]) -> String {
    if list.len() <= CHUNK_SIZE {
        return format!(
            "noncomputable def {pred} : List LawPro.LocalValue := [{}]\n\n\
             theorem {pred}_ok : {pred}.all (LawPro.LocalValue.{check} chain) = true := by decide +kernel\n\n",
            list.join(", ")
        );
    }
    let mut o = String::new();
    let chunks: Vec<&[String]> = list.chunks(CHUNK_SIZE).collect();
    for (i, ch) in chunks.iter().enumerate() {
        o.push_str(&format!(
            "noncomputable def {pred}_p{i} : List LawPro.LocalValue := [{}]\n\n\
             theorem {pred}_p{i}_ok : {pred}_p{i}.all (LawPro.LocalValue.{check} chain) = true := by decide +kernel\n\n",
            ch.join(", ")
        ));
    }
    let last = chunks.len() - 1;
    let mut def = format!("{pred}_p{last}");
    let mut prf = format!("{pred}_p{last}_ok");
    for i in (0..last).rev() {
        def = format!("{pred}_p{i} ++ ({def})");
        prf = format!("{prefix}.all_append_true {pred}_p{i}_ok\n    ({prf})");
    }
    o.push_str(&format!(
        "noncomputable def {pred} : List LawPro.LocalValue :=\n  {def}\n\n\
         theorem {pred}_ok : {pred}.all (LawPro.LocalValue.{check} chain) = true :=\n  {prf}\n\n"
    ));
    o
}

/// 사슬마다 모듈 하나(범위 안·밖으로 나뉜 값이 하나 이상일 때).
pub fn gen_ranges(
    prefix: &str,
    chains_csv: &str,
    values: &[Value],
    review: &mut Vec<Value>,
) -> Result<Vec<RangeOut>> {
    gen_ranges_with_bounds(prefix, Some(chains_csv), None, values, review)
}

pub fn valid_ordin_site(site: &str) -> bool {
    let Some(rest) = site.strip_prefix("KR:ordin:") else {
        return true;
    };
    let head = rest.split('#').next().unwrap_or(rest);
    let mut parts = head.split(':');
    let (Some(lg), Some(ordin_id), Some(ef_yd), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    lg.len() == 7
        && lg.bytes().all(|b| b.is_ascii_digit())
        && lg.bytes().any(|b| b != b'0')
        && !ordin_id.is_empty()
        && ordin_id.bytes().all(|b| b.is_ascii_digit())
        && ef_yd.len() == 8
        && ef_yd.bytes().all(|b| b.is_ascii_digit())
}

/// `bounds.jsonl`과 `chains.csv` 중 하나 이상을 받아 범위 모듈을 생성한다(`bounds.jsonl` 우선).
pub fn gen_ranges_with_bounds(
    prefix: &str,
    chains_csv: Option<&str>,
    bounds_jsonl: Option<&[Value]>,
    values: &[Value],
    review: &mut Vec<Value>,
) -> Result<Vec<RangeOut>> {
    let mut specs: BTreeMap<String, BoundSpec> = BTreeMap::new();
    if let Some(csv_text) = chains_csv {
        let rows = read_csv(csv_text)?;
        let (head, body) = rows.split_first().ok_or("chains.csv가 비었다")?;
        let col = |name: &str| -> Result<usize> {
            head.iter()
                .position(|h| h == name)
                .ok_or_else(|| format!("chains.csv에 {name} 칸이 없다").into())
        };
        let (c_id, c_op, c_lo, c_hi) = (
            col("chain_id")?,
            col("range_op")?,
            col("range_lo")?,
            col("range_hi")?,
        );
        let (c_node, c_art, c_text, c_unit) = (
            col("upper_node_id")?,
            col("upper_article_id")?,
            col("range_text")?,
            col("range_unit")?,
        );
        for (i, r) in body.iter().enumerate() {
            if r.len() != head.len() {
                return Err(format!(
                    "chains.csv {}행: 칸 {}개(머리 {}개)",
                    i + 2,
                    r.len(),
                    head.len()
                )
                .into());
            }
            let cid = r[c_id].clone();
            let upper = if r[c_node].is_empty() {
                r[c_art].clone()
            } else {
                r[c_node].clone()
            };
            let spec = BoundSpec {
                upper,
                op: r[c_op].clone(),
                lo: r[c_lo].clone(),
                hi: r[c_hi].clone(),
                unit: r[c_unit].clone(),
                quote: r[c_text].clone(),
                bound: Bound::parse(&r[c_op], &r[c_lo], &r[c_hi]),
            };
            if specs.insert(cid.clone(), spec).is_some() {
                return Err(format!("chains.csv에 chain_id {cid}가 두 번 있다").into());
            }
        }
    }
    if let Some(brows) = bounds_jsonl {
        for b in brows {
            let cid = sv(b, "chain_id");
            if cid.is_empty() {
                continue;
            }
            let spec = BoundSpec {
                upper: sv(b, "upper_node_id"),
                op: sv(b, "op"),
                lo: frac_label(nat(&b["lo_num"]), nat(&b["lo_den"])),
                hi: frac_label(nat(&b["hi_num"]), nat(&b["hi_den"])),
                unit: sv(b, "unit"),
                quote: sv(b, "quote"),
                bound: Bound::from_json(b),
            };
            specs.insert(cid, spec);
        }
    }
    let mut groups: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for v in values {
        groups.entry(sv(v, "chain_id")).or_default().push(v);
    }
    let mut out = Vec::new();
    for (id, vs) in groups {
        let Some(spec) = specs.get(id.as_str()) else {
            review.extend(vs.iter().map(|v| review_value(v, "chain_not_found")));
            continue;
        };
        let bound = match spec.bound {
            Ok(b) if b.wf() == Some(true) => b,
            Ok(_) => {
                review.extend(vs.iter().map(|v| review_value(v, "bound_not_wf")));
                continue;
            }
            Err(why) => {
                review.extend(vs.iter().map(|v| review_value(v, why)));
                continue;
            }
        };
        let mut taken = BTreeSet::new();
        let (mut defs, mut inside, mut outside) = (String::new(), Vec::new(), Vec::new());
        for v in vs {
            let site_s = sv(v, "site");
            if !valid_ordin_site(&site_s) {
                review.push(review_value(v, "placeholder_lg_code"));
                continue;
            }
            let (Some(num), Some(den)) = (nat(&v["num"]), nat(&v["den"])) else {
                review.push(review_value(v, "bad_value"));
                continue;
            };
            let f = Frac { num, den };
            let Some(holds) = bound.holds(f) else {
                review.push(review_value(v, "overflow"));
                continue;
            };
            let target = if holds {
                &mut inside
            } else if f.wf() {
                &mut outside
            } else {
                review.push(review_value(v, "value_not_wf"));
                continue;
            };
            let name = value_ident(&sv(v, "site"), &mut taken);
            defs.push_str(&format!(
                "noncomputable def {name} : LawPro.LocalValue :=\n  ⟨{}, {}, {}, {}⟩\n\n",
                lean_str(&sv(v, "site")),
                f.lean(),
                lean_str(&sv(v, "quote")),
                lean_str(&sv(v, "read_by"))
            ));
            target.push(name);
        }
        if inside.is_empty() && outside.is_empty() {
            continue;
        }
        let need_support = inside.len() > CHUNK_SIZE || outside.len() > CHUNK_SIZE;
        let tail = format!("C_{}", ident_part(&id));
        let ns = format!("{prefix}.Range.{tail}");
        let mut t = format!("/-\n{MARKER}\n");
        t.push_str(&comment_safe(&format!(
            "@chain chain_id={id} upper={} range_op={} range_lo={} range_hi={} range_unit={}\n",
            spec.upper, spec.op, spec.lo, spec.hi, spec.unit
        )));
        t.push_str(
            "inside: values the generator found within the bound; outside: values found outside it.\n-/\n\
             import LawProLocal.Range\n",
        );
        if need_support {
            t.push_str(&format!("import {prefix}.Support\n"));
        }
        t.push('\n');
        t.push_str(&format!("namespace {ns}\n\n"));
        t.push_str(&format!(
            "noncomputable def chain : LawPro.Chain :=\n  ⟨{}, {}, {}, {}⟩\n\n",
            lean_str(&id),
            lean_str(&spec.upper),
            bound.lean(),
            lean_str(&spec.quote)
        ));
        t.push_str(&defs);
        t.push_str(&render_range_list(prefix, "inside", "inRange", &inside));
        t.push_str(&render_range_list(
            prefix,
            "outside",
            "outOfRange",
            &outside,
        ));
        t.push_str(&format!("end {ns}\n"));
        out.push(RangeOut {
            chain_id: id.clone(),
            rel: format!("Range/{tail}.lean"),
            module: format!("{prefix}.Range.{tail}"),
            text: t,
            inside: inside.len(),
            outside: outside.len(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_quotes_commas_newlines() {
        let rows = read_csv("\u{feff}a,b,c\r\n1,\"x, \"\"y\"\"\nz\",\r\n").expect("csv");
        assert_eq!(
            rows,
            vec![
                vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
                vec!["1".to_owned(), "x, \"y\"\nz".to_owned(), String::new()]
            ]
        );
        assert!(read_csv("a,\"b").is_err());
    }

    #[test]
    fn bounds_match_range_lean_examples() {
        let b = |op, lo, hi| Bound::parse(op, lo, hi).expect("bound");
        let f = |s| Frac::parse(s).expect("frac");
        assert_eq!(b("le", "", "4/1").holds(f("2")), Some(true));
        assert_eq!(b("le", "", "4/1").holds(f("5")), Some(false));
        assert_eq!(b("scope", "", "1/2").holds(f("50/100")), Some(true));
        assert_eq!(b("scope", "", "1/2").holds(f("60/100")), Some(false));
        assert_eq!(b("lt", "", "10").holds(f("10")), Some(false));
        assert_eq!(b("ge", "3", "").holds(f("3")), Some(true));
        assert_eq!(b("gt", "3", "").holds(f("3")), Some(false));
        assert_eq!(b("between", "1", "5").holds(f("5")), Some(true));
        assert_eq!(b("between", "1", "5").holds(f("6")), Some(false));
        assert_eq!(b("le", "", "4").holds(f("1/0")), Some(false));
        assert_eq!(b("between", "5", "1").wf(), Some(false));
        assert_eq!(Bound::parse("pm", "", "50/100"), Err("pm_base_missing"));
        assert_eq!(Bound::parse("", "", ""), Err("no_bound"));
        assert_eq!(Frac::parse("-1/2"), None);
        assert_eq!(Frac::parse("+1"), None);
    }

    #[test]
    fn range_module_inside_outside_review() {
        let csv = "chain_id,upper_article_id,upper_node_id,range_op,range_lo,range_hi,range_unit,range_text\n\
                   001823_13_1,KR:act:001823:20250604#13,,scope,,1/100,ratio,\"1퍼센트의 범위에서, 예치\"\n\
                   X_pm,KR:act:1:2#1,,pm,,50/100,ratio,가감\n";
        let values: Vec<Value> = [
            json!({"chain_id":"001823_13_1","site":"KR:ordin:3040000:2145180:20260227#13-1","num":1,"den":100,"quote":"1퍼센트","read_by":"both"}),
            json!({"chain_id":"001823_13_1","site":"KR:ordin:3040000:2145180:20260227#13-2","num":"2","den":"100","quote":"2퍼센트","read_by":"machine"}),
            json!({"chain_id":"001823_13_1","site":"KR:ordin:3900000:2158445:20261116#9","num":1,"den":0,"quote":"","read_by":"model"}),
            json!({"chain_id":"X_pm","site":"KR:ordin:3040000:2145180:20260227#1","num":1,"den":2,"quote":"","read_by":"model"}),
            json!({"chain_id":"nope","site":"s","num":1,"den":2,"quote":"","read_by":"model"}),
        ]
        .into();
        let mut review = Vec::new();
        let out = gen_ranges("LawProLocal.Gen", csv, &values, &mut review).expect("gen");
        assert_eq!(out.len(), 1);
        let r = &out[0];
        assert_eq!((r.inside, r.outside), (1, 1));
        assert_eq!(r.rel, "Range/C_001823_13_1.lean");
        assert!(
            r.text
                .contains("⟨\"001823_13_1\", \"KR:act:001823:20250604#13\", .le ⟨1, 100⟩,")
        );
        assert!(
            r.text.contains(
                "noncomputable def inside : List LawPro.LocalValue := [v_3040000_2145180]"
            )
        );
        assert!(r.text.contains(
            "noncomputable def outside : List LawPro.LocalValue := [v_3040000_2145180_2]"
        ));
        let whys: Vec<String> = review.iter().map(|v| sv(v, "why")).collect();
        assert_eq!(
            whys,
            vec!["value_not_wf", "pm_base_missing", "chain_not_found"]
        );
    }

    #[test]
    fn bounds_jsonl_pm_and_chunked_proofs() {
        let brows = vec![
            json!({"chain_id":"001649_111_1_of","upper_node_id":"KR:act:001649:20260701#111-3","op":"pm","base_num":1,"base_den":1,"hi_num":50,"hi_den":100,"unit":"ratio","quote":"표준세율의 100분의 50 범위에서 가감"}),
            json!({"chain_id":"BIG_CHAIN","upper_node_id":"KR:act:001814:20260828#9-3","op":"le","hi_num":4,"hi_den":1,"unit":"ratio","quote":"4배 이내"}),
        ];
        let mut vals = vec![
            json!({"chain_id":"001649_111_1_of","site":"KR:ordin:3040000:2000002:20260101#1","num":150,"den":100,"quote":"150/100","read_by":"machine"}),
            json!({"chain_id":"001649_111_1_of","site":"KR:ordin:3040000:2000003:20260101#1","num":160,"den":100,"quote":"160/100","read_by":"machine"}),
        ];
        for i in 0..25u64 {
            vals.push(json!({"chain_id":"BIG_CHAIN","site":format!("KR:ordin:3040000:20001{i:02}:20260101#1"),"num":4,"den":1,"quote":"4배","read_by":"machine"}));
        }
        let mut review = Vec::new();
        let out = gen_ranges_with_bounds("LawProLocal.Gen", None, Some(&brows), &vals, &mut review)
            .expect("gen");
        assert!(review.is_empty(), "{review:?}");
        assert_eq!(out.len(), 2);
        let pm = out
            .iter()
            .find(|r| r.chain_id == "001649_111_1_of")
            .expect("pm");
        assert_eq!((pm.inside, pm.outside), (1, 1));
        assert!(pm.text.contains(".pm ⟨1, 1⟩ ⟨50, 100⟩"), "{}", pm.text);
        let big = out.iter().find(|r| r.chain_id == "BIG_CHAIN").expect("big");
        assert_eq!((big.inside, big.outside), (25, 0));
        assert!(big.text.contains("import LawProLocal.Gen.Support"));
        assert!(
            big.text
                .contains("LawProLocal.Gen.all_append_true inside_p0_ok")
        );
    }

    fn xorshift64(state: &mut u64) -> u64 {
        let mut x = *state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *state = x;
        x
    }

    fn oracle_holds(b: Bound, v: Frac) -> bool {
        if v.den == 0 {
            return false;
        }
        match b {
            Bound::Le(hi) => v.num * hi.den <= hi.num * v.den,
            Bound::Lt(hi) => v.num * hi.den < hi.num * v.den,
            Bound::Ge(lo) => lo.num * v.den <= v.num * lo.den,
            Bound::Gt(lo) => lo.num * v.den < v.num * lo.den,
            Bound::Between(lo, hi) => {
                lo.num * v.den <= v.num * lo.den && v.num * hi.den <= hi.num * v.den
            }
            Bound::Pm(base, rate) => {
                if rate.num > rate.den {
                    return false;
                }
                let lo_n = base.num * (rate.den - rate.num);
                let hi_n = base.num * (rate.den + rate.num);
                let sc_d = base.den * rate.den;
                lo_n * v.den <= v.num * sc_d && v.num * sc_d <= hi_n * v.den
            }
        }
    }

    #[test]
    fn prop_bounds_oracle_and_site_boundary_invariant() {
        let mut rng = 0x5EED_CAFE_1214_u64;
        for _ in 0..250 {
            let dens = [1u128, 2, 10, 100, 1000];
            let d1 = dens[(xorshift64(&mut rng) as usize) % dens.len()];
            let d2 = dens[(xorshift64(&mut rng) as usize) % dens.len()];
            let dv = dens[(xorshift64(&mut rng) as usize) % dens.len()];
            let n1 = (xorshift64(&mut rng) % 400) as u128;
            let n2 = n1 + (xorshift64(&mut rng) % 400) as u128;
            let nv = (xorshift64(&mut rng) % 800) as u128;
            let r_den = 100u128;
            let r_num = (xorshift64(&mut rng) % 101) as u128;
            let v = Frac { num: nv, den: dv };
            let cases = [
                Bound::Le(Frac { num: n2, den: d2 }),
                Bound::Lt(Frac { num: n2, den: d2 }),
                Bound::Ge(Frac { num: n1, den: d1 }),
                Bound::Gt(Frac { num: n1, den: d1 }),
                Bound::Between(Frac { num: n1, den: d1 }, Frac { num: n2, den: d1 }),
                Bound::Pm(
                    Frac {
                        num: n1.max(1),
                        den: d1,
                    },
                    Frac {
                        num: r_num,
                        den: r_den,
                    },
                ),
            ];
            for b in cases {
                assert_eq!(b.holds(v), Some(oracle_holds(b, v)), "b={b:?} v={v:?}");
            }
        }

        // Shrunk positive control: strict `<` mutant MUST disagree at exact boundary 50/100 <= 50/100.
        let boundary_b = Bound::Le(Frac { num: 50, den: 100 });
        let boundary_v = Frac { num: 50, den: 100 };
        let strict_mutant = boundary_v.num * 100 < 50 * boundary_v.den;
        assert_ne!(boundary_b.holds(boundary_v), Some(strict_mutant));

        // Entry-boundary invariant: reject placeholder lg_code `0000000` and malformed codes.
        let valid_codes = [
            "5690000", "6110000", "6130000", "6260000", "6270000", "6280000", "6300000", "6310000",
            "6410000", "6430000", "6440000", "6470000", "6480000", "6500000", "6530000", "6540000",
        ];
        for i in 0..100u64 {
            let lg = valid_codes[(xorshift64(&mut rng) as usize) % valid_codes.len()];
            let good_site = format!("KR:ordin:{lg}:200{i}:20260101#1");
            assert!(valid_ordin_site(&good_site));
            let bad_site = format!("KR:ordin:0000000:200{i}:20260101#1");
            assert!(!valid_ordin_site(&bad_site));
        }
        assert!(!valid_ordin_site("KR:ordin::2000001:20260101#1"));
        assert!(!valid_ordin_site("KR:ordin:61100ab:2000001:20260101#1"));
        assert!(!valid_ordin_site("KR:ordin:611:2000001:20260101#1"));
        assert!(!valid_ordin_site("KR:ordin:6110000::20260101#1"));
        assert!(!valid_ordin_site("KR:ordin:6110000:2000001:2026#1"));

        let brows = vec![
            json!({"chain_id":"007292_byl1_1_1_rate","upper_node_id":"KR:rule:007292:20260828#byl1","op":"le","hi_num":6,"hi_den":1000,"unit":"ratio","quote":"1천분의 6"}),
        ];
        let vals = vec![
            json!({"chain_id":"007292_byl1_1_1_rate","site":"KR:ordin:0000000:2027331:20250101#byeolpyo-1","num":6,"den":1000,"quote":"6/1000","read_by":"machine"}),
            json!({"chain_id":"007292_byl1_1_1_rate","site":"KR:ordin:6470000:2027331:20250101#byeolpyo-1","num":6,"den":1000,"quote":"6/1000","read_by":"machine"}),
        ];
        let mut review = Vec::new();
        let out = gen_ranges_with_bounds("LawProLocal.Gen", None, Some(&brows), &vals, &mut review)
            .expect("gen");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].inside, 1);
        assert!(!out[0].text.contains("0000000"));
        assert_eq!(review.len(), 1);
        assert_eq!(sv(&review[0], "why"), "placeholder_lg_code");
    }
}
