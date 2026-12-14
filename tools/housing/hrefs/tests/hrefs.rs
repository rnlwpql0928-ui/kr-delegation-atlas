//! 실제 법령 원문 꼴의 짧은 조각으로 각 검사기의 맞는 경우와 비켜 가는 경우, 실패 길을 본다.

use std::collections::BTreeMap;

use hrefs::detect;
use hrefs::doc::{split_body, Doc};
use hrefs::scan::{scan_line, Ctx, LineCtx};
use hrefs::{analyze, family, load, Candidate, Corpus, Family, Gov};

fn md(title: &str, law_id: &str, date: &str, body: &str) -> String {
    format!(
        "---\n제목: {title}\n법령MST: 1\n법령ID: '{law_id}'\n법령구분: 법률\n소관부처:\n- 국토교통부\n시행일자: {date}\n첨부파일:\n- 별표번호: '0001'\n  제목: 삭제\n---\n\n# {title}\n\n{body}"
    )
}

const ACT: &str = r#"## 제1장 총칙

##### 제1조 (목적)

이 법은 주택의 건설ㆍ공급 및 관리에 필요한 사항을 정한다.

##### 제2조 (정의)

**①** 이 법에서 사용하는 용어의 뜻은 다음과 같다.

  1\. "주택"이란 세대의 구성원이 장기간 독립된 주거생활을 할 수 있는 구조로 된 건축물을 말한다.
  2\. "단독주택"이란 1세대가 하나의 건축물 안에서 독립된 주거생활을 할 수 있는 구조로 된 주택을 말하며, 그 종류와 범위는 대통령령으로 정한다.

**②** 삭제 <2020. 1. 23.>

##### 제3조 삭제 <2016. 1. 19.>

##### 제4조 (주택건설사업 등의 등록)

**①** 연간 대통령령으로 정하는 호수 이상의 주택건설사업을 시행하려는 자는 국토교통부령으로 정하는 바에 따라 국토교통부장관에게 등록하여야 한다.

##### 제5조 (기간)

기획재정부장관은 2025년 12월 31일까지 100분의 20(25퍼센트) 범위에서 3분의 2(66.7퍼센트)를 정한다. <개정 2020. 1. 23.>

## 부칙

##### 제1조 (시행일)

이 법은 제999조에 따라 2019년 1월 1일까지 시행한다.
"#;

const DECREE: &str = r#"##### 제1조 (목적)

이 영은 「주택법」(이하 "법"이라 한다) 제1조에서 위임된 사항을 규정한다.

##### 제2조 (단독주택의 종류)

법 제2조제1항제2호에 따른 단독주택은 다음과 같다.

##### 제3조 (인용 시험)

**①** 법 제999조에 따른다.

**②** 법 제3조 및 법 제2조제2항에 따른다.

**③** 법 제2조제1항제9호에 따른다.

**④** 「건축법」 제999조 및 제998조와 같은 법 제997조에 따른다.

**⑤** 법 제1조부터 제2조까지에 따른다.
"#;

const DECREE2: &str = r#"##### 제7조 (적용범위)

**①** 이 영은 「주택법」(이하 "법"이라 한다) 제1조에 따른 주택에 적용한다.
"#;

const RULE: &str = r#"##### 제2조 (적용)

「주택건설기준 등에 관한 규정」(이하 "영"이라 한다) 제7조제6항에 따라 다음 각 호의 기준을 정한다.

##### 제3조 (기준)

**①** 영 제7조제1항에 따른 기준은 다음과 같다.
"#;

const GOV: &str = "---\n제목: 정부조직법\n법령ID: '000004'\n시행일자: 2026-10-02\n---\n##### 제26조 (행정각부)\n\n재정경제부장관ㆍ국토교통부장관ㆍ기후에너지환경부장관을 둔다.\n\n## 부칙\n\n기획재정부장관은 재정경제부장관으로 본다.\n";

fn corpus() -> Corpus {
    let p = |key: &str, id: &str, title: &str, law: &str, date: &str, body: &str| {
        Doc::parse(key, id, &md(title, law, date, body)).expect("parse")
    };
    let docs = vec![
        p(
            "주택법/법률.md",
            "KR:act:001809:20270309",
            "주택법",
            "001809",
            "2027-03-09",
            ACT,
        ),
        p(
            "주택법/시행령.md",
            "KR:decree:004949:20261124",
            "주택법 시행령",
            "004949",
            "2026-11-24",
            DECREE,
        ),
        p(
            "주택건설기준등에관한규정/대통령령.md",
            "KR:decree:004948:20260908",
            "주택건설기준 등에 관한 규정",
            "004948",
            "2026-09-08",
            DECREE2,
        ),
        p(
            "주택건설기준등에관한규칙/국토교통부령.md",
            "KR:rule:008240:20260729",
            "주택건설기준 등에 관한 규칙",
            "008240",
            "2026-07-29",
            RULE,
        ),
    ];
    let (date, body, buchik) = split_body("정부조직법/법률.md", GOV).expect("gov");
    Corpus {
        docs,
        records: vec![],
        gov: Gov { date, body, buchik },
    }
}

fn fams() -> Vec<Family> {
    vec![family(
        "주택법",
        "주택법/법률.md",
        &["주택법/시행령.md", "주택건설기준등에관한규정/대통령령.md"],
        &["주택건설기준등에관한규칙/국토교통부령.md"],
    )]
}

fn run() -> Vec<Candidate> {
    match analyze(&corpus(), &fams(), 20261211) {
        Ok(r) => r.candidates,
        Err(e) => panic!("analyze 실패: {e}"),
    }
}

fn count(c: &[Candidate], kind: &str, file: &str, needle: &str) -> usize {
    c.iter()
        .filter(|x| x.kind == kind && x.file == file && x.target.contains(needle))
        .count()
}

const DEC: &str = "주택법/시행령.md";
const ACTF: &str = "주택법/법률.md";

#[test]
fn d1_missing_article_hit_and_external_skip() {
    let c = run();
    // 「건축법」 제999조는 바깥 법령이라 빼고, 법 제999조 하나만 남는다.
    assert_eq!(count(&c, "missing_target", DEC, "#999 「"), 1, "{c:#?}");
    let hit = c
        .iter()
        .find(|x| x.kind == "missing_target" && x.target.contains("#999 「"))
        .expect("hit");
    assert!(hit.evidence.contains("법 제999조에 따른다"));
    assert_eq!(hit.version_note, "version_lag: 2026-11-24 vs 2027-03-09");
    assert_eq!(hit.node_id, "KR:decree:004949:20261124#3-1");
    assert_eq!(hit.method, "기계 검사");
    assert!(!hit.human_checked);
}

#[test]
fn d1_missing_item_hit_existing_item_near_miss() {
    let c = run();
    assert_eq!(count(&c, "missing_target", DEC, "#2-1-9 "), 1);
    assert!(!c.iter().any(|x| x.target.contains("#2-1-2 ")));
}

#[test]
fn d2_deleted_article_and_paragraph_but_not_range_middle() {
    let c = run();
    assert_eq!(count(&c, "deleted_target", DEC, "#3 「"), 1);
    assert_eq!(count(&c, "deleted_target", DEC, "#2-2 「"), 1);
    assert!(!c.iter().any(|x| x.target.contains("#1 「")));
}

#[test]
fn abbreviation_follows_own_definition() {
    let c = run();
    let file = "주택건설기준등에관한규칙/국토교통부령.md";
    let hit: Vec<&Candidate> = c
        .iter()
        .filter(|x| x.file == file && x.kind == "missing_target")
        .collect();
    assert_eq!(hit.len(), 1, "{hit:#?}");
    assert!(hit[0].target.contains("KR:decree:004948:20260908#7-6 "));
    assert_eq!(hit[0].version_note, "version_lag: 2026-07-29 vs 2026-09-08");
    assert!(!c.iter().any(|x| x.target.contains("#7-1 ")));
}

#[test]
fn d3_orphan_delegation_hit_and_cited_near_miss() {
    let c = run();
    let orphan: Vec<&Candidate> = c.iter().filter(|x| x.kind == "orphan_delegation").collect();
    assert_eq!(orphan.len(), 2, "{orphan:#?}");
    assert!(orphan
        .iter()
        .all(|x| x.node_id == "KR:act:001809:20270309#4-1"));
    assert!(orphan
        .iter()
        .any(|x| x.target.starts_with("'대통령령으로 정하'")));
    assert!(orphan
        .iter()
        .any(|x| x.target.starts_with("'국토교통부령으로 정하'")));
    assert!(!c
        .iter()
        .any(|x| x.kind == "orphan_delegation" && x.node_id.ends_with("#2-1")));
}

#[test]
fn d4_d5_d6_on_act_and_buchik_excluded() {
    let c = run();
    assert_eq!(count(&c, "number_words", ACTF, "100분의 20"), 1);
    assert_eq!(count(&c, "number_words", ACTF, "3분의 2"), 0);
    assert_eq!(
        count(
            &c,
            "stale_agency",
            ACTF,
            "agency:기획재정부 (정부조직법 부칙에만"
        ),
        1
    );
    assert_eq!(count(&c, "stale_agency", ACTF, "agency:국토교통부"), 0);
    assert_eq!(count(&c, "stale_date", ACTF, "date:2025-12-31"), 1);
    // 부칙 줄은 보지 않는다.
    assert!(!c.iter().any(|x| x.target.contains("2019-01-01")));
    assert_eq!(count(&c, "missing_target", ACTF, "#999 「"), 0);
}

fn empty<'a>(
    d: &'a BTreeMap<String, Option<String>>,
    t: &'a BTreeMap<String, String>,
) -> LineCtx<'a> {
    LineCtx {
        defs: d,
        titles: t,
        family_act: None,
    }
}

#[test]
fn range_expansion_articles_and_paragraphs() {
    let (d, t) = (BTreeMap::new(), BTreeMap::new());
    let cx = empty(&d, &t);
    let r = scan_line("제3조부터 제5조까지의 규정에 따른다.", &cx);
    let got: Vec<((u32, u32), bool)> = r.iter().map(|x| (x.art, x.intermediate)).collect();
    assert_eq!(got, vec![((3, 0), false), ((4, 0), true), ((5, 0), false)]);
    let r2 = scan_line("제7조제1항부터 제3항까지의 규정", &cx);
    let paras: Vec<Option<u32>> = r2.iter().map(|x| x.para).collect();
    assert_eq!(paras, vec![Some(1), Some(2), Some(3)]);
    assert!(r2.iter().all(|x| x.art == (7, 0)));
}

#[test]
fn same_article_and_branch_items() {
    let (d, t) = (BTreeMap::new(), BTreeMap::new());
    let cx = empty(&d, &t);
    // 주택법 제13조 5의3호 원문 꼴
    let r = scan_line("  5의3\\. 제90조제4항을 위반하여 이 법에서 정한 사업이나 업무를 수행 또는 시공하기 위하여 같은 조 제2항의 행위를 교사하거나 방조한 경우", &cx);
    assert_eq!(r.len(), 2);
    assert_eq!((r[1].art, r[1].para), ((90, 0), Some(2)));
    let r = scan_line(
        "제11조의3제8항 각 호의 사항과 제5조제1항제1호의2 및 제3호",
        &cx,
    );
    let got: Vec<_> = r.iter().map(|x| (x.art, x.para, x.item)).collect();
    assert_eq!(
        got,
        vec![
            ((11, 3), Some(8), None),
            ((5, 0), Some(1), Some((1, 2))),
            ((5, 0), Some(1), Some((3, 0)))
        ]
    );
}

#[test]
fn external_quoted_and_same_law_skipped() {
    let (d, t) = (BTreeMap::new(), BTreeMap::new());
    let cx = empty(&d, &t);
    let r = scan_line("「건축법」 제11조 및 제14조와 같은 법 제20조에 따른다", &cx);
    assert_eq!(r.len(), 3);
    assert_eq!(r[0].ctx, Ctx::Quoted(None));
    assert_eq!(r[1].ctx, Ctx::Quoted(None));
    assert_eq!(r[2].ctx, Ctx::GateunSkip);
    let r = scan_line("부칙 제2조에 따라 같은 법 시행령 제5조를 본다", &cx);
    assert_eq!(r[0].ctx, Ctx::Buchik);
    assert_eq!(r[1].ctx, Ctx::OtherLaw);
}

#[test]
fn real_rule_snippet_two_abbreviations() {
    // 민간임대주택에 관한 특별법 시행규칙 330행 꼴: 법 + 정의 문장 바로 뒤 인용
    let mut defs = BTreeMap::new();
    defs.insert(
        "법".to_string(),
        Some("민간임대주택에관한특별법/법률.md".to_string()),
    );
    let mut titles = BTreeMap::new();
    titles.insert(
        "민간임대주택에관한특별법시행령".to_string(),
        "민간임대주택에관한특별법/시행령.md".to_string(),
    );
    let cx = LineCtx {
        defs: &defs,
        titles: &titles,
        family_act: Some("민간임대주택에관한특별법/법률.md"),
    };
    let r = scan_line("**①** 법 제5조제1항 및 「민간임대주택에 관한 특별법 시행령」(이하 \"영\"이라 한다) 제4조제1항에 따라 임대사업자로 등록하려는 자는", &cx);
    assert_eq!(r.len(), 2);
    assert_eq!(
        r[0].ctx,
        Ctx::Abbrev("민간임대주택에관한특별법/법률.md".into())
    );
    assert_eq!(
        r[1].ctx,
        Ctx::Abbrev("민간임대주택에관한특별법/시행령.md".into())
    );
    assert_eq!(r[1].art, (4, 0));
    // 같은 법: 앞 법령이 이 묶음 법률(줄임말 법)이면 그 법률로 본다.
    let r = scan_line("법 제5조에 따른 신고 또는 같은 법 제6조에 따른 변경", &cx);
    assert_eq!(
        r[1].ctx,
        Ctx::Abbrev("민간임대주택에관한특별법/법률.md".into())
    );
}

#[test]
fn number_words_hits_and_near_misses() {
    assert!(detect::number_words("3분의 2(66.7퍼센트) 및 2년(24개월), 6개월(180일)").is_empty());
    assert_eq!(detect::number_words("100분의 20(25퍼센트)").len(), 1);
    assert_eq!(detect::number_words("1년(6개월)").len(), 1);
    assert_eq!(detect::number_words("50퍼센트(100분의 40)").len(), 1);
}

#[test]
fn stale_dates_ignore_tags_and_future() {
    assert!(detect::stale_dates(
        &detect::strip_tags("2027년 1월 1일까지 <개정 2020. 1. 1.>"),
        20261211
    )
    .is_empty());
    assert!(
        detect::stale_dates(&detect::strip_tags("[시행일 : 2025. 1. 1.] 까지"), 20261211)
            .is_empty()
    );
    assert_eq!(detect::stale_dates("2025. 12. 31.까지", 20261211).len(), 1);
    assert!(detect::stale_dates("2020년 1월 1일부터 시행", 20261211).is_empty());
    assert_eq!(
        detect::stale_dates("2026년 6월 30일(공휴일인 경우 그 다음 날) 까지", 20261211).len(),
        1
    );
}

#[test]
fn agency_tokens_exact_names() {
    let now = detect::gov_tokens("기후에너지환경부장관ㆍ국토교통부장관을 둔다");
    let old = detect::gov_tokens("환경부장관은 기후에너지환경부장관으로 본다");
    assert_eq!(detect::agency_status("환경부", &now, &old), "former");
    assert_eq!(detect::agency_status("국토교통부", &now, &old), "current");
    assert_eq!(
        detect::agency_status("지방국토관리청", &now, &old),
        "excluded"
    );
    assert_eq!(detect::agency_status("문화재청", &now, &old), "unknown");
    let t: Vec<String> =
        detect::agency_tokens("환경부장관과 국토교통부령 및 시장ㆍ군수ㆍ구청장의 신청")
            .into_iter()
            .map(|x| x.1)
            .collect();
    assert_eq!(t, vec!["환경부".to_string(), "국토교통부".to_string()]);
}

#[test]
fn missing_md_file_error_names_it() {
    let dir = std::env::temp_dir().join(format!("hrefs_t_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let b = dir.join("bundle.json");
    std::fs::write(
        &b,
        r#"{"records":[{"id":"KR:act:000001:20260101","folder":"없는폴더","file":"법률.md"}]}"#,
    )
    .expect("write");
    let err = match load(&dir, &b) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("오류가 나야 함"),
    };
    assert!(err.contains("없는폴더") && err.contains("법률.md"), "{err}");
    let bad = dir.join("bad.json");
    std::fs::write(&bad, "{ not json").expect("write");
    let err = match load(&dir, &bad) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("오류가 나야 함"),
    };
    assert!(err.contains("bundle 오류"), "{err}");
}

#[test]
fn bad_front_matter_is_error() {
    let e = Doc::parse("주택법/법률.md", "KR:act:001809:20270309", "# 주택법\n본문")
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(
        e.contains("front matter") && e.contains("주택법/법률.md"),
        "{e}"
    );
    let no_id = "---\n제목: 주택법\n시행일자: 2027-03-09\n---\n";
    let e2 = Doc::parse("주택법/법률.md", "KR:act:001809:20270309", no_id)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(e2.contains("법령ID"), "{e2}");
    let wrong = md("주택법", "009999", "2027-03-09", "");
    assert!(Doc::parse("주택법/법률.md", "KR:act:001809:20270309", &wrong).is_err());
}

#[test]
fn family_member_missing_is_error() {
    let f = vec![family("없는법", "없음/법률.md", &[], &[])];
    match analyze(&corpus(), &f, 20261211) {
        Err(e) => assert!(e.to_string().contains("없음/법률.md")),
        Ok(_) => panic!("오류가 나야 함"),
    }
}

#[test]
fn quoted_text_and_qualified_lists_are_not_self_refs() {
    let (d, t) = (BTreeMap::new(), BTreeMap::new());
    let cx = empty(&d, &t);
    // 공공주택 특별법 시행령 제…조⑤ 원문: 큰따옴표 안은 법률 문장을 옮긴 것
    let r = scan_line("**⑤** 법 제17조제2항 단서에서 \"지구계획의 변경(제34조제3항제2호부터 제7호까지의 어느 하나에 해당하는 위원회의 검토나 심의를 거쳐야 하는 변경은 제외한다)이나 공공주택사업자가 요청한 경우 등 대통령령으로 정하는 경우\"란 다음 각 호의 어느 하나에 해당하는 경우를 말한다.", &cx);
    assert_eq!(r[0].art, (17, 0));
    assert!(r[1..].iter().all(|x| x.ctx == Ctx::InQuote), "{r:#?}");
    // 주택임대차보호법 제3조의3③ 원문: 본문·중·…에 대한 부분을 건너 이어지는 바깥 법령 목록
    let r = scan_line("**③** 다음 각 호의 사항 등에 관하여는 「민사집행법」 제280조제1항, 제281조, 제283조, 제285조, 제286조, 제288조제1항, 같은 조 제2항 본문, 제289조, 제290조제2항 중 제288조제1항에 대한 부분, 제291조, 제292조제3항 및 제293조를 준용한다.", &cx);
    assert_eq!(r.len(), 13);
    assert!(r.iter().all(|x| x.ctx == Ctx::Quoted(None)), "{r:#?}");
    // 분양가격 산정 규칙 제1조: 목 표시 뒤 이어지는 인용
    let r = scan_line(
        "이 규칙은 「주택법」 제54조제1항제2호나목 및 제57조에 따라",
        &cx,
    );
    assert_eq!(r.len(), 2);
    assert_eq!(r[1].ctx, Ctx::Quoted(None));
    let now = detect::gov_tokens("국토교통부장관");
    let old = detect::gov_tokens("공동부령");
    let toks = detect::agency_tokens("국토교통부와 기후에너지환경부의 공동부령으로 정한다");
    assert_eq!(toks.len(), 1);
    assert_eq!(detect::agency_status(&toks[0].1, &now, &old), "excluded");
}

#[test]
fn civil_dates() {
    assert_eq!(hrefs::civil_from_days(0), 19700101);
    assert_eq!(hrefs::civil_from_days(11017), 20000301);
}

#[test]
fn v3_fp_fixes_refs_and_img_and_agencies() {
    let mut defs = BTreeMap::new();
    defs.insert("법".to_string(), Some("민간/법률.md".to_string()));
    let titles = BTreeMap::new();
    let cx = LineCtx {
        defs: &defs,
        titles: &titles,
        family_act: Some("민간/법률.md"),
    };
    // 1) `…)이 법 제42조`의 `이`는 주격조사지 `이 법`이 아니다.
    let r = scan_line(
        "한국부동산원(이하 \"부동산원\"이라 한다)이 법 제42조의6제1항에 따라",
        &cx,
    );
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].ctx, Ctx::Abbrev("민간/법률.md".into()));

    // 2) 괄호 안 준용 문구 `(제49조의10제7항에서 준용하는 경우를 포함한다)`는 앞 `법`을 잇는다.
    let r = scan_line(
        "법 제49조의5제8항(제49조의10제7항에서 준용하는 경우를 포함한다)에 따른",
        &cx,
    );
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].ctx, Ctx::Abbrev("민간/법률.md".into()));
    assert_eq!(r[1].ctx, Ctx::Abbrev("민간/법률.md".into()));

    // 3) 괄호 안 제외 문구가 바깥 법령 목록을 끊지 않는다.
    let r = scan_line(
        "「주택법」 제54조(제1항제2호나목은 제외한다), 제54조의2 및 제64조에 따라",
        &cx,
    );
    assert_eq!(r.len(), 3);
    assert!(r.iter().all(|x| matches!(x.ctx, Ctx::Quoted(_))), "{r:#?}");

    // 4) 같은 문장 앞 바깥 법령에 `및`으로 이어진 맨 `제N조`는 바깥 법령으로 뺀다.
    let r = scan_line(
        "2\\. 「협동조합 기본법」 제2조제1호에 따른 협동조합 및 제2조제3호에 따른 사회적 협동조합",
        &cx,
    );
    assert_eq!(r.len(), 2);
    assert!(matches!(r[0].ctx, Ctx::Quoted(_)));
    assert_eq!(r[1].ctx, Ctx::OtherLaw);

    // 5) `종전의 「…」 ... 또는 제2조제6호`는 옛 법령 인용(OldLaw)으로 뺀다.
    let r = scan_line(
        "종전의 「민간임대주택에 관한 특별법」 제2조제5호의 장기임대 또는 제2조제6호의 단기임대",
        &cx,
    );
    assert_eq!(r.len(), 2);
    assert!(r.iter().all(|x| x.ctx == Ctx::OldLaw), "{r:#?}");

    // 6) `<img ...> ... </img>` 다중 행 산식은 본문 인용 검사에서 뺀다.
    let img_body = "##### 제7조 (산식)\n\n**①** 본문\n<img src=\"x\">\n  「국토법」\n  제2조제6호에 따른 면적\n</img>\n**②** 제99조\n";
    let d = Doc::parse(
        "a/법률.md",
        "KR:act:000001:20260101",
        &md("시험법", "000001", "2026-01-01", img_body),
    )
    .expect("parse");
    let scanned_lines: Vec<&str> = d
        .line_loc
        .iter()
        .enumerate()
        .filter_map(|(i, l)| l.map(|_| d.lines[i].as_str()))
        .collect();
    assert!(!scanned_lines.iter().any(|l| l.contains("제2조제6호")));
    assert!(scanned_lines.iter().any(|l| l.contains("제99조")));

    // 7) 직위·지방경찰청·옛 부령 번호·일반 직책어·국토부 약칭은 excluded, 실제 폐지 부처는 former/unknown.
    let now = detect::gov_tokens("국토교통부장관ㆍ행정안전부장관ㆍ국가보훈부장관");
    let old = detect::gov_tokens("행정자치부장관ㆍ국가보훈처장");
    let toks = detect::agency_tokens("부구청장 자치구청장 시ㆍ도경찰청장 건설교통부령 제344호 주무부장관 국토부령 행정자치부장관 국가보훈처장");
    let flagged: Vec<String> = toks
        .into_iter()
        .filter(|(_, n)| {
            let st = detect::agency_status(n, &now, &old);
            st == "former" || st == "unknown"
        })
        .map(|(_, n)| n)
        .collect();
    assert_eq!(
        flagged,
        vec!["행정자치부".to_string(), "국가보훈처".to_string()]
    );
}

#[test]
fn v3_orphan_delegation_title_and_subset() {
    let act_body = "##### 제30조 (수해방지 등)\n\n**①** 수해방지등에 관하여 필요한 사항은 국토교통부령으로 정한다.\n\n##### 제31조 (미구현)\n\n**①** 필요한 사항은 국토교통부령으로 정한다.\n";
    let rule_body = "##### 제7조 (수해방지)\n\n**①** 배수로를 설치한다.\n";
    let docs = vec![
        Doc::parse(
            "주택법/법률.md",
            "KR:act:001809:20260101",
            &md("주택법", "001809", "2026-01-01", act_body),
        )
        .expect("act"),
        Doc::parse(
            "주택건설기준등에관한규칙/국토교통부령.md",
            "KR:rule:008240:20260101",
            &md(
                "주택건설기준 등에 관한 규칙",
                "008240",
                "2026-01-01",
                rule_body,
            ),
        )
        .expect("rule"),
    ];
    let (date, body, buchik) = split_body("정부조직법/법률.md", GOV).expect("gov");
    let c = Corpus {
        docs,
        records: vec![],
        gov: Gov { date, body, buchik },
    };
    let fams = hrefs::filter_families(&c, &hrefs::housing_families());
    let rep = analyze(&c, &fams, 20261213).expect("subset analyze");
    let orphans: Vec<&Candidate> = rep
        .candidates
        .iter()
        .filter(|x| x.kind == "orphan_delegation")
        .collect();
    assert_eq!(orphans.len(), 1, "{orphans:#?}");
    assert_eq!(orphans[0].node_id, "KR:act:001809:20260101#31-1");
}

#[test]
fn v3_subitem_mok_missing_and_deleted() {
    let body = concat!(
        "##### 제2조 (정의)\n\n",
        "이 규칙에서 사용하는 용어의 뜻은 다음과 같다.\n",
        "  4\\. 무주택세대구성원\n",
        "  7의2\\. 분양권등\n",
        "    가\\. 공급지위\n",
        "    나\\. 삭제 <2020.1.1>\n",
        "    다\\. 매매지위\n\n",
        "##### 제23조 (서류)\n\n",
        "**①** 제2조제4호다목, 제2조제7호의2가목, 제2조제7호의2나목, 제2조제7호의2다목에 따른다.\n",
    );
    let d = Doc::parse(
        "주택공급에관한규칙/국토교통부령.md",
        "KR:rule:008243:20190816",
        &md("주택공급에 관한 규칙", "008243", "2019-08-16", body),
    )
    .expect("parse");
    let (date, gbody, buchik) = split_body("정부조직법/법률.md", GOV).expect("gov");
    let c = Corpus {
        docs: vec![d],
        records: vec![],
        gov: Gov {
            date,
            body: gbody,
            buchik,
        },
    };
    let fams = hrefs::filter_families(&c, &hrefs::housing_families());
    let rep = analyze(&c, &fams, 20190816).expect("analyze");
    let hits: Vec<(&str, &str)> = rep
        .candidates
        .iter()
        .map(|x| (x.kind.as_str(), x.target.as_str()))
        .collect();
    assert_eq!(hits.len(), 2, "{hits:#?}");
    assert!(
        hits.iter()
            .any(|(k, t)| *k == "missing_target" && t.contains("제2조제4호다목 [목]")),
        "{hits:#?}"
    );
    assert!(
        hits.iter()
            .any(|(k, t)| *k == "deleted_target" && t.contains("제2조제7호의2나목 [목]")),
        "{hits:#?}"
    );
}
