//! 원문 조각 단위 시험. 조각마다 출처 파일(이 크레이트 `tests\data\…`)을 적고, `provenance_*` 시험이 그 파일에
//! 조각이 실제로 들어 있는지(태그·공백을 뺀 글끼리) 본다. 원문에 없는 조각은 「합성(원문 아님)」으로 따로 적는다.
use lawpro_values::pipeline::{csv_chain_id, parse_csv, tax_alias, TARGETS};
use lawpro_values::text::{
    law_cites, norm_name, parking_values, parse_zone_item, qualifier, read_number, tax_values,
    tokens, Frac, TokKind,
};

const DECREE: &str = "central/decree_009419_20261203.html"; // 국토계획법 시행령 292103_20261203
const PARKING_ACT: &str = "central/act_001814_20260828.html"; // 주차장법 283743_20260828
const TAX_ACT: &str = "central/act_001649_20260701.html"; // 지방세법 282559_20260701

fn f(num: u64, den: u64) -> Frac {
    Frac { num, den }
}

fn data(rel: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(rel);
    let bytes = std::fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
    String::from_utf8_lossy(&bytes).into_owned()
}

/// 태그를 빼고 엔티티를 풀고 공백을 모두 뺀 글.
fn flat(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    lawpro_ordin::html::decode(&out)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

fn assert_in_source(rel: &str, frags: &[&str]) {
    let src = flat(&data(rel));
    for fr in frags {
        let k: String = fr.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(src.contains(&k), "{rel} does not contain: {fr}");
    }
}

// ---- 출처 확인

#[test]
fn provenance_central() {
    assert_in_source(DECREE, &[Z1, Z12, Z85_4, Z85_7, Z85_8, Z84_4_1]);
    assert_in_source(PARKING_ACT, &[P_ACT]);
    assert_in_source(TAX_ACT, &[T_ACT_111]);
}

#[test]
fn provenance_ordinances() {
    assert_in_source("ordin_seq/2112919/body.html", &[PK1, PK1_GRACE]);
    assert_in_source("ordin_seq/2187433/body.html", &[PK2, PK2_PASS]);
    assert_in_source("ordin_seq/1592305/body.html", &[TX_1592305]);
    assert_in_source("ordin_seq/1594319/body.html", &[TX_1594319]);
    assert_in_source("ordin_seq/1595459/body.html", &[TX_1595459]);
    assert_in_source("ordin_seq/1596007/body.html", &[TX_1596007]);
    assert_in_source("ordin_seq/1718241/body.html", &[TX_1718241]);
}

// 중앙 조각(tests\data\central\decree_009419_20261203.html)
const Z1: &str = "1. 제1종전용주거지역 : 50퍼센트 이하";
const Z12: &str = "12. 일반공업지역 : 70퍼센트이하";
const Z85_4: &str = "4. 제2종일반주거지역 : 100퍼센트 이상 250퍼센트 이하";
const Z85_7: &str = "7. 중심상업지역 : 200퍼센트 이상 1천500퍼센트 이하";
const Z85_8: &str = "8. 일반상업지역 : 200퍼센트 이상 1천300퍼센트 이하";
const Z84_4_1: &str = "1. 취락지구 : 60퍼센트 이하";
// tests\data\central\act_001814_20260828.html 제9조③
const P_ACT: &str = "그 주차요금의 4배 이내의 금액에 해당하는 가산금을 받을 수 있다.";
// tests\data\central\act_001649_20260701.html 제111조③
const T_ACT_111: &str = "제1항의 표준세율의 100분의 50의 범위에서 가감할 수 있다.";
// tests\data\ordin_seq\2112919\body.html (광진구 주차장 조례 제4조②, 형제 크레이트 시험 자료 사본)
const PK1: &str = "② 구청장은 다음 각 호의 어느 하나에 해당하는 경우에는 법 제9조제3항 및 제14조제2항에 따라 별표 1에 따른 주차요금의 4배를 가산금으로 부과할 수 있으며, 이 경우에 주차요금과 가산금은 함께 부과한다.";
const PK1_GRACE: &str = "다만, 제1호에 해당하는 경우에는 가산금을 부과하기 전에 자진하여 납부하도록 15일의 범위에서 유예기간을 둘 수 있다.";
// tests\data\ordin_seq\2187433\body.html
const PK2: &str = "⑤ 정당한 사유 없이 노상주차장의 주차요금을 납부하지 아니한 사람에게는 주차요금 외에 해당 주차요금의 4배에 해당하는 금액을 가산금으로 부과할 수 있다.";
const PK2_PASS: &str =
    "법 제9조제3항에 따라 별표 1의 1일 주차권 요금의 4배에 해당하는 가산금을 부과할 수 있으며";
// 시·군·구세 조례
const TX_1592305: &str =
    "기본세율: 법 제81조제1항제1호의 세율의 100분의 50에 해당하는 금액을 가산한 세율";
const TX_1594319: &str = "기본세율 : 법 제81조제1항제1호의 세율에 100분의 50을 가산한 세율";
const TX_1595459: &str = "법 제81조제1항제1호나목 세율의 100분의 50을 가산한 세율";
const TX_1596007: &str = "법 제81조제1항제1호나목에서 규정한 표준세율의 100분의 150";
const TX_1718241: &str =
    "법 제111조제1항에 해당하는 재산세의 세율은 표준세율의 100분의 80으로 한다";

// ---- 용도지역 이름 맞춤

#[test]
fn zone_name_spacing_matches() {
    // 합성(원문 아님): 조례 쪽 「제2종 일반주거지역」. 중앙 쪽은 Z85_4(원문).
    let central = parse_zone_item(Z85_4).map(|z| z.key);
    assert_eq!(central.as_deref(), Some("제2종일반주거지역"));
    assert_eq!(norm_name("제2종 일반주거지역"), "제2종일반주거지역");
}

#[test]
fn zone_name_middle_dot_and_paren_ignored_only() {
    // 합성(원문 아님): 가운뎃점·괄호 글자만 무시, 괄호 안 글은 남는다.
    assert_eq!(norm_name("준 주거 지역"), "준주거지역");
    assert_eq!(norm_name("보전ㆍ관리 지역"), "보전관리지역");
    assert_ne!(
        norm_name("제2종일반주거지역(7층 이하)"),
        norm_name("제2종일반주거지역")
    );
}

#[test]
fn zone_name_district_differs_from_central() {
    // 84④1 「취락지구」는 84① 각 호 이름에 없다 → 값은 읽되 맞춤 없음(파이프라인이 key_match=none).
    let z = parse_zone_item(Z84_4_1).unwrap_or_else(|| panic!("parse"));
    assert_eq!(z.key, "취락지구");
    let decree_84_names = [
        "제1종전용주거지역",
        "제2종전용주거지역",
        "제1종일반주거지역",
        "자연환경보전지역",
    ];
    assert!(!decree_84_names.contains(&z.key.as_str()));
}

// ---- 퍼센트·이상 … 이하

#[test]
fn zone_le_percent() {
    let z = parse_zone_item(Z1).unwrap_or_else(|| panic!("parse"));
    assert_eq!(
        (z.key.as_str(), z.op, z.value, z.lo),
        ("제1종전용주거지역", "le", f(50, 100), None)
    );
    assert_eq!(&Z1[z.quote_start..z.quote_end], Z1);
}

#[test]
fn zone_le_without_space() {
    let z = parse_zone_item(Z12).unwrap_or_else(|| panic!("parse"));
    assert_eq!((z.op, z.value), ("le", f(70, 100)));
}

#[test]
fn zone_between_250() {
    let z = parse_zone_item(Z85_4).unwrap_or_else(|| panic!("parse"));
    assert_eq!(
        (z.op, z.lo, z.value),
        ("between", Some(f(100, 100)), f(250, 100))
    );
}

#[test]
fn zone_between_korean_thousand() {
    let z = parse_zone_item(Z85_7).unwrap_or_else(|| panic!("parse"));
    assert_eq!(
        (z.op, z.lo, z.value),
        ("between", Some(f(200, 100)), f(1500, 100))
    );
    let z8 = parse_zone_item(Z85_8).unwrap_or_else(|| panic!("parse"));
    assert_eq!(z8.value, f(1300, 100));
}

#[test]
fn zone_trailing_paren_note_kept_out_of_value() {
    let z = parse_zone_item("1. 취락지구 : 60퍼센트 이하(집단취락지구에 대하여는 개발제한구역의지정및관리에관한특별조치법령이 정하는 바에 의한다)")
        .unwrap_or_else(|| panic!("parse"));
    assert_eq!((z.op, z.value, z.extra_values), ("le", f(60, 100), 0));
}

#[test]
fn number_forms() {
    assert_eq!(
        read_number("1천500퍼센트", 0).map(|x| x.0),
        Some(f(1500, 1))
    );
    assert_eq!(read_number("10,000원", 0).map(|x| x.0), Some(f(10000, 1)));
    assert_eq!(read_number("1만원", 0).map(|x| x.0), Some(f(10000, 1)));
    // 합성(원문 아님): 소수
    assert_eq!(read_number("12.5퍼센트", 0).map(|x| x.0), Some(f(125, 10)));
    let t = tokens("12.5퍼센트");
    assert_eq!(t.first().map(|t| t.value), Some(f(125, 1000)));
}

// ---- 가산금

#[test]
fn parking_act_bound_times_le() {
    let t = tokens(P_ACT);
    let times: Vec<_> = t.iter().filter(|t| t.kind == TokKind::Times).collect();
    assert_eq!(times.len(), 1);
    assert_eq!(times[0].value, f(4, 1));
    assert_eq!(qualifier(P_ACT, times[0].end).map(|q| q.0), Some("le"));
}

#[test]
fn parking_four_times_not_article_numbers() {
    let v = parking_values(PK1);
    assert_eq!(v.iter().map(|x| x.value).collect::<Vec<_>>(), vec![f(4, 1)]);
    assert_eq!(v[0].op, "times_of_fee");
    assert_eq!(&PK1[v[0].quote_start..v[0].quote_end], PK1);
}

#[test]
fn parking_grace_days_not_value() {
    assert!(parking_values(PK1_GRACE).is_empty());
}

#[test]
fn parking_amount_phrase() {
    let v = parking_values(PK2);
    assert_eq!(v.iter().map(|x| x.value).collect::<Vec<_>>(), vec![f(4, 1)]);
}

#[test]
fn parking_annex_number_not_value() {
    // 「별표 1」「제9조제3항」「1일」은 값이 아니다.
    let v = parking_values(PK2_PASS);
    assert_eq!(v.iter().map(|x| x.value).collect::<Vec<_>>(), vec![f(4, 1)]);
}

#[test]
fn parking_two_times_synthetic() {
    // 합성(원문 아님): 받은 자료에 「2배」 가산금 조각이 아직 없다.
    let v = parking_values("주차요금의 2배를 가산금으로 부과한다.");
    assert_eq!(
        v.iter().map(|x| (x.value, x.op)).collect::<Vec<_>>(),
        vec![(f(2, 1), "times_of_fee")]
    );
}

#[test]
fn parking_fraction_200_synthetic() {
    // 합성(원문 아님): 받은 자료에 「100분의 200」 가산금 조각이 아직 없다.
    let v = parking_values("가산금은 해당 주차요금의 100분의 200으로 한다.");
    assert_eq!(
        v.iter().map(|x| (x.value, x.op)).collect::<Vec<_>>(),
        vec![(f(200, 100), "fraction_of_fee")]
    );
}

#[test]
fn article_reference_is_not_value() {
    // 「제9조제3항」: 수 앞이 「제」라 수로 읽지 않는다.
    assert!(tokens("법 제9조제3항 및 제14조제2항").is_empty());
    assert!(parking_values("법 제9조제3항에 따른 가산금").is_empty());
}

// ---- 지방세

#[test]
fn tax_add_amount_form() {
    let v = tax_values(TX_1592305);
    assert_eq!(
        v.iter().map(|x| (x.value, x.op)).collect::<Vec<_>>(),
        vec![(f(50, 100), "add")]
    );
    assert_eq!(
        law_cites(TX_1592305)
            .iter()
            .map(|c| c.1.as_str())
            .collect::<Vec<_>>(),
        vec!["81"]
    );
}

#[test]
fn tax_add_direct_form() {
    let v = tax_values(TX_1594319);
    assert_eq!(
        v.iter().map(|x| (x.value, x.op)).collect::<Vec<_>>(),
        vec![(f(50, 100), "add")]
    );
    let v2 = tax_values(TX_1595459);
    assert_eq!(
        v2.iter().map(|x| (x.value, x.op)).collect::<Vec<_>>(),
        vec![(f(50, 100), "add")]
    );
}

#[test]
fn tax_of_standard_150() {
    let v = tax_values(TX_1596007);
    assert_eq!(
        v.iter().map(|x| (x.value, x.op)).collect::<Vec<_>>(),
        vec![(f(150, 100), "of")]
    );
}

#[test]
fn tax_property_80_and_cite() {
    let v = tax_values(TX_1718241);
    assert_eq!(
        v.iter().map(|x| (x.value, x.op)).collect::<Vec<_>>(),
        vec![(f(80, 100), "of")]
    );
    assert_eq!(
        law_cites(TX_1718241).first().map(|c| c.1.as_str()),
        Some("111")
    );
}

#[test]
fn tax_bound_restated_is_not_value() {
    assert!(tax_values(T_ACT_111).is_empty());
    let t = tokens(T_ACT_111);
    assert_eq!(
        t.iter()
            .find(|t| t.kind == TokKind::Fraction)
            .map(|t| t.value),
        Some(f(50, 100))
    );
}

#[test]
fn tax_cite_branch_and_alias() {
    // 합성(원문 아님): 가지 조·다른 법 인용.
    let c = law_cites(
        "법 제84조의3제1항에 따른 세율, 「지방세기본법」 제2조, 영 제5조, 「지방세법」 제111조",
    );
    assert_eq!(
        c.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(),
        vec!["84_3", "111"]
    );
    assert_eq!(tax_alias("11"), "14");
    assert_eq!(tax_alias("111"), "111");
}

#[test]
fn tax_gagam_word_not_sub() {
    // 합성(원문 아님): 「가감한 세율」의 「감한」은 감(sub)이 아니다.
    assert!(tax_values("표준세율에 100분의 30을 더하여 가감한 세율")
        .iter()
        .all(|x| x.op != "sub"));
    let v = tax_values("법 제111조제1항의 표준세율에 100분의 20을 감한 세율");
    assert_eq!(
        v.iter().map(|x| (x.value, x.op)).collect::<Vec<_>>(),
        vec![(f(20, 100), "sub")]
    );
}

#[test]
fn tax_exemption_and_heavy_and_glued_not_fp() {
    // 감면 조례 「경감한다」는 표준세율 가감(sub)이 아니다.
    assert!(tax_values("「지방세법」제28조제1항제6호나목에 따라 산출된 등기분 등록면허세의 100분의 75를 2028년 12월 31일까지 경감한다.").is_empty());
    // 취득세 중과기준세율(제13조의2)은 제14조 표준세율 가감(of)이 아니다.
    assert!(tax_values("법 제11조제1항제7호나목의 세율을 표준세율로 하여 해당 세율에 중과기준세율의 100분의 200을 합한 세율").is_empty());
    // 미분리 조문 블록에서 다음 호 번호(2.)가 붙은 100분의 1502. 는 값으로 오인하지 않는다.
    assert!(tax_values("기본세율의 100분의 1502. 연면적에 대한 세율").is_empty());
}

// ---- 사슬 id

#[test]
fn chain_id_from_csv_for_decree() {
    let csv = parse_csv(&data("chains.csv"));
    let t84 = TARGETS
        .iter()
        .find(|t| t.article == "84")
        .copied()
        .unwrap_or_else(|| panic!("t84"));
    let t85 = TARGETS
        .iter()
        .find(|t| t.article == "85")
        .copied()
        .unwrap_or_else(|| panic!("t85"));
    assert_eq!(csv_chain_id(&csv, &t84).as_deref(), Some("009419_84_1"));
    assert_eq!(csv_chain_id(&csv, &t85).as_deref(), Some("009419_85_1"));
    let t9 = TARGETS
        .iter()
        .find(|t| t.article == "9")
        .copied()
        .unwrap_or_else(|| panic!("t9"));
    assert_eq!(csv_chain_id(&csv, &t9).as_deref(), Some("001814_9_2"));
}

fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

#[test]
fn prop_tax_exemption_heavy_glued_and_standard_oracle() {
    let mut rng = 0xBA5E_FA11_2026_u64;
    let taxes = ["취득세", "재산세", "등록면허세", "주민세"];
    for _ in 0..200 {
        let tax = taxes[(xorshift64(&mut rng) as usize) % taxes.len()];
        let pct = 5 + (xorshift64(&mut rng) % 45);
        let mult = 60 + (xorshift64(&mut rng) % 90);
        let glued = 1000 + (xorshift64(&mut rng) % 900);

        let ex_txt = format!(
            "「지방세법」제28조에 따라 산출된 {tax}의 100분의 {pct}를 2028년까지 경감한다."
        );
        assert!(tax_values(&ex_txt).is_empty(), "exemption FP: {ex_txt}");

        let heavy_txt = format!("해당 세율에 중과기준세율의 100분의 {mult}을 합한 세율로 한다.");
        assert!(
            tax_values(&heavy_txt).is_empty(),
            "heavy-base FP: {heavy_txt}"
        );

        let heavy2_txt = format!("중과세율의 100분의 {mult}을 적용한다.");
        assert!(
            tax_values(&heavy2_txt).is_empty(),
            "heavy-rate FP: {heavy2_txt}"
        );

        let glued_txt = format!("기본세율의 100분의 {glued}. 연면적에 대한 세율");
        assert!(
            tax_values(&glued_txt).is_empty(),
            "glued-item FP: {glued_txt}"
        );

        let ok_of =
            format!("법 제111조제1항에 해당하는 {tax} 세율은 표준세율의 100분의 {mult}으로 한다.");
        let got_of = tax_values(&ok_of);
        assert_eq!(got_of.len(), 1, "standard of miss: {ok_of}");
        assert_eq!((got_of[0].value, got_of[0].op), (f(mult, 100), "of"));

        let ok_add =
            format!("법 제81조에 따른 {tax} 세율은 표준세율에 100분의 {pct}을 가산한 세율로 한다.");
        let got_add = tax_values(&ok_add);
        assert_eq!(got_add.len(), 1, "standard add miss: {ok_add}");
        assert_eq!((got_add[0].value, got_add[0].op), (f(pct, 100), "add"));

        let ok_sub = format!(
            "법 제111조에 따른 {tax} 세율은 표준세율에서 100분의 {pct}을 감한 세율로 한다."
        );
        let got_sub = tax_values(&ok_sub);
        assert_eq!(got_sub.len(), 1, "standard sub miss: {ok_sub}");
        assert_eq!((got_sub[0].value, got_sub[0].op), (f(pct, 100), "sub"));
    }

    // Shrunk positive control: replacing `중과기준세율의` with `표준세율의` MUST flip empty -> matched.
    let clean = tax_values("표준세율의 100분의 150으로 한다.");
    assert_eq!(clean.len(), 1);
    assert_eq!(clean[0].op, "of");
}

#[test]
fn prop_parking_surcharge_excludes_penalty_and_annex() {
    let mut rng = 0x9A8C_0018_1492_u64;
    for _ in 0..160 {
        let rate = 1 + (xorshift64(&mut rng) % 10);
        let mult = 1 + (xorshift64(&mut rng) % 4);
        let frac = 50 + (xorshift64(&mut rng) % 350);

        let penalty = format!("과징금을 납부기한까지 납부하지 아니한 경우에는 체납액의 100분의 {rate}에 해당하는 가산금을 징수한다.");
        assert!(parking_values(&penalty).is_empty(), "penalty FP: {penalty}");

        let arrears = format!("체납액에 대하여 100분의 {rate}의 가산금을 부과한다.");
        assert!(parking_values(&arrears).is_empty(), "arrears FP: {arrears}");

        let annex = format!(
            "개방된 부설주차장에 무단주차한 경우 주차요금의 {mult}배의 가산금을 징수할 수 있다."
        );
        assert!(parking_values(&annex).is_empty(), "annex FP: {annex}");

        let ok_times = format!(
            "노상주차장 주차요금 외에 그 주차요금의 {mult}배에 해당하는 가산금을 징수할 수 있다."
        );
        let got_t = parking_values(&ok_times);
        assert_eq!(got_t.len(), 1, "times miss: {ok_times}");
        assert_eq!((got_t[0].value, got_t[0].op), (f(mult, 1), "times_of_fee"));

        let ok_frac =
            format!("주차요금 외에 그 주차요금의 100분의 {frac}에 해당하는 가산금을 받을 수 있다.");
        let got_f = parking_values(&ok_frac);
        assert_eq!(got_f.len(), 1, "frac miss: {ok_frac}");
        assert_eq!(
            (got_f[0].value, got_f[0].op),
            (f(frac, 100), "fraction_of_fee")
        );
    }

    // Shrunk positive control: removing `과징금`/`체납액` and citing `주차요금` flips empty -> matched.
    assert!(parking_values("과징금 체납액의 100분의 5에 해당하는 가산금").is_empty());
    assert_eq!(
        parking_values("주차요금의 4배에 해당하는 가산금")
            .iter()
            .map(|x| (x.value, x.op))
            .collect::<Vec<_>>(),
        vec![(f(4, 1), "times_of_fee")]
    );
}

#[test]
fn tax_haphan_classified_as_add_and_heavy_base_still_excluded() {
    let s = "1. 기본세율: 법 제81조제1항제1호 세율의 100분의 50을 합한 세율";
    let v = tax_values(s);
    assert_eq!(v.len(), 1);
    assert_eq!((v[0].value, v[0].op), (f(50, 100), "add"));

    let heavy = "해당 세율에 중과기준세율의 100분의 200을 합한 세율";
    assert!(tax_values(heavy).is_empty());

    let non_add = "적합한 세율의 100분의 120으로 한다.";
    let v2 = tax_values(non_add);
    assert_eq!(v2.len(), 1);
    assert_eq!((v2[0].value, v2[0].op), (f(120, 100), "of"));
}
