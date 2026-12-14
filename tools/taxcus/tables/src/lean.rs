//! 읽은 표를 Lean 파일로 쓴다. 확인이 성립하면 `… = true`, 아니면 `… = false`와 처음 어긋난 값을
//! 정리로 남긴다(빌드를 깨지 않고 불일치 후보를 증명으로 남김).

use crate::check;
use crate::row::Bracket;
use std::fmt::Write as _;

/// 문서 주석 안에 넣을 글: 줄바꿈을 공백으로, 주석 여닫이 글자를 띄운다.
pub fn doc_safe(s: &str) -> String {
    s.replace('\n', " ")
        .replace("/-", "/ -")
        .replace("-/", "- /")
}

fn opt(v: Option<u128>) -> String {
    match v {
        Some(x) => format!("some {x}"),
        None => "none".into(),
    }
}

fn bracket_lit(b: &Bracket) -> String {
    format!(
        "{{ lo := {}, loIncl := {}, hi := {}, hiIncl := {}, base := {}, rate := ⟨{}, {}⟩, anchor := {}, anchorStated := {} }}",
        b.lo, b.lo_incl, opt(b.hi), b.hi_incl, b.base, b.rate.num, b.rate.den, b.anchor, b.anchor_stated
    )
}

pub struct Header<'a> {
    pub name: &'a str,
    pub title: &'a str,
    pub law_id: &'a str,
    pub mst: &'a str,
    pub ef_yd: &'a str,
    pub article: &'a str,
    pub block_sha256: &'a str,
    pub node: &'a str,
    pub source_file: &'a str,
    pub source_sha256: &'a str,
}

pub fn table_file(h: &Header, rows: &[Bracket]) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "/-");
    let _ = writeln!(
        s,
        "@source law_id={} mst={} ef_yd={} article={} block_sha256={}",
        h.law_id, h.mst, h.ef_yd, h.article, h.block_sha256
    );
    let _ = writeln!(s, "{}", doc_safe(h.title));
    let _ = writeln!(s, "node: {}", h.node);
    let _ = writeln!(
        s,
        "원문: 법제처 get_article 응답 {} (sha256 {})",
        h.source_file, h.source_sha256
    );
    let _ = writeln!(s, "생성: tools/taxcus/tables (손으로 고치지 않음)");
    let _ = writeln!(s, "-/");
    let _ = writeln!(s, "import TaxCus.Bracket\n");
    let _ = writeln!(s, "namespace TaxCus.Tables.{}", h.name);
    let _ = writeln!(s, "open TaxCus\n");
    for (i, b) in rows.iter().enumerate() {
        let _ = writeln!(
            s,
            "/-- 원문 줄 {}: 「{}」 「{}」 -/",
            i,
            doc_safe(&b.cond_text),
            doc_safe(&b.rate_text)
        );
        let _ = writeln!(s, "def r{i} : Bracket :=\n  {}\n", bracket_lit(b));
    }
    let names: Vec<String> = (0..rows.len()).map(|i| format!("r{i}")).collect();
    let _ = writeln!(s, "def rows : List Bracket := [{}]\n", names.join(", "));

    if check::wf(rows) {
        let _ = writeln!(
            s,
            "/-- ①②③ 0에서 시작해 빈틈·겹침 없이 끝까지 가고, 경계마다 한쪽만 닫혔다. -/"
        );
        let _ = writeln!(s, "theorem wf_ok : wf rows = true := by decide +kernel\n");
        let start = check::start_of(rows);
        if start == 0 {
            let _ = writeln!(s, "/-- ①② 모든 금액(원)이 정확히 한 줄에 든다. -/");
            let _ = writeln!(
                s,
                "theorem exactlyOne (x : Nat) : ivCount (rows.map Bracket.iv) x = 1 :=\n  wf_zero_exactlyOne wf_ok (by decide +kernel) x\n"
            );
        } else {
            let _ = writeln!(
                s,
                "/-- 표가 다루기 시작하는 금액(원). 그 아래 금액은 어느 줄에도 없다. -/"
            );
            let _ = writeln!(
                s,
                "theorem start_eq : startOf rows = {start} := by decide +kernel\n"
            );
            let _ = writeln!(s, "/-- ①② 시작 금액 이상의 모든 금액(원)이 정확히 한 줄에 들고, 그 아래는 0줄이다. -/");
            let _ = writeln!(
                s,
                "theorem exactlyOne (x : Nat) : ivCount (rows.map Bracket.iv) x = if {start} ≤ x then 1 else 0 := by\n  rw [wf_exactlyOne wf_ok x, start_eq]\n"
            );
        }
    } else {
        let _ = writeln!(
            s,
            "/-- 불일치 후보: ①②③ 가운데 하나 이상이 성립하지 않는다. -/"
        );
        let _ = writeln!(
            s,
            "theorem wf_fails : wf rows = false := by decide +kernel\n"
        );
    }
    if check::cont(rows) {
        let _ = writeln!(
            s,
            "/-- ④ 경계마다 앞 줄 식과 뒤 줄 식이 같은 세액을 준다. -/"
        );
        let _ = writeln!(
            s,
            "theorem cont_ok : cont rows = true := by decide +kernel\n"
        );
    } else {
        let bad = match check::cont_bad(rows) {
            Some((i, a, b)) => format!("some ({i}, {a}, {b})"),
            None => "none".into(),
        };
        let _ = writeln!(s, "/-- 불일치 후보: ④ 경계에서 두 줄 식이 다른 세액을 준다(처음 어긋난 줄, 뒤 줄 식 값, 앞 줄 식 값). -/");
        let _ = writeln!(
            s,
            "theorem cont_fails : cont rows = false := by decide +kernel\n"
        );
        let _ = writeln!(
            s,
            "theorem cont_first_bad : contBad 0 rows = {bad} := by decide +kernel\n"
        );
    }
    if check::anchors_ok(rows) {
        let _ = writeln!(
            s,
            "/-- 세율 칸의 「○○원을 초과하는 금액」이 그 줄 아래 경계와 같다. -/"
        );
        let _ = writeln!(
            s,
            "theorem anchors_ok : anchorsOk rows = true := by decide +kernel\n"
        );
    } else {
        let _ = writeln!(
            s,
            "/-- 불일치 후보: 세율 칸의 「○○원을 초과하는 금액」이 그 줄 아래 경계와 다르다. -/"
        );
        let _ = writeln!(
            s,
            "theorem anchors_fails : anchorsOk rows = false := by decide +kernel\n"
        );
    }
    let mono = check::rates_mono(rows);
    let _ = writeln!(s, "/-- 세율이 줄마다 줄지 않는가(성질 기록, 후보 아님). -/");
    let _ = writeln!(
        s,
        "theorem rates_mono : ratesMono rows = {mono} := by decide +kernel\n"
    );
    let _ = writeln!(s, "end TaxCus.Tables.{}", h.name);
    s
}

pub struct PairOut<'a> {
    pub a: &'a str,
    pub b: &'a str,
    pub k: u128,
    pub why: &'a str,
}

pub fn pairs_file(pairs: &[(PairOut, Option<usize>)]) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "/-\n⑤ 두 문서의 같은 표 맞대기. 생성: tools/taxcus/tables (손으로 고치지 않음)\n-/"
    );
    let mut imports: Vec<&str> = pairs.iter().flat_map(|(p, _)| [p.a, p.b]).collect();
    imports.sort_unstable();
    imports.dedup();
    for i in &imports {
        let _ = writeln!(s, "import TaxCus.Tables.{i}");
    }
    let _ = writeln!(s, "\nnamespace TaxCus.Tables.Pairs\nopen TaxCus\n");
    for (p, bad) in pairs {
        let _ = writeln!(s, "/-- {} -/", doc_safe(p.why));
        match bad {
            None => {
                let _ = writeln!(
                    s,
                    "theorem {}_{} : scaledEq {} {}.rows {}.rows = true := by decide +kernel\n",
                    p.a, p.b, p.k, p.a, p.b
                );
            }
            Some(i) => {
                let _ = writeln!(s, "theorem {}_{}_fails : scaledEq {} {}.rows {}.rows = false := by decide +kernel\n", p.a, p.b, p.k, p.a, p.b);
                let _ = writeln!(s, "theorem {}_{}_first_bad : scaledBad {} 0 {}.rows {}.rows = some {} := by decide +kernel\n", p.a, p.b, p.k, p.a, p.b, i);
            }
        }
    }
    let _ = writeln!(s, "end TaxCus.Tables.Pairs");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::Ratio;

    #[test]
    fn doc_safe_breaks_comment_marks() {
        assert_eq!(doc_safe("a -/ b /- c\nd"), "a - / b / - c d");
    }

    #[test]
    fn emits_fail_form_for_bad_table() {
        let mk = |lo, hi, base, n, anchor| Bracket {
            lo,
            lo_incl: lo == 0,
            hi,
            hi_incl: true,
            base,
            rate: Ratio { num: n, den: 100 },
            anchor,
            anchor_stated: anchor != 0,
            cond_text: "x".into(),
            rate_text: "y".into(),
        };
        let rows = vec![mk(0, Some(100), 0, 10, 0), mk(100, None, 12, 20, 100)];
        let h = Header {
            name: "T",
            title: "t",
            law_id: "1",
            mst: "2",
            ef_yd: "3",
            article: "4",
            block_sha256: "h",
            node: "n",
            source_file: "f",
            source_sha256: "s",
        };
        let out = table_file(&h, &rows);
        assert!(out.contains("theorem wf_ok"));
        assert!(out.contains("theorem cont_fails"));
        assert!(out.contains("contBad 0 rows = some (1, 12, 10)"));
    }
}
