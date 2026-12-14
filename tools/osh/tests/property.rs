use std::collections::BTreeMap;

use oshscan::html::parse_html_doc;
use oshscan::id::{circled_para_num, format_node_id, is_valid_sha256, validate_node_id};
use oshscan::scan::{scan_line, Ctx, LineCtx};
use oshscan::{analyze, Corpus, GovDoc};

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

#[test]
fn prop_1_external_continuation_and_old_law_isolation() {
    let mut rng = Rng::new(0x0540_0001);
    let ext_laws = [
        "근로기준법",
        "건설산업기본법",
        "화학물질관리법",
        "위험물안전관리법",
        "건축법",
    ];
    let conjs = [" 및 ", " 또는 ", ", ", "ㆍ"];
    let (defs, titles) = (BTreeMap::new(), BTreeMap::new());
    let cx = LineCtx {
        defs: &defs,
        titles: &titles,
        family_act: None,
    };

    for case in 0..200 {
        let ext = *rng.pick(&ext_laws);
        let conj = *rng.pick(&conjs);
        let a1 = rng.range(1, 150);
        let p1 = rng.range(1, 6);
        let a2 = rng.range(1, 150);
        let p2 = rng.range(1, 6);
        let line = format!(
            "「{ext}」 제{a1}조제{p1}항에 따른 의무{conj}제{a2}조제{p2}항에 따른 요건과 종전의 제{a1}조"
        );
        let refs = scan_line(&line, &cx);
        assert!(
            refs.len() >= 3,
            "seed=0x0540_0001 case={case} expected >=3 refs: {refs:?}"
        );
        assert!(
            refs.iter().all(|r| r.ctx != Ctx::SelfDoc),
            "seed=0x0540_0001 case={case} leaked SelfDoc: {refs:?} line={line}"
        );

        let own = rng.range(1, 175);
        let own_line = format!("사업주는 제{own}조제1항에 따라 조치하여야 한다.");
        let own_refs = scan_line(&own_line, &cx);
        assert_eq!(own_refs.len(), 1);
        assert_eq!(own_refs[0].ctx, Ctx::SelfDoc);
        assert_eq!(own_refs[0].art, (own as u32, 0));
    }

    let pos_ctrl = scan_line("제15조제1항에 따른 안전보건관리책임자", &cx);
    assert!(
        pos_ctrl.iter().any(|r| r.ctx == Ctx::SelfDoc),
        "positive control failed: SelfDoc oracle did not trigger"
    );
}

#[test]
fn prop_2_inline_and_unclosed_img_never_swallows_prose() {
    let mut rng = Rng::new(0x0540_0002);
    for case in 0..200 {
        let a_good = rng.range(2, 40) as u32;
        let a_missing = rng.range(300, 900) as u32;
        let unclosed = (case % 2) == 0;
        let img_tag = if unclosed {
            format!("<img src=\"formula_{case}.png\" alt=\"식 {case}\"")
        } else {
            format!("<img src=\"formula_{case}.png\" alt=\"식 {case}\" />")
        };
        let html = format!(
            "<div class=\"lawcon\">\n\
             <p class=\"pty1_p4\">제1조(기준) ① 기준식 {img_tag}\n\
             <p class=\"pty1_de2_1\">② 제{a_good}조 및 제{a_missing}조에 따른다.</p>\n\
             <p class=\"pty1_p4\">제{a_good}조(대상) ① 본문이다.</p>\n\
             </div>"
        );
        let doc = parse_html_doc(
            "prop2.html",
            "KR:act:001766:20261208",
            "act",
            "001766",
            "285379",
            "20261208",
            "산업안전보건법",
            html.as_bytes(),
        )
        .expect("parse");
        assert!(
            doc.articles.contains_key(&(a_good, 0)),
            "case={case} unclosed={unclosed} lost article 제{a_good}조"
        );
        let gov = GovDoc {
            ef_yd: "20261002".to_string(),
            body: String::new(),
            buchik: String::new(),
        };
        let rep = analyze(
            &Corpus {
                docs: vec![doc],
                gov,
            },
            20261214,
            false,
        )
        .expect("analyze");
        assert!(
            rep.candidates
                .iter()
                .any(|c| c.kind == "missing_target"
                    && c.target.contains(&format!("제{a_missing}조"))),
            "case={case} unclosed={unclosed} dropped citation after <img: {:?}",
            rep.candidates
        );
    }

    let clean_html = "<div class=\"lawcon\"><p class=\"pty1_p4\">제1조(기준) ① 제2조에 따른다.</p><p class=\"pty1_p4\">제2조(대상) ① 정상.</p></div>";
    let clean_doc = parse_html_doc(
        "clean.html",
        "KR:act:001766:20261208",
        "act",
        "001766",
        "285379",
        "20261208",
        "산업안전보건법",
        clean_html.as_bytes(),
    )
    .expect("parse");
    let rep = analyze(
        &Corpus {
            docs: vec![clean_doc],
            gov: GovDoc {
                ef_yd: "20261002".to_string(),
                body: String::new(),
                buchik: String::new(),
            },
        },
        20261214,
        false,
    )
    .expect("analyze");
    assert!(
        rep.candidates.is_empty(),
        "positive control failed: clean doc emitted unexpected candidates"
    );
}

#[test]
fn prop_3_circled_numerals_1_to_50_roundtrip_and_indexing() {
    let mut rng = Rng::new(0x0540_0003);
    let circled: Vec<char> =
        "①②③④⑤⑥⑦⑧⑨⑩⑪⑫⑬⑭⑮⑯⑰⑱⑲⑳㉑㉒㉓㉔㉕㉖㉗㉘㉙㉚㉛㉜㉝㉞㉟㊱㊲㊳㊴㊵㊶㊷㊸㊹㊺㊻㊼㊽㊾㊿"
            .chars()
            .collect();

    for case in 0..200 {
        let max_p = rng.range(21, 51);
        let mut body = String::from(
            "<div class=\"lawcon\"><p class=\"pty1_p4\">제10조(다항조문) ① 첫째 항이다.</p>",
        );
        for p in 2..=max_p {
            let sym = circled[p - 1];
            assert_eq!(circled_para_num(sym), Some(p as u32));
            body.push_str(&format!("<p class=\"pty1_de2_1\">{sym} 제{p}항 본문.</p>"));
        }
        let target_ok = rng.range(21, max_p + 1);
        let target_miss = max_p + 1;
        body.push_str(&format!(
            "<p class=\"pty1_p4\">제11조(참조) ① 제10조제{target_ok}항 및 제10조제{target_miss}항에 따른다.</p></div>"
        ));

        let doc = parse_html_doc(
            "prop3.html",
            "KR:act:001766:20261208",
            "act",
            "001766",
            "285379",
            "20261208",
            "산업안전보건법",
            body.as_bytes(),
        )
        .expect("parse");
        let art10 = doc.articles.get(&(10, 0)).expect("art 10");
        assert_eq!(art10.paras.len(), max_p, "case={case} para count mismatch");

        let rep = analyze(
            &Corpus {
                docs: vec![doc],
                gov: GovDoc {
                    ef_yd: "20261002".to_string(),
                    body: String::new(),
                    buchik: String::new(),
                },
            },
            20261214,
            false,
        )
        .expect("analyze");
        assert!(
            !rep.candidates
                .iter()
                .any(|c| c.target.contains(&format!("제10조제{target_ok}항"))),
            "case={case} false missing_target on valid high para {target_ok}"
        );
        assert!(
            rep.candidates.iter().any(|c| c.kind == "missing_target"
                && c.target.contains(&format!("제10조제{target_miss}항"))),
            "case={case} failed to catch missing para {target_miss}"
        );
    }
}

#[test]
fn prop_4_spec_ids_boundary_and_sha256_validator() {
    let mut rng = Rng::new(0x0540_0004);
    let kinds = ["act", "decree", "rule"];
    let moks = ['가', '나', '다', '라', '마', '바', '사'];

    for case in 0..200 {
        let kind = *rng.pick(&kinds);
        let lid = format!("{:06}", rng.range(1, 999_999));
        let y = rng.range(1990, 2030);
        let m = rng.range(1, 13);
        let d = rng.range(1, 29);
        let doc_id = format!("KR:{kind}:{lid}:{y:04}{m:02}{d:02}");
        let art = (rng.range(1, 300) as u32, rng.range(0, 5) as u32);
        let para = Some(rng.range(1, 25) as u32);
        let item = Some((rng.range(1, 30) as u32, rng.range(0, 3) as u32));
        let mk = Some(*rng.pick(&moks));

        let nid = format_node_id(&doc_id, art, para, item, mk).expect("canonical id");
        assert!(
            validate_node_id(&nid).is_ok(),
            "case={case} valid id rejected: {nid}"
        );
        assert!(nid.is_ascii());

        let too_deep = format!("{nid}-1");
        assert!(
            validate_node_id(&too_deep).is_err(),
            "case={case} depth-5 id accepted: {too_deep}"
        );
    }

    assert!(validate_node_id("KR:act:001766:20261208#15-1-1-1-1").is_err());
    assert!(!is_valid_sha256("not-a-sha"));
}

#[test]
fn prop_5_buchik_isolation_never_shadows_main_body() {
    let mut rng = Rng::new(0x0540_0005);
    for case in 0..200 {
        let a_main = rng.range(1, 30) as u32;
        let a_only_buchik = rng.range(40, 120) as u32;
        let html = format!(
            "<div class=\"lawcon\">\n\
             <p class=\"pty1_p4\">제{a_main}조(본칙) ① 제{a_only_buchik}조를 인용한다.</p>\n\
             </div>\n\
             <div id=\"arDivArea\">\n\
             <p class=\"pty1_p4\">제{a_main}조(부칙시행일) 부칙 내용.</p>\n\
             <p class=\"pty1_p4\">제{a_only_buchik}조(경과조치) 부칙 전용 조문.</p>\n\
             </div>"
        );
        let doc = parse_html_doc(
            "prop5.html",
            "KR:act:001766:20261208",
            "act",
            "001766",
            "285379",
            "20261208",
            "산업안전보건법",
            html.as_bytes(),
        )
        .expect("parse");
        assert_eq!(
            doc.articles.get(&(a_main, 0)).map(|a| a.title.as_str()),
            Some("본칙")
        );
        assert!(!doc.articles.contains_key(&(a_only_buchik, 0)));

        let rep = analyze(
            &Corpus {
                docs: vec![doc],
                gov: GovDoc {
                    ef_yd: "20261002".to_string(),
                    body: String::new(),
                    buchik: String::new(),
                },
            },
            20261214,
            false,
        )
        .expect("analyze");
        assert!(
            rep.candidates.iter().any(|c| {
                c.kind == "missing_target" && c.target.contains(&format!("제{a_only_buchik}조"))
            }),
            "case={case} buchik article shadowed missing main-body target"
        );
    }
}

#[test]
fn prop_6_detector_precision_stale_date_deleted_and_agency() {
    let mut rng = Rng::new(0x0540_0006);
    let gov = GovDoc {
        ef_yd: "20261002".to_string(),
        body: "고용노동부장관 행정안전부장관 기후에너지환경부장관".to_string(),
        buchik: "종전의 노동부장관은 고용노동부장관으로, 행정자치부장관은 행정안전부장관으로 본다."
            .to_string(),
    };
    let old_agencies = ["노동부장관", "행정자치부장관"];
    let new_agencies = ["고용노동부장관", "행정안전부장관"];

    for case in 0..200 {
        let del_art = rng.range(10, 80) as u32;
        let past_year = rng.range(2015, 2026);
        let future_year = rng.range(2027, 2035);
        let old_ag = *rng.pick(&old_agencies);
        let new_ag = *rng.pick(&new_agencies);
        let inject_bad = (case % 2) == 0;

        let html = if inject_bad {
            format!(
                "<div class=\"lawcon\">\n\
                 <p class=\"pty1_p4\">제1조(검사) ① 제{del_art}조에 따라 {past_year}년 12월 31일까지 {old_ag}에게 보고한다.</p>\n\
                 <p class=\"pty1_p4\">제{del_art}조 삭제 &lt;2020. 1. 1.&gt;</p>\n\
                 </div>"
            )
        } else {
            format!(
                "<div class=\"lawcon\">\n\
                 <p class=\"pty1_p4\">제1조(정상) ① 제{del_art}조에 따라 {future_year}년 12월 31일까지 {new_ag}에게 보고한다.</p>\n\
                 <p class=\"pty1_p4\">제{del_art}조(유효) ① 유효한 조문이다.</p>\n\
                 </div>"
            )
        };

        let doc = parse_html_doc(
            "prop6.html",
            "KR:act:001766:20261208",
            "act",
            "001766",
            "285379",
            "20261208",
            "산업안전보건법",
            html.as_bytes(),
        )
        .expect("parse");

        let rep = analyze(
            &Corpus {
                docs: vec![doc],
                gov: gov.clone(),
            },
            20261214,
            false,
        )
        .expect("analyze");

        if inject_bad {
            assert!(
                rep.candidates.iter().any(|c| c.kind == "deleted_target"),
                "case={case} missed deleted_target"
            );
            assert!(
                rep.candidates.iter().any(|c| c.kind == "stale_date"),
                "case={case} missed stale_date"
            );
            assert!(
                rep.candidates.iter().any(|c| c.kind == "stale_agency"),
                "case={case} missed stale_agency"
            );
        } else {
            assert!(
                rep.candidates.is_empty(),
                "case={case} FP on clean statute: {:?}",
                rep.candidates
            );
        }
    }
}

#[test]
fn prop_7_editorial_move_tags_and_multiline_deleted_articles() {
    let mut rng = Rng::new(0x0540_0007);
    for case in 0..200 {
        let moved_art = rng.range(4, 15) as u32;
        let dest_art = rng.range(16, 25) as u32;
        let mut full_html =
            String::from("<div class=\"lawcon\">\n<p class=\"pty1_p4\">제1조(범위) ① 제2조부터 제");
        full_html.push_str(&format!("{dest_art}조까지를 준용한다.</p>\n"));
        for a in 2..=dest_art {
            if a == moved_art {
                full_html.push_str(&format!(
                    "<p class=\"pty1_p4\">제{a}조</p>\n<p class=\"pty1_de2\">[종전 제{a}조는 제{dest_art}조로 이동 &lt;2023. 11. 14.&gt;]</p>\n"
                ));
            } else if a == dest_art {
                full_html.push_str(&format!(
                    "<p class=\"pty1_p4\">제{a}조(이전됨) ① 본문.</p>\n<p class=\"pty1_de2\">[제{moved_art}조에서 이동 &lt;2023. 11. 14.&gt;]</p>\n"
                ));
            } else {
                full_html.push_str(&format!("<p class=\"pty1_p4\">제{a}조(정상) ① 본문.</p>\n"));
            }
        }
        full_html.push_str("</div>");

        let doc = parse_html_doc(
            "prop7.html",
            "KR:rule:007363:20260302",
            "rule",
            "007363",
            "273603",
            "20260302",
            "산업안전보건기준에 관한 규칙",
            full_html.as_bytes(),
        )
        .expect("parse");
        assert!(doc.articles.get(&(moved_art, 0)).is_some_and(|a| a.deleted));

        let rep = analyze(
            &Corpus {
                docs: vec![doc],
                gov: GovDoc {
                    ef_yd: "20261002".to_string(),
                    body: String::new(),
                    buchik: String::new(),
                },
            },
            20261214,
            false,
        )
        .expect("analyze");
        assert!(
            rep.candidates.is_empty(),
            "case={case} FP on moved/deleted article: {:?}",
            rep.candidates
        );
    }

    let pos_html = "<div class=\"lawcon\">\n\
        <p class=\"pty1_p4\">제1조(인용) ① 제3조에 따른다.</p>\n\
        <p class=\"pty1_p4\">제3조</p>\n\
        <p class=\"pty1_de2\">[종전 제3조는 제4조로 이동 &lt;2023. 11. 14.&gt;]</p>\n\
        <p class=\"pty1_p4\">제4조(이동) ① 본문.</p>\n\
        </div>";
    let pos_doc = parse_html_doc(
        "prop7_pos.html",
        "KR:rule:007363:20260302",
        "rule",
        "007363",
        "273603",
        "20260302",
        "산업안전보건기준에 관한 규칙",
        pos_html.as_bytes(),
    )
    .expect("parse");
    let pos_rep = analyze(
        &Corpus {
            docs: vec![pos_doc],
            gov: GovDoc {
                ef_yd: "20261002".to_string(),
                body: String::new(),
                buchik: String::new(),
            },
        },
        20261214,
        false,
    )
    .expect("analyze");
    assert!(
        pos_rep
            .candidates
            .iter()
            .any(|c| c.kind == "deleted_target"),
        "positive control failed: direct citation to moved/deleted article was not caught"
    );
}

#[test]
fn prop_8_long_external_list_amendment_law_and_malformed_refs() {
    let mut rng = Rng::new(0x0540_0008);
    let mut defs = BTreeMap::new();
    defs.insert("안전보건규칙".to_string(), Some("std".to_string()));
    let titles = BTreeMap::new();
    let cx = LineCtx {
        defs: &defs,
        titles: &titles,
        family_act: None,
    };

    for case in 0..200 {
        let a1 = rng.range(1, 20);
        let a2 = rng.range(21, 50);
        let a3 = rng.range(260, 520);
        let law_no = rng.range(10000, 22000);
        let line = format!(
            "안전보건규칙 제{a1}조, 제{a2}조까지, 제{a3}조에서 정한 기준 및 법률 제{law_no}호 산업안전보건법 일부개정법률 제{a1}조제2항"
        );
        let refs = scan_line(&line, &cx);
        assert!(
            refs.iter()
                .any(|r| r.art == (a3 as u32, 0) && r.ctx == Ctx::Abbrev("std".to_string())),
            "case={case} dropped Abbrev across stray 까지: {refs:?}"
        );
        assert!(
            refs.iter().all(|r| r.ctx != Ctx::SelfDoc),
            "case={case} leaked SelfDoc from 일부개정법률 or list: {refs:?}"
        );

        let mal = oshscan::detect::malformed_refs(&line);
        assert_eq!(
            mal.len(),
            1,
            "case={case} failed to catch stray 까지 malformed_ref"
        );

        let typo_line = format!("법 제{a2}조제1항에{a1}호에 따른 기준");
        let mal2 = oshscan::detect::malformed_refs(&typo_line);
        assert_eq!(
            mal2.len(),
            1,
            "case={case} failed to catch 에N호 malformed_ref"
        );
    }

    let clean_line = "법 제98조제1항제2호 및 제20조부터 제22조까지, 제33조에 따른 기준";
    assert!(
        oshscan::detect::malformed_refs(clean_line).is_empty(),
        "positive control failed: clean ref triggered malformed_refs"
    );
}
