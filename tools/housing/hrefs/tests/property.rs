//! Deterministic seeded property tests (generator + independent oracle + positive controls)
//! covering every fixed FP / parser defect class in `hrefs` v3.2. Zero external RNG crates.

use std::collections::{BTreeMap, BTreeSet};

use hrefs::doc::{split_body, Doc, MOK_CHARS};
use hrefs::scan::{scan_line, Ctx, LineCtx};
use hrefs::{analyze, detect, filter_families, housing_families, Corpus, Gov};

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + (self.next_u64() as usize % (hi - lo))
    }
    fn pick<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        &slice[self.range(0, slice.len())]
    }
}

const GOV_MD: &str = "\
---
제목: 정부조직법
법령ID: 001618
공포일자: 2026-01-01
시행일자: 2026-01-01
---
##### 제1조 (목적)

국토교통부장관ㆍ행정안전부장관ㆍ국가보훈부장관ㆍ기후에너지환경부장관을 둔다.

## 부칙

행정자치부장관은 행정안전부장관으로, 국가보훈처장은 국가보훈부장관으로, 환경부장관은 기후에너지환경부장관으로 본다.
";

fn wrap_md(title: &str, id: &str, ef: &str, body: &str) -> String {
    format!("---\n제목: {title}\n법령ID: {id}\n공포일자: {ef}\n시행일자: {ef}\n---\n{body}\n")
}

fn gov_fixture() -> Gov {
    let (date, body, buchik) = split_body("정부조직법/법률.md", GOV_MD).expect("gov");
    Gov { date, body, buchik }
}

/// Property 1: External law continuations (`「외부법」 제A조... 및 제B조`), `같은 법`, and `종전의`
/// must NEVER resolve to `Ctx::SelfDoc`; own direct citations must ALWAYS resolve to `Ctx::SelfDoc`.
/// Includes a positive control verifying the oracle catches a broken `SelfDoc` leak.
#[test]
fn prop_external_continuation_never_leaks_self_doc() {
    let mut rng = Rng::new(0xC0DE_0001);
    let ext_laws = [
        "협동조합 기본법",
        "민법",
        "건축법",
        "국토의 계획 및 이용에 관한 법률",
        "지방세법",
    ];
    let conjs = [" 및 ", " 또는 ", ", ", "ㆍ"];
    let (defs, titles) = (BTreeMap::new(), BTreeMap::new());
    let cx = LineCtx {
        defs: &defs,
        titles: &titles,
        family_act: None,
    };

    let mut total_ext_checked = 0usize;
    let mut total_self_checked = 0usize;
    for case in 0..200 {
        let ext = *rng.pick(&ext_laws);
        let conj = *rng.pick(&conjs);
        let a1 = rng.range(1, 80);
        let p1 = rng.range(1, 6);
        let a2 = rng.range(1, 80);
        let p2 = rng.range(1, 6);
        let line = format!(
            "「{ext}」 제{a1}조제{p1}항에 따른 기준{conj}제{a2}조제{p2}항에 따른 요건과 종전의 제{a1}조"
        );
        let refs = scan_line(&line, &cx);
        assert!(
            refs.len() >= 3,
            "seed=0xC0DE_0001 case={case} expected >=3 refs: {refs:#?} line={line}"
        );
        assert!(
            refs.iter().all(|r| r.ctx != Ctx::SelfDoc),
            "seed=0xC0DE_0001 case={case} external continuation leaked SelfDoc: {refs:#?} line={line}"
        );
        total_ext_checked += refs.len();

        // Separate sentence with own self-doc reference MUST resolve to SelfDoc.
        let own = rng.range(1, 90);
        let own_line = format!("사업주체는 제{own}조제1항에 따라 신청해야 한다.");
        let own_refs = scan_line(&own_line, &cx);
        assert_eq!(own_refs.len(), 1, "case={case} own_line={own_line}");
        assert_eq!(own_refs[0].ctx, Ctx::SelfDoc);
        assert_eq!(own_refs[0].art, (own as u32, 0));
        total_self_checked += 1;
    }
    assert!(total_ext_checked >= 600);
    assert_eq!(total_self_checked, 200);

    // Positive control: a known-bad direct self citation ("제12조") MUST trigger the SelfDoc oracle.
    let bad_refs = scan_line("제12조제1항에 따른다.", &cx);
    assert!(
        bad_refs.iter().any(|r| r.ctx == Ctx::SelfDoc),
        "positive control failed: SelfDoc detector did not fire"
    );
}

/// Property 2: Multi-line `<img ...> ... </img>` blocks must be completely excluded from
/// `Doc::line_loc`, while every real body line outside `<img>` remains indexed.
#[test]
fn prop_img_block_isolation() {
    let mut rng = Rng::new(0xC0DE_0002);
    let mut img_lines_skipped = 0usize;
    let mut body_lines_kept = 0usize;

    for case in 0..100 {
        let bogus_art = rng.range(400, 999);
        let real_art = rng.range(2, 20);
        let inner_n = rng.range(1, 5);
        let mut body = format!(
            "##### 제1조 (기준)\n\n**①** 제{real_art}조에 따른다.\n<img src=\"f_{case}\">\n"
        );
        for k in 0..inner_n {
            body.push_str(&format!("  제{}조제1항 산식 줄 {k}\n", bogus_art + k));
        }
        body.push_str(&format!(
            "</img>\n**②** 제{real_art}조를 준용한다.\n\n##### 제{real_art}조 (대상)\n\n**①** 본문.\n"
        ));
        let d = Doc::parse(
            "주택법/법률.md",
            "KR:act:001809:20260101",
            &wrap_md("주택법", "001809", "2026-01-01", &body),
        )
        .expect("parse");
        let active_lines: Vec<&str> = d
            .line_loc
            .iter()
            .enumerate()
            .filter_map(|(i, loc)| loc.map(|_| d.lines[i].as_str()))
            .collect();
        for k in 0..inner_n {
            let needle = format!("제{}조", bogus_art + k);
            assert!(
                !active_lines.iter().any(|l| l.contains(&needle)),
                "seed=0xC0DE_0002 case={case} leaked <img> citation {needle}"
            );
            img_lines_skipped += 1;
        }
        assert!(
            active_lines
                .iter()
                .any(|l| l.contains(&format!("제{real_art}조를 준용한다"))),
            "seed=0xC0DE_0002 case={case} dropped post-<img> body line"
        );
        body_lines_kept += 1;
    }
    assert!(img_lines_skipped >= 100);
    assert_eq!(body_lines_kept, 100);

    // Positive control: unenclosed bogus citation in body IS detected by analyze().
    let mut body_bad = String::from("##### 제1조 (기준)\n\n**①** 제999조에 따른다.\n");
    body_bad.push_str("##### 제2조 (대상)\n\n**①** 본문.\n");
    let d_bad = Doc::parse(
        "주택법/법률.md",
        "KR:act:001809:20260101",
        &wrap_md("주택법", "001809", "2026-01-01", &body_bad),
    )
    .expect("parse");
    let c = Corpus {
        docs: vec![d_bad],
        records: vec![],
        gov: gov_fixture(),
    };
    let rep = analyze(&c, &filter_families(&c, &housing_families()), 20261213).expect("analyze");
    assert!(
        rep.candidates
            .iter()
            .any(|x| x.kind == "missing_target" && x.target.contains("제999조")),
        "positive control failed: unenclosed missing_target did not fire"
    );
}

/// Property 3: Excluded non-abolished terms (`주무부`, `관계부`, `소관부`, `국토부`, role titles,
/// local police/offices, historical ordinance numbers) must emit 0 `stale_agency` hits across
/// seeded combinations, while genuine abolished ministries (`행정자치부`, `국가보훈처`, `환경부`)
/// must emit 100% hits.
#[test]
fn prop_agency_exclusions_vs_abolished_oracle() {
    let mut rng = Rng::new(0xC0DE_0003);
    let gov = gov_fixture();
    let now = detect::gov_tokens(&gov.body);
    let old = detect::gov_tokens(&gov.buchik);

    let safe_phrases = [
        "주무부장관",
        "관계부령",
        "소관부처",
        "국토부령",
        "국토교통부장관",
        "행정안전부장관",
        "국가보훈부장관",
        "부구청장",
        "자치구청장",
        "시ㆍ도경찰청장",
        "지방국토관리청장",
        "건설교통부령 제344호",
        "건설교통부령 제577호",
    ];
    let abolished = [
        ("행정자치부장관", "행정자치부"),
        ("국가보훈처장", "국가보훈처"),
        ("환경부장관", "환경부"),
    ];

    for case in 0..150 {
        let n_safe = rng.range(2, 6);
        let mut parts: Vec<&str> = (0..n_safe).map(|_| *rng.pick(&safe_phrases)).collect();
        let include_bad = case % 2 == 1;
        let expected_bad: BTreeSet<&str> = if include_bad {
            let (phrase, canon) = *rng.pick(&abolished);
            parts.push(phrase);
            BTreeSet::from([canon])
        } else {
            BTreeSet::new()
        };
        let sentence = parts.join(" 및 ");
        let flagged: BTreeSet<String> = detect::agency_tokens(&sentence)
            .into_iter()
            .filter_map(|(_, name)| {
                let st = detect::agency_status(&name, &now, &old);
                (st == "former" || st == "unknown").then_some(name)
            })
            .collect();
        let expected_owned: BTreeSet<String> =
            expected_bad.iter().map(|s| (*s).to_string()).collect();
        assert_eq!(
            flagged, expected_owned,
            "seed=0xC0DE_0003 case={case} sentence={sentence}"
        );
    }
}

/// Property 4: `orphan_delegation` must NOT fire when a subordinate article title matches
/// (ignoring whitespace and trailing `등`) or inside parenthetical definitions
/// (`(...으로 정하는 것을 말한다)`), and MUST fire when neither citation nor title match exists.
#[test]
fn prop_orphan_delegation_title_and_parenthetical_oracle() {
    let mut rng = Rng::new(0xC0DE_0004);
    let titles = [
        "수해방지",
        "임대조건신고",
        "하자보수청구",
        "공사비검증",
        "입주자선정",
    ];

    for case in 0..100 {
        let base_title = *rng.pick(&titles);
        let art_no = rng.range(10, 80);
        let mode = case % 3;
        let (act_body, rule_body, expect_orphan) = match mode {
            0 => (
                // Matching title with trailing `등` -> NOT orphan
                format!(
                    "##### 제{art_no}조 ({base_title} 등)\n\n**①** 필요한 사항은 국토교통부령으로 정한다.\n"
                ),
                format!("##### 제5조 ({base_title})\n\n**①** 세부 기준을 정한다.\n"),
                false,
            ),
            1 => (
                // Parenthetical definition `(...국토교통부령으로 정하는 것을 말한다)` -> NOT orphan
                format!(
                    "##### 제{art_no}조 (특례)\n\n**①** 대상자(국토교통부령으로 정하는 것을 말한다)는 제출한다.\n"
                ),
                "##### 제5조 (무관한조문)\n\n**①** 본문.\n".to_string(),
                false,
            ),
            _ => (
                // Positive control: genuine unimplemented delegation -> MUST fire
                format!(
                    "##### 제{art_no}조 (미구현위임_{case})\n\n**①** 절차와 기준은 국토교통부령으로 정한다.\n"
                ),
                "##### 제5조 (전혀다른제목)\n\n**①** 본문.\n".to_string(),
                true,
            ),
        };
        let docs = vec![
            Doc::parse(
                "주택법/법률.md",
                "KR:act:001809:20260101",
                &wrap_md("주택법", "001809", "2026-01-01", &act_body),
            )
            .expect("act"),
            Doc::parse(
                "주택법/시행규칙.md",
                "KR:rule:008242:20260101",
                &wrap_md("주택법 시행규칙", "008242", "2026-01-01", &rule_body),
            )
            .expect("rule"),
        ];
        let c = Corpus {
            docs,
            records: vec![],
            gov: gov_fixture(),
        };
        let rep =
            analyze(&c, &filter_families(&c, &housing_families()), 20261213).expect("analyze");
        let has_orphan = rep.candidates.iter().any(|x| x.kind == "orphan_delegation");
        assert_eq!(
            has_orphan, expect_orphan,
            "seed=0xC0DE_0004 case={case} mode={mode} cands={:#?}",
            rep.candidates
        );
    }
}

/// Property 5: `목` (`가목`..`하목`) parser + target check matches an independent oracle map
/// across 150 seeded live / deleted / absent subitem configurations (generalizing H3 `c14`).
#[test]
fn prop_subitem_mok_matches_oracle() {
    let mut rng = Rng::new(0xC0DE_0005);

    for case in 0..150 {
        let item_n = rng.range(1, 15);
        let item_m = if case % 3 == 0 { rng.range(1, 4) } else { 0 };
        let item_hdr = if item_m == 0 {
            format!("{item_n}")
        } else {
            format!("{item_n}의{item_m}")
        };
        let item_cite = if item_m == 0 {
            format!("제{item_n}호")
        } else {
            format!("제{item_n}호의{item_m}")
        };
        let count = rng.range(2, 7);
        let mut oracle: BTreeMap<char, Option<bool>> = BTreeMap::new();
        let mut body = format!("##### 제2조 (정의)\n\n다음 각 호와 같다.\n  {item_hdr}\\. 기준\n");
        for &ch in &MOK_CHARS[..count] {
            let deleted = rng.next_u64().is_multiple_of(4);
            oracle.insert(ch, Some(deleted));
            if deleted {
                body.push_str(&format!("    {ch}\\. 삭제 <2020.1.1>\n"));
            } else {
                body.push_str(&format!("    {ch}\\. 유효 항목\n"));
            }
        }
        // Pick a target `목` from first `count + 2` letters (covers live, deleted, and missing!)
        let target_ch = MOK_CHARS[rng.range(0, (count + 2).min(MOK_CHARS.len()))];
        let expected_kind = match oracle.get(&target_ch).copied().flatten() {
            None => Some("missing_target"),
            Some(true) => Some("deleted_target"),
            Some(false) => None,
        };
        body.push_str(&format!(
            "\n##### 제10조 (준용)\n\n**①** 제2조{item_cite}{target_ch}목에 따른다.\n"
        ));
        let d = Doc::parse(
            "주택공급에관한규칙/국토교통부령.md",
            "KR:rule:008243:20260101",
            &wrap_md("주택공급에 관한 규칙", "008243", "2026-01-01", &body),
        )
        .expect("parse");
        let c = Corpus {
            docs: vec![d],
            records: vec![],
            gov: gov_fixture(),
        };
        let rep =
            analyze(&c, &filter_families(&c, &housing_families()), 20261213).expect("analyze");
        let got_kind = rep
            .candidates
            .iter()
            .find(|x| x.kind == "missing_target" || x.kind == "deleted_target")
            .map(|x| x.kind.as_str());
        assert_eq!(
            got_kind, expected_kind,
            "seed=0xC0DE_0005 case={case} cite=제2조{item_cite}{target_ch}목 oracle={oracle:?} cands={:#?}",
            rep.candidates
        );
    }
}
