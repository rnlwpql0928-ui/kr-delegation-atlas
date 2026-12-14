//! 순수 해석 함수 단위 시험.

use hbundle::parse::*;
use hbundle::Error;

const FM: &str = "---\n제목: 주택법 시행령\n법령MST: 291993\n법령ID: '002118'\n법령구분: 대통령령\n소관부처:\n- 국토교통부\n공포일자: 2026-11-24\n공포번호: '36860'\n시행일자: 2026-11-24\n첨부파일:\n- 별표번호: '0001'\n  별표가지번호: '00'\n  별표구분: 별표\n  제목: 행정처분 기준(제18조제1항 관련)\n- 별표번호: '0002'\n  별표가지번호: '00'\n  별표구분: 별표\n  제목: 삭제 &lt;2014.7.29&gt;\n- 별표번호: '0001'\n  별표가지번호: '00'\n  별표구분: 서식\n  제목: '[개업공인중개사, 소속공인중개사]신고서'\n---\n";

const BODY: &str = "\n# 주택법 시행령\n\n## 제1장 총칙\n\n##### 제1조 (목적)\n\n이 영은 「주택법」 제2조에서 위임된 사항을 정한다.\n\n##### 제2조\n\n삭제 <2016.8.11>\n\n##### 제12조의3 (별표의 적용)\n\n① 기준은 별표 1과 같다. <개정 2020.1.1>\n**③** 삭제 <2020.1.23>\n② 법 제15조의2제1항에 따라 국토교통부령으로 정하는 서류를 낸다. 같은 법 제16조도 본다. 건축법 제11조는 제외.\n\n##### 제13조\n\n##### 제14조 (위임)\n\n시장은 조례로 정하는 바에 따라 고시하여야 한다. (법 제20조)\n\n## 부칙\n\n부칙 <제27444호,2016.8.11>\n\n##### 제1조 (시행일)\n\n이 영은 대통령령으로 정하는 날부터 시행한다. 법 제99조\n";

fn doc() -> Document {
    parse_document(&format!("{FM}{BODY}"), "주택법/시행령.md").unwrap()
}

#[test]
fn front_matter_keeps_quoted_values_and_attachments() {
    let d = doc();
    assert_eq!(d.front.get("법령ID"), Some("002118"));
    assert_eq!(d.front.get("공포번호"), Some("36860"));
    assert_eq!(d.front.get("소관부처"), Some("국토교통부"));
    assert_eq!(d.front.attachments.len(), 3);
    assert_eq!(d.front.attachments[1].title, "삭제 <2014.7.29>");
    assert_eq!(
        d.front.attachments[2].title,
        "[개업공인중개사, 소속공인중개사]신고서"
    );
    let a = count_annexes(&d.front.attachments);
    assert_eq!(
        (
            a.byeolpyo_total,
            a.byeolpyo_live,
            a.byeolpyo_deleted,
            a.seosik
        ),
        (2, 1, 1, 1)
    );
    assert_eq!(kind_code("대통령령"), Some("decree"));
    assert_eq!(kind_code("국토교통부령"), Some("rule"));
    assert_eq!(kind_code("총리령"), Some("rule"));
    assert_eq!(kind_code("법률"), Some("act"));
    assert_eq!(kind_code("조례"), None);
}

#[test]
fn heading_parse_handles_branch_and_untitled() {
    assert_eq!(
        parse_heading("##### 제12조의3 (별표의 적용)"),
        Some(("12의3".to_string(), Some("별표의 적용".to_string())))
    );
    assert_eq!(
        parse_heading("##### 제40조"),
        Some(("40".to_string(), None))
    );
    assert_eq!(parse_heading("##### 제조 (x)"), None);
    assert_eq!(parse_heading("##### 제12조의 (x)"), None);
    assert_eq!(parse_heading("## 제1장 총칙"), None);
    assert_eq!(label_of("12의3"), "제12조의3");
    assert_eq!(label_of("40"), "제40조");
}

#[test]
fn deleted_and_empty_articles_and_buchik_exclusion() {
    let d = doc();
    assert!(d.has_buchik);
    assert!(d.unparsed_heading_lines.is_empty());
    let keys: Vec<&str> = d.articles.iter().map(|a| a.key.as_str()).collect();
    assert_eq!(keys, ["1", "2", "12의3", "13", "14"]);
    let c = count_articles(&d.articles);
    assert_eq!((c.total, c.deleted, c.empty_body, c.live), (5, 1, 1, 3));
    assert_eq!(c.deleted_list, ["제2조"]);
    assert_eq!(c.empty_body_list, ["제13조"]);
    assert!(c.duplicate_keys.is_empty());
    // 항 단위 삭제(**③** 삭제)가 있는 조문은 살아 있다.
    assert_eq!(article_state(&d.articles[2]), ArticleState::Live);
    // 줄 번호는 파일 전체 기준: 앞머리 24줄 뒤 본문이 25줄에서 시작, 조문 머리는 30줄.
    assert_eq!(d.articles[0].line, 30);
}

#[test]
fn delegation_phrases_count_each_article_once() {
    let d = doc();
    let p = delegation_phrases(&d.articles);
    assert_eq!(p.len(), 6);
    assert_eq!(p["국토교통부령으로 정하"].articles, ["제12조의3"]);
    assert_eq!(p["별표"].articles, ["제12조의3"]);
    assert_eq!(p["조례로 정하"].articles, ["제14조"]);
    assert_eq!(p["고시하"].articles, ["제14조"]);
    // 부칙 제1조의 "대통령령으로 정하"는 세지 않는다.
    assert_eq!(p["대통령령으로 정하"].count, 0);
}

#[test]
fn citations_require_non_hangul_before_marker() {
    let hits = find_citations(
        "법 제15조의2제1항, 같은 법 제16조, 건축법 제11조, 「주택법」 제2조, (법 제3조의 규정)",
        '법',
    );
    let keys: Vec<(&str, bool)> = hits.iter().map(|h| (h.key.as_str(), h.gateun)).collect();
    assert_eq!(keys, [("15의2", false), ("16", true), ("3", false)]);
    let v = find_citations("영 제3조와 시행령 제4조, (영 제5조의2)", '영');
    let keys: Vec<&str> = v.iter().map(|h| h.key.as_str()).collect();
    assert_eq!(keys, ["3", "5의2"]);

    let d = doc();
    let s = citation_summary(&d.articles, '법');
    assert_eq!(s.articles_scanned, 3);
    assert_eq!(s.articles_citing, 2);
    assert_eq!(s.articles_citing_excluding_gateun, 2);
    assert_eq!((s.hits_total, s.hits_gateun), (3, 1));
    assert_eq!(s.cited, ["제15조의2", "제16조", "제20조"]);
    assert_eq!(s.cited_excluding_gateun, ["제15조의2", "제20조"]);
}

#[test]
fn commit_message_parse() {
    let msg = "대통령령: 주택법 시행령 (일부개정)\n\n법령 전문: https://www.law.go.kr/법령/주택법시행령\n제개정문: https://www.law.go.kr/법령/제개정문/주택법시행령/(36860,20261124)\n\n공포일자: 2026-11-24\n공포번호: 36860\n법령MST: 291993";
    let c = parse_commit_message(msg, "x").unwrap().unwrap();
    assert_eq!(c.kind, "일부개정");
    assert_eq!(c.date, "20261124");
    assert_eq!(c.number.as_deref(), Some("36860"));
    assert_eq!(c.mst.as_deref(), Some("291993"));
    assert_eq!(parse_commit_message("초기 가져오기", "x").unwrap(), None);
    let no_kind = parse_commit_message("법률: 주택법\n공포일자: 2020-01-01", "x")
        .unwrap()
        .unwrap();
    assert_eq!(no_kind.kind, UNKNOWN_KIND);
    let bad = parse_commit_message("법률: 주택법 (제정)\n공포일자: 2026-13-01", "f.json#3");
    assert!(matches!(bad, Err(Error::BadDate { ref file, .. }) if file == "f.json#3"));
}

fn info(kind: &str, date: &str, no: &str) -> CommitInfo {
    CommitInfo {
        kind: kind.to_string(),
        date: date.to_string(),
        number: Some(no.to_string()),
        mst: None,
    }
}

#[test]
fn summarize_dedupes_and_respects_since_boundary() {
    let infos = [
        info("일부개정", "20211211", "1"),
        info("일부개정", "20211210", "2"),
        info("타법개정", "20220101", "3"),
        info("타법개정", "20220101", "3"),
        info("전부개정", "20230101", "4"),
    ];
    let r = summarize_commits(&infos, 6, 1, "20211211");
    assert_eq!((r.total, r.own, r.commits_in_window), (3, 2, 4));
    assert_eq!(r.duplicate_commits_in_window, 1);
    assert_eq!(r.by_kind.get("타법개정"), Some(&1));
    assert_eq!(r.commits_oldest_date.as_deref(), Some("20211210"));
    assert_eq!(r.commits_newest_date.as_deref(), Some("20230101"));
    assert!(!r.commits_maybe_truncated);
    assert_eq!(r.commits_unparsed, 1);

    let full: Vec<CommitInfo> = (0..GITHUB_PAGE_SIZE)
        .map(|i| info("일부개정", "20240101", &i.to_string()))
        .collect();
    assert!(summarize_commits(&full, GITHUB_PAGE_SIZE, 0, "20211211").commits_maybe_truncated);
    assert!(!summarize_commits(&full, GITHUB_PAGE_SIZE, 0, "20250101").commits_maybe_truncated);
}

#[test]
fn dates_normalize_or_fail() {
    assert_eq!(normalize_date("2026-09-08", "x").unwrap(), "20260908");
    assert_eq!(normalize_date("20211211", "x").unwrap(), "20211211");
    assert_eq!(normalize_date("2026-9-8", "x").unwrap(), "20260908");
    for bad in [
        "",
        "2026/09/08",
        "abcd-ef-gh",
        "2026-00-10",
        "2026-12-32",
        "202112",
        "2021-1",
    ] {
        assert!(
            matches!(normalize_date(bad, "f.md"), Err(Error::BadDate { .. })),
            "{bad}"
        );
    }
}

#[test]
fn missing_front_matter_names_the_file() {
    let err = parse_document("# 주택법\n\n##### 제1조 (목적)\n", "주택법/법률.md").unwrap_err();
    assert!(matches!(err, Error::NoFrontMatter { ref file } if file == "주택법/법률.md"));
    assert!(err.to_string().contains("주택법/법률.md"));
    let unclosed = parse_document("---\n제목: 주택법\n", "a/b.md").unwrap_err();
    assert!(matches!(unclosed, Error::NoFrontMatter { .. }));
}
