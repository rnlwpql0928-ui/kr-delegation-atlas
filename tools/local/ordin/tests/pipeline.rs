//! 명령줄 전 과정: index → parse(--central, --as-of) → cites.
//! 실패 경로(빈 파일·ordinId 없음·lg_codes.csv에 없는 지자체), 한글·공백 경로, 두 번 돌려 같은 바이트.
//! 중앙 법령 HTML 셋(주차장법·시행령·시행규칙)은 **시험용으로 지어낸 것(SYNTHETIC)**이다 — 실제 원문이 아니다.
use lawpro_ordin::{read_jsonl, sha256};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const BIN: &str = env!("CARGO_BIN_EXE_lawpro-ordin");

fn fx(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn tmp(tag: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ordin 시험 {tag}"));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).expect("tmp");
    p
}

fn run(args: &[&OsStr]) -> (bool, String, String) {
    let o = Command::new(BIN).args(args).output().expect("spawn");
    (
        o.status.success(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

fn ok(args: &[&OsStr]) -> String {
    let (s, out, err) = run(args);
    assert!(s, "{out}\n{err}");
    out
}

fn os(s: &str) -> &OsStr {
    OsStr::new(s)
}

fn ordin_html(seq: &str, id: Option<&str>, lg: &str, issuer: &str, body: &str) -> String {
    let idin = id
        .map(|v| format!(r#"<input type="hidden" id="ordinId" name="ordinId" value="{v}" />"#))
        .unwrap_or_default();
    format!(
        r#"<html><body><input type="hidden" id="ordinNm" name="ordinNm" value="시험 주차장 조례" />
<input type="hidden" id="ordinSeq" name="ordinSeq" value="{seq}" />{idin}
<input type="hidden" id="ancYd" name="ancYd" value="20250101" /><input type="hidden" id="ancNo" name="ancNo" value="7" />
<div class="cont_top"><h2>시험 주차장 조례</h2><div class="subtit1">[시행 2025. 1. 1.] [{issuer} 제7호, 2025. 1. 1., 일부개정]</div></div>
<div class="cont_subtit"><p>{lg}(시험과), 02-000-0000</p></div>
<div class="pgroup">{body}</div>
<ul class="pconfile"><li><a class="blu" onclick="bylInfoDiv('5550001');" href="javascript:void(0)"> [별표 1의2] 시험표(제2조 관련) </a><a href="flDownload.do?gubun=&amp;flSeq=7770001&amp;flNm=x">h</a><div class="d_cont_bx" id="svByl5550001" name="7770001"></div></li>
<li><a class="blu" onclick="bylInfoDiv('5550002');"> [별지 제10호 서식] 시험서식 </a><div class="d_cont_bx" id="svByl5550002" name="7770002"></div></li></ul>
</body></html>"#
    )
}

fn art(jo: &str, label: &str, first: &str, rest: &[(&str, &str)]) -> String {
    let mut s = format!(
        r#"<div class="lawcon"><p class="pty1_p2"> <input name="joNoList" type="checkbox" value="{jo}" /> <span class="bl"><label>{label}</label></span> {first} </p>"#
    );
    for (class, text) in rest {
        s.push_str(&format!(r#"<p class="{class}">{text} </p>"#));
    }
    s.push_str("</div>");
    s
}

fn central_html(id: &str, name: &str, arts: &[String]) -> String {
    format!(
        r#"<html><body><input type="hidden" id="lsNm" name="lsNm" value="{name}" /><input type="hidden" id="lsId" name="lsId" value="{id}" /><input type="hidden" id="efYd" name="efYd" value="20200101" />{}</body></html>"#,
        arts.concat()
    )
}

fn cart(jo: &str, label: &str, first: &str, rest: &[(&str, &str)]) -> String {
    let lines: String = rest
        .iter()
        .map(|(c, t)| format!(r#"<p class="{c}">{t}</p>"#))
        .collect();
    format!(
        r#"<div class="lawcon"><p class="pty1_p4"><input name="joNoList" type="checkbox" value="{jo}:000000:1" /> <span class="bl"><label>{label}</label></span> {first}</p>{lines}</div>"#
    )
}

fn synthetic_body() -> String {
    [
        art("1:0", "제1조(목적)", "이 조례는 시행규칙 제4조에 따른 사항을 정한다.", &[]),
        art(
            "2:0",
            "제2조(정의)",
            "① 「주차장법 시행규칙」(이하 &quot;시행규칙&quot;이라 한다) 제4조제1항 각 호 외의 부분에 따른 사항이다.",
            &[
                ("pty1_de2_1", "② 「주차장법」(이하 “법”이라 한다) 제9조제2항 및 제3항에 따라 정한다."),
                ("pty1_de2_1", "③ 「도로교통법」(이하 &quot;법&quot;이라 한다) 제2조제22호에 따른 도로를 말한다."),
            ],
        ),
        art("3:0", "제3조(준용)", "법 제3조를 준용한다.", &[]),
        art(
            "4:0",
            "제4조(관계)",
            "「서울특별시 광진구 주차장 설치 및 관리 조례」 제5조와 「주차장법 시행령」 제7조, 제6조제9항 및 제99조에 따른다.",
            &[],
        ),
        art("7:0", "제7조", "삭제 &lt;2020.1.1.&gt;", &[]),
        art(
            "8:2",
            "제8조의2(가지)",
            "① 다음 각 호의 시설을 둔다.",
            &[
                ("pty1_de2", "1. 노외주차장"),
                ("pty1_de3", "가. 지하"),
                ("pty1_de2", "2. 노상주차장"),
                ("pty1_de2_1", "② 제1항 각 호 외의 부분에 따른 시설은 제8조의2제1항제1호가목과 같다."),
                ("pty1_de2", "〔본조신설 2025. 1. 1.〕"),
            ],
        ),
        art(
            "9:0",
            "제9조(참조)",
            "제7조와 제8조의2제1항제1호에 따른다.",
            &[("pty3_dep1", "<img src=\"/flDownload.do?flSeq=123&amp;gubun=ELISIMG\" />")],
        ),
        art("10:0", "제10조(불명)", "다음과 같다.", &[("pty1_de2", "이 줄은 번호가 없다")]),
    ]
    .concat()
}

/// 받은 원문 둘 + 지어낸 본문 넷 + 지어낸 중앙 법령 셋. 돌려줌: (upstream, lg_codes, central_map)
fn setup(root: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let up = root.join("upstream 원문");
    let body = |s: &str| {
        let d = up.join("ordin_seq").join(s);
        fs::create_dir_all(&d).expect("dir");
        d.join("body.html")
    };
    fs::copy(fx("ordin_2112919.html"), body("2112919")).expect("copy");
    fs::copy(fx("ordin_2187433.html"), body("2187433")).expect("copy");
    fs::write(body("9000001"), b"").expect("w");
    fs::write(
        body("9000002"),
        ordin_html(
            "9000002",
            None,
            "서울특별시 광진구",
            "서울특별시광진구조례",
            "",
        ),
    )
    .expect("w");
    fs::write(
        body("9000003"),
        ordin_html(
            "9000003",
            Some("8888888"),
            "가상시 가상구",
            "가상시가상구조례",
            &art("1:0", "제1조(목적)", "목적이다.", &[]),
        ),
    )
    .expect("w");
    fs::write(
        body("9100001"),
        ordin_html(
            "9100001",
            Some("9999999"),
            "서울특별시 광진구",
            "서울특별시광진구조례",
            &synthetic_body(),
        ),
    )
    .expect("w");
    let cdir = root.join("중앙 법령");
    fs::create_dir_all(&cdir).expect("dir");
    let act = central_html(
        "001814",
        "주차장법",
        &[
            cart(
                "3:0",
                "제3조(실태조사)",
                "① 실태조사를 한다.",
                &[("pty1_de2_1", "② 방법은 따로 정한다.")],
            ),
            cart("7:0", "제7조", "삭제 &lt;2019.1.1.&gt;", &[]),
            cart(
                "9:0",
                "제9조(요금)",
                "① 요금을 받는다.",
                &[
                    ("pty1_de2_1", "② 기준은 조례로 정한다."),
                    ("pty1_de2_1", "③ 가산금은 조례로 정한다."),
                ],
            ),
            cart("11:0", "제11조(표지)", "표지를 단다.", &[]),
            cart(
                "12:3",
                "제12조의3(규모)",
                "① 규모를 정한다.",
                &[("pty1_de2_1", "② 조례로 정한다.")],
            ),
            cart(
                "17:0",
                "제17조(거부)",
                "① 거부하지 못한다.",
                &[("pty1_de2_1", "② 조례로 정한다.")],
            ),
            cart("19:13", "제19조의13(철거)", "⑥ 조례로 완화할 수 있다.", &[]),
        ],
    );
    let rule = central_html(
        "008238",
        "주차장법 시행규칙",
        &[
            cart("1:2", "제1조의2(실태조사)", "① 조사한다.", &[]),
            cart(
                "4:0",
                "제4조(노상주차장)",
                "① 다음 각 호와 같다.",
                &[
                    ("pty1_de2h", "1. 하나"),
                    ("pty1_de2h", "2. 둘"),
                    ("pty1_de2h", "3. 셋"),
                ],
            ),
            cart(
                "6:0",
                "제6조(노외)",
                "① 정한다.",
                &[
                    ("pty1_de2_1", "④ 다음과 같다."),
                    ("pty1_de2h", "4. 넷"),
                    ("pty1_de2_1", "⑤ 부대시설."),
                ],
            ),
        ],
    );
    let decree = central_html(
        "004946",
        "주차장법 시행령",
        &[
            cart(
                "6:0",
                "제6조(부설)",
                "① 기준.",
                &[("pty1_de2_1", "② 조례로 정한다.")],
            ),
            cart("7:0", "제7조", "삭제 &lt;2019.1.1.&gt;", &[]),
            cart("10:0", "제10조(무상)", "① 무상 사용.", &[]),
            cart(
                "12:5",
                "제12조의5(철거)",
                "① 철거.",
                &[("pty1_de2_1", "② 완화.")],
            ),
        ],
    );
    fs::write(cdir.join("act_001814.html"), act).expect("w");
    fs::write(cdir.join("rule_008238.html"), rule).expect("w");
    fs::write(cdir.join("decree_004946.html"), decree).expect("w");
    let map = root.join("central_map.jsonl");
    fs::write(
        &map,
        concat!(
            r#"{"law_name":"주차장법","law_id":"001814","kind":"act","ef_yd":"20200101","html_path":"중앙 법령/act_001814.html"}"#, "\n",
            r#"{"law_name":"주차장법","law_id":"001814","kind":"act","ef_yd":"20270101","html_path":"중앙 법령/없는 판.html"}"#, "\n",
            r#"{"law_name":"주차장법 시행규칙","law_id":"008238","kind":"rule","ef_yd":"20200101","html_path":"중앙 법령/rule_008238.html"}"#, "\n",
            r#"{"law_name":"주차장법 시행령","law_id":"004946","kind":"decree","ef_yd":"20200101","html_path":"중앙 법령/decree_004946.html"}"#, "\n",
        ),
    )
    .expect("w");
    (up, fx("lg_codes.csv"), map)
}

fn index_and_parse(root: &Path, out: &str) -> (PathBuf, PathBuf) {
    let (up, lg, map) = setup(root);
    let index = root.join(out).join("ordin_index.jsonl");
    let data = root.join(out).join("data 뿌리");
    let s = ok(&[
        os("index"),
        os("--upstream"),
        up.as_os_str(),
        os("--lg-codes"),
        lg.as_os_str(),
        os("--out"),
        index.as_os_str(),
    ]);
    assert!(s.contains("index: rows=4 errors=2"), "{s}");
    let s = ok(&[
        os("parse"),
        os("--upstream"),
        up.as_os_str(),
        os("--index"),
        index.as_os_str(),
        os("--out"),
        data.as_os_str(),
        os("--central"),
        map.as_os_str(),
        // 기준일을 못 박는다(기본값 = 실행일이면 시험 결과가 날짜에 따라 바뀐다). 지어낸 20270101 판은 고르지 않는다.
        os("--as-of"),
        os("20261211"),
    ]);
    assert!(
        s.contains("parse: parsed=3 skipped=1 errors=0 as_of=20261211"),
        "{s}"
    );
    (index, data)
}

fn by_seq(rows: &[Value]) -> BTreeMap<String, &Value> {
    rows.iter()
        .map(|r| (r["ordin_seq"].as_str().unwrap_or("").to_owned(), r))
        .collect()
}

fn edges(data: &Path, rel: &str) -> Vec<Value> {
    read_jsonl(&data.join("ordin").join(rel).join("edges.jsonl")).expect("edges")
}

fn find<'a>(edges: &'a [Value], evidence: &str) -> &'a Value {
    edges
        .iter()
        .find(|e| e["evidence"] == evidence)
        .unwrap_or_else(|| panic!("no edge {evidence}: {edges:#?}"))
}

#[test]
fn index_rows_errors_and_annexes() {
    let root = tmp("색인");
    let (index, _) = index_and_parse(&root, "결과");
    let rows = read_jsonl(&index).expect("index");
    let r = by_seq(&rows);
    let gj = r["2112919"];
    assert_eq!(gj["doc_id"], "KR:ordin:3040000:2145180:20260227");
    assert_eq!(gj["lg_name"], "서울특별시 광진구");
    assert_eq!(gj["kind"], "조례");
    assert_eq!(gj["promulgated"], "20260227");
    assert_eq!(gj["promulgation_no"], "1579");
    assert_eq!(gj["revision_kind"], "일부개정");
    let annexes = gj["byeolpyo"].as_array().expect("byeolpyo");
    assert_eq!(annexes[0]["path"], "seosik-1");
    assert_eq!(annexes[0]["byl_seq"], "22425663");
    assert_eq!(annexes[0]["fl_seq"], "168362189");
    assert!(annexes.iter().any(|a| {
        a["id"] == "KR:ordin:3040000:2145180:20260227#byeolpyo-1"
            && a["title"]
                .as_str()
                .is_some_and(|t| t.contains("공영주차장 주차요금표"))
    }));
    let gm = r["2187433"];
    assert_eq!(gm["doc_id"], "KR:ordin:3900000:2158445:20261116");
    assert_eq!(gm["lg_name"], "경기도 광명시");
    assert!(
        gm["byeolpyo"]
            .as_array()
            .expect("b")
            .iter()
            .any(|a| a["path"] == "byeolpyo-4")
    );
    let missing = r["9000003"];
    assert_eq!(missing["lg_code"], Value::Null);
    assert_eq!(missing["doc_id"], Value::Null);
    assert_eq!(missing["lg_note"], "lg_code_unresolved: not_found");
    let syn = r["9100001"];
    let paths: Vec<&str> = syn["byeolpyo"]
        .as_array()
        .expect("b")
        .iter()
        .filter_map(|a| a["path"].as_str())
        .collect();
    assert_eq!(paths, vec!["byeolpyo-1_2", "seosik-10"]);
    assert_eq!(syn["byeolpyo"][0]["fl_seq"], "7770001");
    let errors = read_jsonl(&index.with_file_name("ordin_index_errors.jsonl")).expect("errors");
    let reasons: Vec<(&str, &str)> = errors
        .iter()
        .map(|e| {
            (
                e["ordin_seq"].as_str().unwrap_or(""),
                e["reason"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        reasons,
        vec![("9000001", "empty_file"), ("9000002", "missing_ordinId")]
    );
}

#[test]
fn parse_resolves_real_and_synthetic_citations() {
    let root = tmp("풀기");
    let (_, data) = index_and_parse(&root, "결과");
    let gj = edges(&data, "3040000/2145180/2112919_20260227");
    let e = find(&gj, "「주차장법」(이하 \"법\"이라 한다) 제3조");
    assert_eq!(
        (
            e["to"].as_str(),
            e["resolved"].as_bool(),
            e["resolve_reason"].as_str()
        ),
        (Some("KR:act:001814:20200101#3"), Some(true), Some("ok"))
    );
    assert!(
        e["from"].as_str().is_some_and(|f| f.ends_with("#2-1")),
        "{e}"
    );
    let e = find(
        &gj,
        "「주차장법 시행규칙」(이하 “시행규칙”이라 한다) 제1조의2",
    );
    assert_eq!(
        (e["to"].as_str(), e["resolve_reason"].as_str()),
        (Some("KR:rule:008238:20200101#1_2"), Some("ok"))
    );
    let e = find(&gj, "시행규칙 제4조제1항제3호");
    assert_eq!(
        (
            e["to"].as_str(),
            e["resolve_reason"].as_str(),
            e["law_name"].as_str()
        ),
        (
            Some("KR:rule:008238:20200101#4-1-3"),
            Some("ok"),
            Some("주차장법 시행규칙")
        )
    );
    assert!(
        e["from"].as_str().is_some_and(|f| f.ends_with("#9-0")),
        "{e}"
    );

    let gm = edges(&data, "3900000/2158445/2187433_20261116");
    let e = find(&gm, "법 제9조제2항");
    assert_eq!(
        (e["to"].as_str(), e["resolve_reason"].as_str()),
        (Some("KR:act:001814:20200101#9-2"), Some("ok"))
    );
    assert!(
        gm.iter()
            .any(|e| e["evidence"] == "법 제14조제2항" && e["resolve_reason"] == "no_article")
    );

    let syn = edges(&data, "3040000/9999999/9100001_20250101");
    let d = "KR:ordin:3040000:9999999:20250101";
    let want: Vec<(&str, &str, &str, &str, &str)> = vec![
        (
            "시행규칙 제4조",
            "#1-0",
            "ordinance_basis",
            "unknown_law_name",
            "KR:?:시행규칙#4",
        ),
        (
            "「주차장법 시행규칙」(이하 \"시행규칙\"이라 한다) 제4조제1항 각 호 외의 부분",
            "#2-1",
            "ordinance_basis",
            "ok",
            "KR:rule:008238:20200101#4-1",
        ),
        (
            "「주차장법」(이하 “법”이라 한다) 제9조제2항",
            "#2-2",
            "ordinance_basis",
            "ok",
            "KR:act:001814:20200101#9-2",
        ),
        (
            "제3항",
            "#2-2",
            "ordinance_basis",
            "ok",
            "KR:act:001814:20200101#9-3",
        ),
        (
            "「도로교통법」(이하 \"법\"이라 한다) 제2조제22호",
            "#2-3",
            "ordinance_basis",
            "central_not_fetched",
            "KR:?:도로교통법#2-0-22",
        ),
        (
            "법 제3조",
            "#3-0",
            "ordinance_basis",
            "ambiguous_alias",
            "KR:?:법#3",
        ),
        (
            "「서울특별시 광진구 주차장 설치 및 관리 조례」 제5조",
            "#4-0",
            "external_ordinance",
            "other_ordinance",
            "KR:?:서울특별시 광진구 주차장 설치 및 관리 조례#5",
        ),
        (
            "「주차장법 시행령」 제7조",
            "#4-0",
            "ordinance_basis",
            "deleted",
            "KR:decree:004946:20200101#7",
        ),
        (
            "제6조제9항",
            "#4-0",
            "ordinance_basis",
            "no_subpath",
            "KR:decree:004946:20200101#6-9",
        ),
        (
            "제99조",
            "#4-0",
            "ordinance_basis",
            "no_article",
            "KR:decree:004946:20200101#99",
        ),
        (
            "제1항 각 호 외의 부분",
            "#8_2-2",
            "internal",
            "ok",
            "#8_2-1",
        ),
        (
            "제8조의2제1항제1호가목",
            "#8_2-2",
            "internal",
            "ok",
            "#8_2-1-1-1",
        ),
        ("제7조", "#9-0", "internal", "deleted", "#7"),
        ("제8조의2제1항제1호", "#9-0", "internal", "ok", "#8_2-1-1"),
    ];
    for (ev, from, kind, reason, to) in &want {
        let e = find(&syn, ev);
        let to = if to.starts_with('#') {
            format!("{d}{to}")
        } else {
            (*to).to_owned()
        };
        assert_eq!(
            (
                e["from"].as_str(),
                e["kind"].as_str(),
                e["resolve_reason"].as_str(),
                e["to"].as_str()
            ),
            (
                Some(format!("{d}{from}").as_str()),
                Some(*kind),
                Some(*reason),
                Some(to.as_str())
            ),
            "{ev}"
        );
    }
    assert_eq!(syn.len(), want.len(), "{syn:#?}");
    assert_eq!(find(&syn, "시행규칙 제4조")["note"], "alias_defined_later");
    assert_eq!(
        find(
            &syn,
            "「주차장법 시행규칙」(이하 \"시행규칙\"이라 한다) 제4조제1항 각 호 외의 부분"
        )["target_label"],
        "주차장법 시행규칙 제4조제1항 각 호 외의 부분"
    );

    let dir = data.join("ordin").join("3040000/9999999/9100001_20250101");
    let nodes = read_jsonl(&dir.join("nodes.jsonl")).expect("nodes");
    let node = |suffix: &str| {
        nodes
            .iter()
            .find(|n| n["id"] == format!("{d}{suffix}"))
            .unwrap_or_else(|| panic!("no node {suffix}"))
    };
    assert_eq!(
        (
            node("#7")["deleted"].as_bool(),
            node("#7")["status"].as_str()
        ),
        (Some(true), Some("deleted"))
    );
    assert_eq!(node("#7-0")["text"], "삭제 <2020.1.1.>");
    assert_eq!(
        node("#8_2")["notes"],
        serde_json::json!(["〔본조신설 2025. 1. 1.〕"])
    );
    assert_eq!(node("#8_2-1-1-1")["text"], "가. 지하");
    assert!(
        node("#9-0")["text"]
            .as_str()
            .is_some_and(|t| t.ends_with("[그림:123]"))
    );
    assert_eq!(
        node("#10")["text"],
        "제10조(불명) 다음과 같다.이 줄은 번호가 없다"
    );
    assert!(!nodes.iter().any(|n| n["id"] == format!("{d}#10-0")));
    let ids: Vec<&str> = nodes.iter().filter_map(|n| n["id"].as_str()).collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(ids, sorted, "nodes.jsonl은 id 순");
    let unparsed = read_jsonl(&dir.join("unparsed.jsonl")).expect("unparsed");
    assert!(
        unparsed
            .iter()
            .any(|u| u["reason"] == "unrecognized_line" && u["article"] == format!("{d}#10"))
    );
    let unresolved = read_jsonl(&dir.join("unresolved.jsonl")).expect("unresolved");
    assert_eq!(
        unresolved.len(),
        syn.iter().filter(|e| e["resolved"] == false).count()
    );

    for rel in [
        "3040000/2145180/2112919_20260227",
        "3900000/2158445/2187433_20261116",
        "3040000/9999999/9100001_20250101",
    ] {
        let meta: Value = serde_json::from_str(
            &fs::read_to_string(data.join("ordin").join(rel).join("meta.json")).expect("meta"),
        )
        .expect("json");
        println!(
            "요약 {rel}: articles={} nodes={} edges={} unresolved={} unparsed={} by_kind={} by_reason={} aliases={}",
            meta["articles"],
            meta["nodes"],
            meta["edges"],
            meta["unresolved"],
            meta["unparsed"],
            meta["edges_by_kind"],
            meta["edges_by_reason"],
            meta["aliases"]
        );
    }
    for e in gj
        .iter()
        .chain(gm.iter())
        .filter(|e| e["resolved"] == false)
    {
        println!(
            "  못풂 {} | {} | {} | {}",
            e["from"], e["evidence"], e["resolve_reason"], e["note"]
        );
    }
}

fn tree_hashes(root: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, base: &Path, acc: &mut BTreeMap<String, String>) {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)
            .expect("dir")
            .map(|e| e.expect("e").path())
            .collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                walk(&p, base, acc);
            } else {
                let rel = p
                    .strip_prefix(base)
                    .expect("rel")
                    .to_string_lossy()
                    .replace('\\', "/");
                acc.insert(rel, sha256(&fs::read(&p).expect("read")));
            }
        }
    }
    let mut acc = BTreeMap::new();
    walk(root, root, &mut acc);
    acc
}

#[test]
fn same_input_same_bytes_and_cites_csv() {
    let root = tmp("되풀이");
    let (_, data1) = index_and_parse(&root, "결과 1");
    let (_, _) = index_and_parse(&root, "결과 2");
    let h1 = tree_hashes(&root.join("결과 1"));
    let h2 = tree_hashes(&root.join("결과 2"));
    assert!(h1.len() >= 16, "{h1:#?}");
    assert_eq!(h1, h2);
    let csv = root.join("결과 1").join("cites.csv");
    let s = ok(&[
        os("cites"),
        os("--data"),
        data1.as_os_str(),
        os("--out"),
        csv.as_os_str(),
    ]);
    let text = fs::read_to_string(&csv).expect("csv");
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some(lawpro_ordin::run::CITES_HEADER));
    let total: usize = [
        "3040000/2145180/2112919_20260227",
        "3900000/2158445/2187433_20261116",
        "3040000/9999999/9100001_20250101",
    ]
    .iter()
    .map(|rel| edges(&data1, rel).len())
    .sum();
    assert!(s.contains(&format!("cites: edges={total}")), "{s}");
    assert!(s.contains("resolve_reason ok:"), "{s}");
    println!("{s}");
    assert!(
        text.contains("\"「주차장법」(이하 \"\"법\"\"이라 한다) 제3조\""),
        "따옴표·쉼표 있는 칸은 CSV 따옴표로 감싼다"
    );
}

#[test]
fn central_command_and_cli_failures() {
    let root = tmp("중앙");
    let out = root.join("중앙 결과");
    let html = fx("central_291415_20261020.html");
    let s = ok(&[
        os("central"),
        os("--html"),
        html.as_os_str(),
        os("--kind"),
        os("rule"),
        os("--law-id"),
        os("010820"),
        os("--ef-yd"),
        os("20261020"),
        os("--out"),
        out.as_os_str(),
    ]);
    assert!(s.contains("central: id=KR:rule:010820:20261020"), "{s}");
    assert_eq!(
        read_jsonl(&out.join("nodes.jsonl")).expect("nodes").len(),
        337
    );
    let (good, _, err) = run(&[
        os("central"),
        os("--html"),
        html.as_os_str(),
        os("--kind"),
        os("rule"),
        os("--law-id"),
        os("999999"),
        os("--ef-yd"),
        os("20261020"),
        os("--out"),
        out.as_os_str(),
    ]);
    assert!(!good && err.contains("does not match --law-id"), "{err}");
    let (good, _, _) = run(&[os("없는명령")]);
    assert!(!good);
    let (good, _, err) = run(&[os("index"), os("--upstream"), root.as_os_str()]);
    assert!(!good && err.contains("--lg-codes가 필요하다"), "{err}");
    let (good, _, err) = run(&[
        os("cites"),
        os("--data"),
        root.as_os_str(),
        os("--bogus"),
        os("1"),
    ]);
    assert!(!good && err.contains("모르는 옵션"), "{err}");
    let empty = root.join("빈 데이터");
    fs::create_dir_all(&empty).expect("dir");
    let csv = root.join("빈.csv");
    let s = ok(&[
        os("cites"),
        os("--data"),
        empty.as_os_str(),
        os("--out"),
        csv.as_os_str(),
    ]);
    assert!(s.contains("cites: edges=0"), "{s}");
    // --as-of가 YYYYMMDD가 아니면 파일을 읽기 전에 종료 코드 2.
    for bad in ["2026121", "2026-12-11", "20261311", "2026121x"] {
        let o = Command::new(BIN)
            .args([
                os("parse"),
                os("--upstream"),
                root.as_os_str(),
                os("--index"),
                csv.as_os_str(),
                os("--out"),
                empty.as_os_str(),
                os("--as-of"),
                os(bad),
            ])
            .output()
            .expect("spawn");
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(2), "{bad}: {err}");
        assert!(err.contains("--as-of는 YYYYMMDD"), "{bad}: {err}");
    }
}

/// 오케가 받아 둔 실제 주차장법·시행령·시행규칙 웹 본문(upstream/central_web 사본, 바이트 같음)의 map 줄.
fn real_central_rows() -> String {
    let mut map = String::new();
    for f in ["283743_20260828", "288729_20260828", "288421_20260727"] {
        let path = fx(&format!("central_{f}.html"));
        let doc =
            lawpro_ordin::html::scan(&fs::read_to_string(&path).expect("html")).expect("scan");
        let get = |k: &str| doc.inputs.get(k).cloned().unwrap_or_default();
        let name = get("lsNm");
        let row = serde_json::json!({"law_name":name,"law_id":get("lsId"),
            "kind":lawpro_ordin::cite::law_kind(&name),"ef_yd":get("efYd"),"html_path":path.to_string_lossy()});
        map.push_str(&row.to_string());
        map.push('\n');
    }
    map
}

/// 받은 실제 조례 둘(광진 2112919·광명 2187433)만 든 upstream과 그 색인.
fn real_upstream_and_index(root: &Path) -> (PathBuf, PathBuf) {
    let up = root.join("실제 upstream");
    for s in ["2112919", "2187433"] {
        let d = up.join("ordin_seq").join(s);
        fs::create_dir_all(&d).expect("dir");
        fs::copy(fx(&format!("ordin_{s}.html")), d.join("body.html")).expect("copy");
    }
    let index = root.join("실제 색인").join("ordin_index.jsonl");
    let s = ok(&[
        os("index"),
        os("--upstream"),
        up.as_os_str(),
        os("--lg-codes"),
        fx("lg_codes.csv").as_os_str(),
        os("--out"),
        index.as_os_str(),
    ]);
    assert!(s.contains("index: rows=2 errors=0"), "{s}");
    (up, index)
}

fn parse_with(up: &Path, index: &Path, data: &Path, map: &Path, as_of: Option<&str>) -> String {
    let mut args = vec![
        os("parse"),
        os("--upstream"),
        up.as_os_str(),
        os("--index"),
        index.as_os_str(),
        os("--out"),
        data.as_os_str(),
        os("--central"),
        map.as_os_str(),
    ];
    if let Some(d) = as_of {
        args.extend([os("--as-of"), os(d)]);
    }
    let s = ok(&args);
    assert!(s.contains("parse: parsed=2 skipped=0 errors=0"), "{s}");
    s
}

const GJ: &str = "3040000/2145180/2112919_20260227";
const GM: &str = "3900000/2158445/2187433_20261116";

fn meta_of(data: &Path, rel: &str) -> Value {
    serde_json::from_str(
        &fs::read_to_string(data.join("ordin").join(rel).join("meta.json")).expect("meta"),
    )
    .expect("json")
}

/// L4 앞부분 실제 자료 셈: 실제 조례 둘 × 실제 중앙 법령 셋, as_of=20261211, index → parse → cites.
/// 지어낸 조례·지어낸 중앙 판은 섞지 않는다(resolve_reason별 수가 실제 자료만의 수가 되도록).
#[test]
fn real_data_as_of_20261211_counts() {
    let root = tmp("실제 셈");
    let (up, index) = real_upstream_and_index(&root);
    let map = root.join("real_map.jsonl");
    let rows = real_central_rows();
    fs::write(&map, &rows).expect("w");
    println!("실제중앙 map:\n{rows}");
    let data = root.join("data 20261211");
    let s = parse_with(&up, &index, &data, &map, Some("20261211"));
    assert!(s.contains("as_of=20261211"), "{s}");
    for rel in [GJ, GM] {
        let meta = meta_of(&data, rel);
        assert_eq!(meta["as_of"], "20261211");
        println!(
            "실제셈 {rel}: articles={} nodes={} edges={} unresolved={} unparsed={} by_kind={} by_reason={}",
            meta["articles"],
            meta["nodes"],
            meta["edges"],
            meta["unresolved"],
            meta["unparsed"],
            meta["edges_by_kind"],
            meta["edges_by_reason"]
        );
        for e in edges(&data, rel).iter().filter(|e| e["resolved"] == false) {
            println!(
                "  못풂 {} | {} | {} | {} | {}",
                e["from"], e["evidence"], e["resolve_reason"], e["to"], e["note"]
            );
        }
    }
    let gm = edges(&data, GM);
    assert!(
        gm.iter()
            .any(|e| e["law_name"] == "주차장법" && e["resolved"] == true),
        "광명은 2026-08 판으로 풀린다"
    );
    let gj = edges(&data, GJ);
    let act: Vec<&Value> = gj.iter().filter(|e| e["law_name"] == "주차장법").collect();
    assert!(!act.is_empty());
    assert!(
        act.iter().all(|e| e["to"]
            .as_str()
            .is_some_and(|t| t.starts_with("KR:act:001814:20260828#"))),
        "광진(시행 20260227)도 오늘 기준으로는 2026-08-28 판을 쓴다: {act:#?}"
    );
    let csv = root.join("cites 20261211.csv");
    let s = ok(&[
        os("cites"),
        os("--data"),
        data.as_os_str(),
        os("--out"),
        csv.as_os_str(),
    ]);
    let total = edges(&data, GJ).len() + edges(&data, GM).len();
    assert!(s.contains(&format!("cites: edges={total}")), "{s}");
    println!("실제셈 cites:\n{s}");
}

/// 같은 조례·같은 map을 as_of 두 값으로 풀면 고른 중앙 판이 달라진다.
/// map = 실제 2026 판 셋 + 지어낸 20200101 판 셋 + 파일 없는 20270101 판(주차장법).
#[test]
fn as_of_changes_picked_central_version() {
    let root = tmp("기준일");
    let (_, _, synth_map) = setup(&root);
    let (up, index) = real_upstream_and_index(&root);
    let map = root.join("섞은 map.jsonl");
    let mixed = format!(
        "{}{}",
        fs::read_to_string(&synth_map).expect("map"),
        real_central_rows()
    );
    fs::write(&map, mixed).expect("w");
    let want = |as_of: &str| -> Vec<(&'static str, &'static str)> {
        match as_of {
            "20261211" => vec![
                ("주차장법", "KR:act:001814:20260828#"),
                ("주차장법 시행령", "KR:decree:004946:20260828#"),
                ("주차장법 시행규칙", "KR:rule:008238:20260727#"),
            ],
            _ => vec![
                ("주차장법", "KR:act:001814:20200101#"),
                ("주차장법 시행령", "KR:decree:004946:20200101#"),
                ("주차장법 시행규칙", "KR:rule:008238:20200101#"),
            ],
        }
    };
    let ev = "「주차장법」(이하 \"법\"이라 한다) 제3조";
    let mut picked = Vec::new();
    for as_of in ["20261211", "20250101"] {
        let data = root.join(format!("data {as_of}"));
        parse_with(&up, &index, &data, &map, Some(as_of));
        let mut seen = 0;
        for rel in [GJ, GM] {
            assert_eq!(meta_of(&data, rel)["as_of"], as_of);
            for e in edges(&data, rel) {
                for (law, prefix) in want(as_of) {
                    if e["law_name"] == law {
                        seen += 1;
                        assert!(
                            e["to"].as_str().is_some_and(|t| t.starts_with(prefix)),
                            "{as_of} {law}: {e}"
                        );
                    }
                }
            }
        }
        assert!(seen > 0, "{as_of}: 주차장법 계열 선이 없다");
        picked.push(
            find(&edges(&data, GJ), ev)["to"]
                .as_str()
                .unwrap_or("")
                .to_owned(),
        );
    }
    assert_eq!(
        picked,
        vec![
            "KR:act:001814:20260828#3".to_owned(),
            "KR:act:001814:20200101#3".to_owned()
        ]
    );

    // --as-of를 안 주면 실행일(KST) 8자리를 meta.json과 표준 출력에 남긴다.
    let data = root.join("data 기본");
    let s = parse_with(&up, &index, &data, &map, None);
    let as_of = meta_of(&data, GJ)["as_of"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    assert!(lawpro_ordin::valid_yyyymmdd(&as_of), "{as_of}");
    assert!(s.contains(&format!("as_of={as_of}")), "{s}");
}
