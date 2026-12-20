use std::collections::{BTreeMap, BTreeSet};

use crate::html::{escape_html, render_page, PageShell, SITE_DESC, SITE_NAME};
use crate::ids::format_ef_yd;
use crate::ingest::domain_korean_label;
use crate::json::Json;
use crate::model::{
    format_usize, ArticleDetail, AtlasData, CandidateRecord, DecisionTable, DomainMeta, ExamScope,
    MunicipalDot, NumericChain, StatuteCard,
};
use crate::plates::{
    delegation_tiers_narrow_svg, hbar_panels_svg, honesty_counts, honesty_ledger_svg,
    lean_library_stats, DelegationTier, HBarPanel, HBarRow, PlateError, PlateWidth,
};
use crate::sha256;

const TOKENS_CSS: &str = include_str!("../assets/tokens.css");
const COMPONENTS_CSS: &str = include_str!("../assets/components.css");
const APP_JS: &str = include_str!("../assets/app.js");

const MAX_STOPS_PER_COL: usize = 24;

pub fn render_all_files(data: &AtlasData) -> Result<BTreeMap<String, String>, PlateError> {
    let mut files = BTreeMap::new();

    files.insert("assets/tokens.css".to_string(), TOKENS_CSS.to_string());
    files.insert(
        "assets/components.css".to_string(),
        COMPONENTS_CSS.to_string(),
    );
    files.insert("assets/app.js".to_string(), APP_JS.to_string());
    files.insert(".nojekyll".to_string(), String::new());
    files.insert("robots.txt".to_string(), render_robots_txt());
    files.insert("llms.txt".to_string(), render_llms_txt(data));
    files.insert("llms-full.txt".to_string(), render_llms_full_txt(data));
    files.insert("data/map.json".to_string(), render_map_json(data));
    files.insert(
        "api/v1/manifest.json".to_string(),
        render_agent_manifest_json(data),
    );
    files.insert(
        "api/v1/search-index.json".to_string(),
        render_agent_search_index_json(data),
    );
    files.insert(
        "api/v1/graph.json".to_string(),
        render_agent_graph_json(data),
    );
    files.insert(
        "api/v1/faults.json".to_string(),
        render_agent_faults_json(data),
    );
    files.insert("openapi.json".to_string(), render_openapi_json());
    files.insert(
        ".well-known/agent-card.json".to_string(),
        render_agent_card_json(),
    );

    files.insert("index.html".to_string(), render_index_html(data)?);
    files.insert("chains.html".to_string(), render_chains_html(data));
    files.insert("candidates.html".to_string(), render_candidates_html(data));
    files.insert("lean.html".to_string(), render_lean_html(data)?);

    for dom in &data.domains {
        let path = format!("domains/{}/index.html", dom.slug);
        files.insert(path, render_domain_html(data, dom));
    }

    let build_json = render_build_json(data, &files);
    files.insert("data/build.json".to_string(), build_json);

    Ok(files)
}

/// One plate figure: eyebrow + caption + KPI strip, then every SVG variant
/// (CSS shows the wide one on desktop and the narrow one on phones).
fn plate_figure(
    eyebrow: &str,
    caption_id: &str,
    caption: &str,
    kpis: &[(String, &str)],
    svgs: &[String],
) -> String {
    let mut out = String::with_capacity(svgs.iter().map(String::len).sum::<usize>() + 1_024);
    out.push_str(&format!(
        "<figure class=\"s1-plate\" aria-labelledby=\"{id}\">\n<div class=\"s1-plate-head\"><div><span class=\"eyebrow\">{eyebrow}</span><figcaption id=\"{id}\">{caption}</figcaption></div>",
        id = escape_html(caption_id),
        eyebrow = escape_html(eyebrow),
        caption = escape_html(caption),
    ));
    if !kpis.is_empty() {
        out.push_str("<div class=\"s1-plate-kpis\">");
        for (value, label) in kpis {
            out.push_str(&format!(
                "<span><strong class=\"num\">{}</strong> {}</span>",
                escape_html(value),
                escape_html(label)
            ));
        }
        out.push_str("</div>");
    }
    out.push_str("</div>\n");
    for svg in svgs {
        out.push_str(svg);
    }
    out.push_str("</figure>\n");
    out
}

fn render_robots_txt() -> String {
    "\
# kr-delegation-atlas robots.txt (2-Axis AI Search vs Training Policy)

# Axis 1: Search & Retrieval Crawlers (Allowed — non-JS pre-rendered HTML + llms.txt)
User-agent: OAI-SearchBot
Allow: /

User-agent: Claude-SearchBot
Allow: /

User-agent: ChatGPT-User
Allow: /

User-agent: Claude-User
Allow: /

User-agent: PerplexityBot
Allow: /

User-agent: Perplexity-User
Allow: /

User-agent: Googlebot
Allow: /

User-agent: Bingbot
Allow: /

User-agent: Applebot
Allow: /

# Axis 2: Training Consent (Public Korean Statutes Copyright Act Art. 7 + CC0 1.0 Data)
User-agent: GPTBot
Allow: /

User-agent: ClaudeBot
Allow: /

User-agent: Google-Extended
Allow: /

User-agent: Applebot-Extended
Allow: /

User-agent: CCBot
Allow: /

User-agent: Bytespider
Allow: /

User-agent: Meta-ExternalAgent
Allow: /

User-agent: *
Allow: /
"
    .to_string()
}

fn render_llms_txt(data: &AtlasData) -> String {
    let total_statutes = data.statutes.iter().filter(|s| !s.is_stub).count();
    let total_values: usize = data.chains.iter().map(|c| c.dots.len()).sum();
    let total_theorems: usize = data.lean_modules.iter().map(|m| m.theorems.len()).sum();
    let total_human: usize = data.candidates.iter().filter(|c| c.human_checked).count();
    let total_model: usize = data.candidates.iter().filter(|c| c.model_reviewed).count();
    let ref_scopes = data
        .exams
        .iter()
        .filter(|e| e.exam_name.contains("참고 범위"))
        .count();
    let qual_exams = data.exams.len().saturating_sub(ref_scopes);

    let mut out = String::new();
    out.push_str(&format!("# {SITE_NAME}\n\n"));
    out.push_str(&format!("> {SITE_DESC}\n\n"));
    out.push_str("## 요약 통계 (생성기 원본 집계)\n\n");
    out.push_str(&format!("- 분야 수: {}\n", data.domains.len()));
    if data.ordinances_collected > 0 {
        out.push_str(&format!(
            "- 수록 중앙 법령 수: {} (연결 자치법규 {}건 별도 추출)\n",
            total_statutes,
            format_usize(data.ordinances_collected)
        ));
    } else {
        out.push_str(&format!("- 수록 중앙 법령 수: {}\n", total_statutes));
    }
    out.push_str(&format!(
        "- 숫자 범위 위임 사슬(L5 bounds): {}\n",
        data.chains.len()
    ));
    out.push_str(&format!(
        "- 지자체 추출 수치: {}건 (L5 {}개 상위 범위 사슬 Lean 커널 검증)\n",
        format_usize(total_values),
        format_usize(data.chains.len())
    ));
    out.push_str(&format!(
        "- 전체 자치법규 위임 사슬(spec/chains.csv): {}\n",
        data.ordinance_groups.len()
    ));
    out.push_str(&format!(
        "- 자치단체 기관코드(spec/lg_codes.csv): {}\n",
        data.lg_codes.len()
    ));
    out.push_str(&format!(
        "- 불일치 후보 수: {} (사람 확인: {}, 모델 표본 검수: {})\n",
        data.candidates.len(),
        total_human,
        total_model
    ));
    out.push_str(&format!(
        "- Lean 4 모듈 / 정리 수: {} / {} (도구체인: {}, Mathlib 미사용)\n",
        data.lean_modules.len(),
        total_theorems,
        data.lean_toolchain
    ));
    if ref_scopes > 0 {
        out.push_str(&format!(
            "- 연결 시험·학습 범위 수: {} (국가자격 시험 {} + 중대재해처벌법 연계 참고 범위 {})\n\n",
            data.exams.len(),
            qual_exams,
            ref_scopes
        ));
    } else {
        out.push_str(&format!(
            "- 연결 시험·학습 범위 수: {} (국가자격 시험 {})\n\n",
            data.exams.len(),
            qual_exams
        ));
    }

    out.push_str("## 주요 화면\n\n");
    out.push_str(
        "- [2D 학습 지도](index.html): 분야 · 2D 고정 열 · 조문/숫자 사슬 띠 · Lean 증명 보기\n",
    );
    out.push_str(
        "- [숫자 사슬 띠 전체](chains.html): 상위법 숫자 범위와 전국 지자체 조례 값 대조\n",
    );
    out.push_str("- [불일치 후보 목록](candidates.html): 원문 SHA-256 · 아는 방법 · 사람 확인 여부 분리 표기\n");
    out.push_str(
        "- [Lean 4.35 증명 현황](lean.html): 모듈별 정리 목록 및 항진 방지 음성 대조 결과\n",
    );
    out.push_str("- [빌드 증빙 매니페스트](data/build.json): 입력·출력 SHA-256 결정성 기록\n\n");

    out.push_str("## 분야별 학습 지도\n\n");
    for d in &data.domains {
        let chain_note = if d.slug == "local" {
            format!("위임 사슬 {}건 (전체 통합)", d.chain_count)
        } else {
            format!("위임 사슬 {}건", d.chain_count)
        };
        out.push_str(&format!(
            "- [{}](domains/{}/index.html): 법령 {}건 · {} · 불일치 후보 {}건(사람 확인 {}건) · Lean 정리 {}건\n",
            d.label,
            d.slug,
            d.statute_count,
            chain_note,
            d.candidate_count,
            d.human_checked_count,
            d.lean_theorem_count
        ));
    }

    out.push_str("\n## 국가자격 시험 범위 출처\n\n");
    for ex in &data.exams {
        let lim = if ex.limitations.is_empty() {
            String::new()
        } else {
            format!(" · 한정 있음: {}", ex.limitations[0])
        };
        out.push_str(&format!(
            "- {} ({}): 범위 단위 {}{}\n",
            ex.exam_name, ex.notice_title, ex.scope_unit, lim
        ));
    }

    if let Some(ex) = data
        .exams
        .iter()
        .find(|e| e.domain == "housing" && e.exam_name.contains("공인중개사"))
    {
        if let Some(item) = ex.items.iter().find(|it| it.label.contains("부동산공법")) {
            let ordered_laws = [
                "국토의 계획 및 이용에 관한 법률",
                "도시개발법",
                "도시 및 주거환경정비법",
                "주택법",
                "건축법",
                "농지법",
            ];
            if ordered_laws
                .iter()
                .all(|ln| item.law_names.iter().any(|x| x == ln))
            {
                let mut loaded = Vec::new();
                let mut stubs = Vec::new();
                for ln in ordered_laws {
                    if data.statutes.iter().any(|s| !s.is_stub && s.law_name == ln) {
                        loaded.push(ln);
                    } else {
                        stubs.push(ln);
                    }
                }
                let lim_text = item
                    .limitation
                    .as_deref()
                    .unwrap_or("부동산 중개에 관련되는 규정");
                out.push_str("\n### 공인중개사 2차 부동산공법 6개 시험 법률 구성 (한국산업인력공단 공고 제2026-117호 · 시행령 별표 1)\n\n");
                out.push_str(&format!("- 한정 있음: {lim_text}\n"));
                out.push_str(&format!(
                    "- 수록 완료 ({}법): {}\n",
                    loaded.len(),
                    loaded.join(", ")
                ));
                out.push_str(&format!(
                    "- 아직 싣지 않은 법령 ({}법): {} (본 저장소 미수록 · 출처: 한국산업인력공단 큐넷 공고 제2026-117호 https://www.q-net.or.kr/crf005.do?id=crf00503s01&gSite=L&jmCd=9630)\n",
                    stubs.len(),
                    stubs.join(", ")
                ));
            }
        }
    }

    out.push_str("\n## AI Agent Discovery API\n\n");
    out.push_str("- [Agent Manifest JSON](api/v1/manifest.json)\n");
    out.push_str("- [Unified Search Index JSON](api/v1/search-index.json)\n");
    out.push_str("- [5-Tier Delegation Graph JSON](api/v1/graph.json)\n");
    out.push_str("- [Lean & Candidate Audit JSON](api/v1/faults.json)\n");
    out.push_str("- [OpenAPI 3.1 Spec](openapi.json)\n");
    out.push_str("- [A2A Agent Card](.well-known/agent-card.json)\n");
    out.push_str("- [Full AI Agent Markdown Index](llms-full.txt)\n");
    out.push_str("- Sister Unified Atlas: https://rnlwpql0928-ui.github.io/kr-law-atlas/\n");

    out.push_str("\n## 라이선스 및 출처 원칙\n\n");
    out.push_str("- 코드 라이선스: MIT (`LICENSE-MIT`, https://opensource.org/license/mit)\n");
    out.push_str("- Lean 4 증명·데이터·문서 라이선스: CC0 1.0 Universal (`LICENSE-CC0-1.0`, https://creativecommons.org/publicdomain/zero/1.0/) · 대한민국 공개 법령 원문(저작권법 제7조) 기반, 제3자 저작 표준·수험서 원문 비수록\n");
    out.push_str("- 근거 분리 원칙: 모든 불일치 후보에 `human_checked`와 `model_reviewed`를 분리 표기하며, SHA-256 근거가 없는 개념 요약은 `study_summary`로 분리하여 원문 `quote`와 혼용하지 않는다.\n");

    out
}

fn render_index_html(data: &AtlasData) -> Result<String, PlateError> {
    let total_statutes = data.statutes.iter().filter(|s| !s.is_stub).count();
    let total_values: usize = data.chains.iter().map(|c| c.dots.len()).sum();
    let total_outside: usize = data.chains.iter().map(|c| c.outside_count).sum();
    let total_theorems: usize = data.lean_modules.iter().map(|m| m.theorems.len()).sum();
    let total_human: usize = data.candidates.iter().filter(|c| c.human_checked).count();
    let total_model: usize = data.candidates.iter().filter(|c| c.model_reviewed).count();
    let total_neg_pass: usize = data
        .verifications
        .iter()
        .map(|v| v.neg_controls_passed)
        .sum();
    let total_neg_all: usize = data
        .verifications
        .iter()
        .map(|v| v.neg_controls_total)
        .sum();

    let mut body = String::new();

    body.push_str(&format!(
        "<header class=\"page-head\">\n\
<span class=\"eyebrow\">전문 분야 8개 · Lean 4.35</span>\n\
<h1>{}</h1>\n\
<p class=\"lead\">{}</p>\n\
<nav class=\"atlas-jump\" aria-label=\"학습 바로가기\"><a href=\"#sec-domains\">분야별로 보기</a><a href=\"#study-filter\">시험 범위 선택</a><a href=\"#sec-map\">법령 관계 보기</a><a href=\"#inspector\">조문과 증명</a></nav>\n\
</header>\n",
        "법령 학습 지도",
        "법률에서 조례까지, 분야별로 기준이 어떻게 이어지는지 살펴보세요."
    ));
    body.push_str(&render_s1_delegation_map_svg(data));
    body.push_str(&render_domain_bars_svg(data)?);

    body.push_str(&format!(
        "<div class=\"summary-band\" aria-label=\"전체 집계 요약\">\n\
<section class=\"summary-group\" aria-labelledby=\"sum-scale\">\n\
<h2 class=\"summary-title\" id=\"sum-scale\">1. 법령·분야 규모</h2>\n\
<dl class=\"summary\">\n\
<div><dt>분야 수</dt><dd>{}</dd></div>\n\
<div><dt>수록 중앙 법령</dt><dd>{}</dd></div>\n\
<div><dt>시험·학습 범위</dt><dd>{}</dd></div>\n\
</dl>\n\
</section>\n\
<section class=\"summary-group\" aria-labelledby=\"sum-chains\">\n\
<h2 class=\"summary-title\" id=\"sum-chains\">2. 위임·숫자 사슬</h2>\n\
<dl class=\"summary\">\n\
<div><dt>조례 위임 사슬</dt><dd>{}</dd></div>\n\
<div><dt>L5 범위 경계</dt><dd>{}</dd></div>\n\
<div><dt>지자체 추출 수치</dt><dd>{}</dd></div>\n\
<div><dt>범위 밖 후보</dt><dd>{}</dd></div>\n\
</dl>\n\
</section>\n\
<section class=\"summary-group\" aria-labelledby=\"sum-verify\">\n\
<h2 class=\"summary-title\" id=\"sum-verify\">3. Lean·불일치 후보</h2>\n\
<dl class=\"summary\">\n\
<div><dt>Lean 정리</dt><dd>{}</dd></div>\n\
<div><dt>음성 대조 반박</dt><dd>{}/{}</dd></div>\n\
<div><dt>불일치 후보</dt><dd>{}</dd></div>\n\
<div><dt>사람·모델 확인</dt><dd>{} / {}</dd></div>\n\
</dl>\n\
</section>\n\
</div>\n",
        format_usize(data.domains.len()),
        format_usize(total_statutes),
        format_usize(data.exams.len()),
        format_usize(data.ordinance_groups.len()),
        format_usize(data.chains.len()),
        format_usize(total_values),
        format_usize(total_outside),
        format_usize(total_theorems),
        format_usize(total_neg_pass),
        format_usize(total_neg_all),
        format_usize(data.candidates.len()),
        format_usize(total_human),
        format_usize(total_model),
    ));

    body.push_str("<section class=\"controls-panel\" id=\"study-filter\" aria-label=\"분야 및 시험 범위 필터\">\n");
    body.push_str("<div class=\"control-row\">\n<span class=\"control-label\">분야</span>\n<div class=\"filter-group\" role=\"group\" aria-label=\"분야 필터\">\n");
    body.push_str("<button class=\"btn\" type=\"button\" data-filter-domain=\"all\" aria-pressed=\"true\">전체</button>\n");
    for d in &data.domains {
        body.push_str(&format!(
            "<button class=\"btn\" type=\"button\" data-filter-domain=\"{}\" aria-pressed=\"false\">{}</button>\n",
            escape_html(&d.slug),
            escape_html(&d.label)
        ));
    }
    body.push_str("</div>\n<span id=\"filter-status\" class=\"control-status muted\" data-active-domain=\"all\">전체 분야 표시 중</span>\n</div>\n");

    body.push_str("<div class=\"control-row\">\n<span class=\"control-label\">시험 범위</span>\n<div class=\"filter-group\" role=\"group\" aria-label=\"국가자격 시험 범위 필터\">\n");
    body.push_str("<button class=\"btn btn--exam\" type=\"button\" data-exam-id=\"none\" aria-pressed=\"true\">시험 범위 끄기</button>\n");
    for ex in &data.exams {
        let lim_joined = ex.limitations.join(" | ");
        body.push_str(&format!(
            "<button class=\"btn btn--exam\" type=\"button\" data-exam-id=\"{}\" data-exam-name=\"{}\" data-exam-unit=\"{}\" data-exam-notice=\"{}\" data-exam-url=\"{}\" data-exam-limits=\"{}\" aria-pressed=\"false\">◆ {}</button>\n",
            escape_html(&ex.exam_id),
            escape_html(&ex.exam_name),
            escape_html(&ex.scope_unit),
            escape_html(&ex.notice_title),
            escape_html(ex.notice_url.as_deref().unwrap_or("")),
            escape_html(&lim_joined),
            escape_html(&short_exam_label(&ex.exam_name)),
        ));
    }
    body.push_str("</div>\n</div>\n");

    body.push_str("<div id=\"exam-banner\" class=\"exam-banner\" data-active=\"false\" data-exam=\"none\" aria-live=\"polite\">\n<p>시험 범위 겹쳐 보기 꺼짐 · 위 시험 단추를 누르면 공고 원문 범위 법령에 테두리가 표시됩니다.</p>\n</div>\n");

    body.push_str("<details class=\"legend-details\">\n<summary>표시 범례 9종 · ◆ 시험 · ● 범위 안 · ▲ 후보 · ○ 미확인 · λ 증명</summary>\n<ul class=\"legend\" aria-label=\"표시 범례\">\n\
<li><span class=\"legend-box legend-box--exam\" aria-hidden=\"true\"></span>◆ 시험 범위 법령 (공고 단위 준수)</li>\n\
<li><span class=\"legend-box legend-box--range\" aria-hidden=\"true\"></span>상위 법령 숫자 범위 [a, b]</li>\n\
<li><span class=\"legend-dot legend-dot--in\" aria-hidden=\"true\"></span>● 범위 안 (Lean 커널 확인)</li>\n\
<li><span class=\"badge badge--review\">▲ 범위 밖 후보</span> 불일치 후보</li>\n\
<li><span class=\"legend-dot legend-dot--unverified\" aria-hidden=\"true\"></span>○ 미확인·검토 대기 (비교 보류)</li>\n\
<li><span class=\"badge badge--lean\">λ 증명</span> Lean 4.35 커널</li>\n\
<li><span class=\"badge badge--machine\">기계</span> 기계 검사</li>\n\
<li><span class=\"badge badge--read\">읽기</span> 모델 읽기</li>\n\
<li><span class=\"badge badge--human-no\">사람 미확인</span> 원문 직접 확인 0건</li>\n\
</ul>\n</details>\n");
    body.push_str("</section>\n");

    body.push_str("<section class=\"section-block\" aria-labelledby=\"sec-domains\">\n");
    body.push_str("<div class=\"section-head\"><h2 id=\"sec-domains\">1층 · 분야별 학습 지도</h2><span class=\"muted\">분야 → 법령 묶음 → 조문·숫자 사슬 → Lean 증명</span></div>\n");
    body.push_str("<div class=\"domain-grid\">\n");
    for d in &data.domains {
        let exams_text = if d.exam_names.is_empty() {
            "전 분야 공통 자치법규 위임 사슬".to_string()
        } else {
            d.exam_names
                .iter()
                .map(|e| short_exam_label(e))
                .collect::<Vec<_>>()
                .join(" · ")
        };
        body.push_str(&format!(
            "<article class=\"domain-card\">\n\
<div class=\"domain-card-head\"><h3><a href=\"domains/{slug}/index.html\">{label}</a></h3><span class=\"badge badge--tier\">{slug}</span></div>\n\
<p class=\"muted\">{desc}</p>\n\
<dl class=\"domain-card-stats\">\n\
<div><dt>법령</dt><dd>{statutes}</dd></div>\n\
<div><dt>위임 사슬</dt><dd>{chains}</dd></div>\n\
<div><dt>불일치 후보</dt><dd>{cands} (사람 확인 {human})</dd></div>\n\
<div><dt>Lean 정리</dt><dd>{theorems}</dd></div>\n\
</dl>\n\
<p class=\"domain-card-exams\">연결 시험: {exams}</p>\n\
</article>\n",
            slug = escape_html(&d.slug),
            label = escape_html(&d.label),
            desc = escape_html(&d.description),
            statutes = format_usize(d.statute_count),
            chains = format_usize(d.chain_count),
            cands = format_usize(d.candidate_count),
            human = format_usize(d.human_checked_count),
            theorems = format_usize(d.lean_theorem_count),
            exams = escape_html(&exams_text),
        ));
    }
    body.push_str("</div>\n</section>\n");

    body.push_str("<section class=\"section-block\" aria-labelledby=\"sec-map\">\n");
    body.push_str("<div class=\"section-head\"><h2 id=\"sec-map\">2층 · 법령 묶음 2D 고정 열 지도</h2><span class=\"muted\">헌법 | 법률 | 대통령령 | 총리령·부령 | 행정규칙 | 자치법규 · 열당 최대 24정류장</span></div>\n");
    body.push_str(&render_2d_map(data, None, ""));
    body.push_str("</section>\n");

    body.push_str(&render_inspector_section(data, None));

    body.push_str("<section class=\"section-block\" aria-labelledby=\"sec-cands-preview\">\n");
    body.push_str("<div class=\"section-head\"><h2 id=\"sec-cands-preview\">대표 불일치 후보 (출처·검증 수준 분리 표기)</h2><a href=\"candidates.html\">전체 불일치 후보 보기</a></div>\n");
    body.push_str("<div class=\"cand-list\">\n");
    for c in select_featured_candidates(data, 8) {
        body.push_str(&render_candidate_card(c));
    }
    body.push_str("</div>\n</section>\n");

    Ok(render_page(
        &PageShell {
            title: SITE_NAME,
            description: SITE_DESC,
            page_kind: "map",
            active_nav: "map",
            rel_prefix: "",
            body_html: &body,
        },
        data,
    ))
}

fn render_2d_map(data: &AtlasData, filter_domain: Option<&str>, rel_prefix: &str) -> String {
    let mut out = String::new();
    out.push_str("<div class=\"map\" role=\"region\" aria-label=\"2D 법령 위계 지도\">\n");

    out.push_str("<section class=\"col col--empty\" data-col=\"constitution\" aria-labelledby=\"col-head-constitution\">\n<h3 class=\"col-head\" id=\"col-head-constitution\">헌법</h3>\n<p class=\"col-empty-note\">자료 없음</p>\n</section>\n");

    let central_cols = [
        ("act", "법률"),
        ("decree", "대통령령"),
        ("rule", "총리령·부령"),
        ("admrule", "행정규칙"),
    ];

    for (col_key, col_title) in central_cols {
        let mut cards: Vec<&StatuteCard> = data
            .statutes
            .iter()
            .filter(|s| s.col == col_key)
            .filter(|s| filter_domain.is_none_or(|d| s.domain == d))
            .collect();
        cards.sort_by(|a, b| {
            b.chain_ids
                .len()
                .cmp(&a.chain_ids.len())
                .then_with(|| b.lean_modules.len().cmp(&a.lean_modules.len()))
                .then_with(|| b.candidate_count.cmp(&a.candidate_count))
                .then_with(|| a.law_name.cmp(&b.law_name))
        });

        if cards.is_empty() {
            out.push_str(&format!(
                "<section class=\"col col--empty\" data-col=\"{col_key}\" aria-labelledby=\"col-head-{col_key}\">\n\
<h3 class=\"col-head\" id=\"col-head-{col_key}\">{col_title}</h3>\n\
<p class=\"col-empty-note\">자료 없음</p>\n\
</section>\n"
            ));
            continue;
        }

        let total = cards.len();
        let cap = if total > MAX_STOPS_PER_COL {
            MAX_STOPS_PER_COL - 1
        } else {
            total
        };

        out.push_str(&format!(
            "<section class=\"col\" data-col=\"{col_key}\" aria-labelledby=\"col-head-{col_key}\">\n\
<h3 class=\"col-head\" id=\"col-head-{col_key}\"><span>{col_title}</span><span class=\"col-count\">{}건</span></h3>\n",
            format_usize(total)
        ));

        // Every card starts closed: the column reads as a ledger of laws, and
        // article stops open on demand (Round 2 · subtract before adding).
        for card in cards.iter().take(cap) {
            out.push_str(&render_statute_card(card, data));
        }

        if total > cap {
            let extra = total - cap;
            out.push_str(&format!(
                "<p class=\"col-more-note\">외 {}곳 · <a href=\"{rel_prefix}lean.html\">목록에서 보기</a></p>\n",
                format_usize(extra)
            ));
        }
        out.push_str("</section>\n");
    }

    let mut ord_groups: Vec<_> = data
        .ordinance_groups
        .iter()
        .filter(|g| filter_domain.is_none_or(|d| d == "local" || g.domain == d))
        .collect();
    ord_groups.sort_by(|a, b| {
        b.region_codes
            .len()
            .cmp(&a.region_codes.len())
            .then_with(|| b.linked_count.cmp(&a.linked_count))
            .then_with(|| a.chain_id.cmp(&b.chain_id))
    });

    if ord_groups.is_empty() {
        out.push_str("<section class=\"col col--empty\" data-col=\"ordin\" aria-labelledby=\"col-head-ordin\">\n<h3 class=\"col-head\" id=\"col-head-ordin\">자치법규</h3>\n<p class=\"col-empty-note\">자료 없음</p>\n</section>\n");
    } else {
        let mut parent_regions: BTreeMap<String, String> = BTreeMap::new();
        for u in data.lg_codes.values() {
            if u.status == "현행" && !u.parent_code.is_empty() {
                parent_regions.insert(u.parent_code.clone(), u.parent_name.clone());
            }
        }
        out.push_str(&format!(
            "<section class=\"col\" data-col=\"ordin\" aria-labelledby=\"col-head-ordin\">\n\
<h3 class=\"col-head\" id=\"col-head-ordin\"><span>자치법규</span><span class=\"col-count\">사슬 {}건</span></h3>\n",
            format_usize(ord_groups.len())
        ));
        out.push_str("<label class=\"muted\" for=\"region-select\">광역 단위 지자체 구분 (spec/lg_codes.csv 248곳)</label>\n");
        out.push_str("<select id=\"region-select\" class=\"region-select\">\n<option value=\"all\">전체 광역·기초 자치단체</option>\n");
        for (code, name) in &parent_regions {
            out.push_str(&format!(
                "<option value=\"{}\">{} ({})</option>\n",
                escape_html(code),
                escape_html(name),
                escape_html(code)
            ));
        }
        out.push_str("</select>\n");

        let cap = if ord_groups.len() > MAX_STOPS_PER_COL {
            MAX_STOPS_PER_COL - 1
        } else {
            ord_groups.len()
        };
        for g in ord_groups.iter().take(cap) {
            let range_badge = if !g.range_text.is_empty() {
                format!(
                    "<span class=\"badge badge--range\">{}</span>",
                    escape_html(&truncate_chars(&g.range_text, 28))
                )
            } else {
                "<span class=\"badge badge--tier\">위임 사항</span>".to_string()
            };
            let regions_csv = g.region_codes.iter().cloned().collect::<Vec<_>>().join(",");
            let region_stat = if g.region_codes.is_empty() {
                String::new()
            } else {
                format!(
                    "<div><dt>추출 시·도</dt><dd>{}곳</dd></div>\n",
                    g.region_codes.len()
                )
            };
            out.push_str(&format!(
                "<article class=\"card card--stub\" data-domain=\"{}\" data-ordin-regions=\"{}\">\n\
<div class=\"card-top\"><span class=\"card-name\">{} 위임</span></div>\n\
<div class=\"card-badges\">{}</div>\n\
<dl class=\"card-facts\">\n\
<div><dt>연계 조례</dt><dd>{}건</dd></div>\n\
<div><dt>추정 지자체</dt><dd>{}곳</dd></div>\n\
{region_stat}\
</dl>\n\
<p class=\"muted\">{}</p>\n\
<div class=\"stop-list\">\n\
<button class=\"stop-btn\" type=\"button\" data-select-node=\"{}\" data-has-chain=\"true\">조문·사슬 보기</button>\n\
</div>\n\
</article>\n",
                escape_html(&g.domain),
                escape_html(&regions_csv),
                escape_html(&g.upper_label),
                range_badge,
                format_usize(g.linked_count as usize),
                format_usize(g.linked_lg_estimate as usize),
                escape_html(&truncate_chars(&g.wording, 84)),
                escape_html(&g.upper_node_id),
            ));
        }
        if ord_groups.len() > cap {
            out.push_str(&format!(
                "<p class=\"col-more-note\">외 {}개 위임 사슬 · <a href=\"{rel_prefix}chains.html\">숫자 사슬 띠 전체 보기</a></p>\n",
                format_usize(ord_groups.len() - cap)
            ));
        }
        out.push_str("</section>\n");
    }

    let outside_cards: Vec<&StatuteCard> = data
        .statutes
        .iter()
        .filter(|s| s.col == "outside")
        .filter(|s| filter_domain.is_none_or(|d| s.domain == d))
        .collect();
    if !outside_cards.is_empty() {
        out.push_str(&format!(
            "<section class=\"col col--outside\" data-col=\"outside\" aria-labelledby=\"col-head-outside\">\n\
<h3 class=\"col-head\" id=\"col-head-outside\"><span>아직 싣지 않은 법령</span><span class=\"col-count\">{}건</span></h3>\n",
            format_usize(outside_cards.len())
        ));
        let cap = if outside_cards.len() > MAX_STOPS_PER_COL {
            MAX_STOPS_PER_COL - 1
        } else {
            outside_cards.len()
        };
        for c in outside_cards.iter().take(cap) {
            let exams_csv = c.exam_ids.iter().cloned().collect::<Vec<_>>().join(",");
            let lim_html = c
                .stub_limitation
                .as_ref()
                .map(|l| {
                    let clean = l
                        .trim()
                        .trim_start_matches("한정 있음:")
                        .trim_start_matches("한정 있음 :")
                        .trim();
                    format!(
                        "<p class=\"stub-limit\"><span class=\"stub-limit-key\">한정 있음:</span> {}</p>\n",
                        escape_html(&truncate_chars(clean, 48))
                    )
                })
                .unwrap_or_default();
            let src_html = match (&c.stub_notice_label, &c.stub_notice_url) {
                (Some(lbl), Some(url)) => format!(
                    "<a class=\"stub-link\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">출처: {}</a>",
                    escape_html(url),
                    escape_html(&truncate_chars(lbl, 42))
                ),
                (Some(lbl), None) => format!(
                    "<span class=\"muted\">출처: {}</span>",
                    escape_html(&truncate_chars(lbl, 42))
                ),
                _ => String::new(),
            };
            out.push_str(&format!(
                "<div class=\"card card--stub\" data-domain=\"{}\" data-exams=\"{}\">\n\
<span class=\"card-name\">{}</span>\n\
<div class=\"card-badges\"><span class=\"badge badge--stub\">아직 싣지 않은 법령</span></div>\n\
{lim_html}{src_html}\n\
</div>\n",
                escape_html(&c.domain),
                escape_html(&exams_csv),
                escape_html(&c.law_name)
            ));
        }
        if outside_cards.len() > cap {
            out.push_str(&format!(
                "<p class=\"col-more-note\">외 {}곳</p>\n",
                format_usize(outside_cards.len() - cap)
            ));
        }
        out.push_str("</section>\n");
    }

    out.push_str("</div>\n");
    out
}

fn render_statute_card(card: &StatuteCard, data: &AtlasData) -> String {
    let exams_csv = card.exam_ids.iter().cloned().collect::<Vec<_>>().join(",");
    if card.is_stub {
        return format!(
            "<article class=\"card card--stub\" data-domain=\"{}\" data-exams=\"{}\" data-doc-id=\"{}\">\n\
<span class=\"card-name\">{}</span>\n\
<span class=\"badge badge--stub\">{}</span>\n\
<p class=\"muted\">{}</p>\n\
</article>\n",
            escape_html(&card.domain),
            escape_html(&exams_csv),
            escape_html(&card.doc_id),
            escape_html(&card.law_name),
            escape_html(&card.kind_label),
            escape_html(card.stub_note.as_deref().unwrap_or("")),
        );
    }

    let mut badges = format!(
        "<span class=\"badge badge--tier\">{}</span>",
        escape_html(&card.kind_label)
    );
    if !card.lean_modules.is_empty() {
        badges.push_str(&format!(
            "<span class=\"badge badge--lean\">λ {}</span>",
            card.lean_modules.len()
        ));
    }
    if card.candidate_count > 0 {
        badges.push_str(&format!(
            "<span class=\"badge badge--review\">▲ {}</span>",
            card.candidate_count
        ));
    }
    if !card.exam_ids.is_empty() {
        badges.push_str("<span class=\"badge badge--exam\">◆ 시험</span>");
    }

    let mut stops_html = String::new();
    for sid in card.article_stops.iter().take(8) {
        if let Some(art) = data.articles.get(sid) {
            let has_lean = !art.lean_modules.is_empty();
            let has_chain = !art.chain_ids.is_empty();
            let prefix = if has_lean { "λ " } else { "" };
            stops_html.push_str(&format!(
                "<button class=\"stop-btn\" type=\"button\" data-select-node=\"{}\" data-lean=\"{}\" data-has-chain=\"{}\">{}{}</button>\n",
                escape_html(&art.id),
                has_lean,
                has_chain,
                prefix,
                escape_html(&truncate_chars(&art.article_label, 20)),
            ));
        }
    }

    let mut byeol_html = String::new();
    for bl in card.byeolpyo_labels.iter().take(4) {
        byeol_html.push_str(&format!(
            "<div class=\"byeol-sub\">별표 결정표: {}</div>\n",
            escape_html(bl)
        ));
    }

    format!(
        "<details class=\"card\" data-domain=\"{}\" data-exams=\"{}\" data-doc-id=\"{}\">\n\
<summary class=\"card-sum\">\n\
<div class=\"card-top\"><span class=\"card-name\">{}</span></div>\n\
<div class=\"card-badges\">{badges}</div>\n\
<dl class=\"card-facts\">\n\
<div><dt>시행</dt><dd>{}</dd></div>\n\
<div><dt>조</dt><dd>{}</dd></div>\n\
<div><dt>별표</dt><dd>{}</dd></div>\n\
<div><dt>사슬</dt><dd>{}</dd></div>\n\
</dl>\n\
</summary>\n\
<div class=\"card-body\">\n\
<p class=\"mono-wrap muted\">{}</p>\n\
{byeol_html}\
<div class=\"stop-list\">{stops_html}</div>\n\
</div>\n\
</details>\n",
        escape_html(&card.domain),
        escape_html(&exams_csv),
        escape_html(&card.doc_id),
        escape_html(&card.law_name),
        escape_html(&format_ef_yd(&card.ef_yd)),
        card.articles_count
            .map(|n| format_usize(n as usize))
            .unwrap_or_else(|| "-".to_string()),
        card.byeolpyo_count
            .map(|n| format_usize(n as usize))
            .unwrap_or_else(|| "-".to_string()),
        format_usize(card.chain_ids.len()),
        escape_html(&card.doc_id),
    )
}

fn render_inspector_section(data: &AtlasData, filter_domain: Option<&str>) -> String {
    let domain_chain = data.chains.iter().find(|c| {
        filter_domain.is_none_or(|d| d == "local" || c.domain == d) && !c.dots.is_empty()
    });
    let featured_chain = domain_chain.or_else(|| data.chains.first());

    let featured_article = domain_chain
        .and_then(|c| data.articles.get(&c.upper_node_id))
        .or_else(|| {
            data.articles
                .values()
                .find(|a| filter_domain.is_none_or(|d| a.domain == d) && !a.quote.is_empty())
        })
        .or_else(|| {
            data.articles
                .values()
                .find(|a| filter_domain.is_none_or(|d| a.domain == d))
        })
        .or_else(|| data.articles.values().next());

    let Some(art) = featured_article else {
        return String::new();
    };

    let mut out = String::new();
    out.push_str(&format!(
        "<section id=\"inspector\" class=\"inspector\" data-selected-node=\"{}\" data-active-pane=\"article\" aria-labelledby=\"insp-heading\">\n\
<div class=\"inspector-head\">\n\
<div><h2 id=\"insp-heading\">3층 · 조문 &amp; 숫자 사슬 띠 · 4층 · Lean 증명 보기</h2>\n\
<p id=\"insp-title\" class=\"muted\">{} {}</p></div>\n\
<div class=\"inspector-tabs\" role=\"tablist\" aria-label=\"상세 보기 전환\">\n\
<button class=\"tab-btn\" type=\"button\" role=\"tab\" data-pane-tab=\"article\" aria-selected=\"true\">3층 · 조문·숫자 사슬 띠</button>\n\
<button class=\"tab-btn\" type=\"button\" role=\"tab\" data-pane-tab=\"lean\" aria-selected=\"false\">4층 · Lean 증명 보기</button>\n\
</div>\n\
</div>\n\
<div class=\"inspector-grid\">\n",
        escape_html(&art.id),
        escape_html(&art.law_name),
        escape_html(&art.article_label),
    ));

    out.push_str("<div class=\"pane\" data-pane=\"article\" data-focused=\"true\">\n");
    out.push_str("<h3 class=\"pane-title\"><span>조문 원문 · 위임 연결</span></h3>\n");
    out.push_str("<div id=\"insp-meta\" class=\"cand-head\">\n");
    out.push_str(&format!(
        "<span class=\"badge\">{}</span>",
        escape_html(&art.id)
    ));
    if !art.ef_yd.is_empty() {
        out.push_str(&format!(
            "<span class=\"badge badge--tier\">시행 {}</span>",
            escape_html(&format_ef_yd(&art.ef_yd))
        ));
    }
    if !art.source_sha256.is_empty() {
        out.push_str(&format!(
            "<span class=\"badge\">SHA-256 {}…</span>",
            escape_html(take_char_prefix(&art.source_sha256, 12))
        ));
    }
    if let Some(ref u) = art.law_url {
        out.push_str(&format!(
            "<a class=\"badge\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">국가법령정보센터 원문</a>",
            escape_html(u)
        ));
    }
    out.push_str("</div>\n");

    if !art.quote.is_empty() && !art.source_sha256.is_empty() {
        out.push_str(&format!(
            "<blockquote id=\"insp-quote\" class=\"quote\">{}<cite class=\"mono-wrap\">근거 ID: {} · 원문 SHA-256: {}</cite></blockquote>\n",
            escape_html(&art.quote),
            escape_html(&art.id),
            escape_html(&art.source_sha256),
        ));
    } else {
        let summary_txt = art
            .study_summary
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("조문 원문 발췌 미수록 · 국가법령정보센터 원문 링크에서 확인합니다.");
        out.push_str(&format!(
            "<div id=\"insp-quote\" class=\"quote quote--summary\"><span class=\"badge badge--stub\">학습 개념 요약 · 원문 아님</span><p>{}</p><cite class=\"mono-wrap\">근거 ID: {} · 원문 SHA-256 미수록</cite></div>\n",
            escape_html(summary_txt),
            escape_html(&art.id),
        ));
    }

    out.push_str("<ul id=\"insp-links\" class=\"inline-list\">\n");
    if art.delegation_links.is_empty() {
        out.push_str(
            "<li class=\"muted\">연결된 위임 사슬은 아래 숫자 사슬 띠에서 확인합니다.</li>\n",
        );
    } else {
        for lk in &art.delegation_links {
            out.push_str(&format!(
                "<li><span class=\"badge badge--range\">{}</span> {}</li>\n",
                escape_html(&lk.kind),
                escape_html(&lk.target_label)
            ));
        }
    }
    out.push_str("</ul>\n");

    if let Some(ch) = featured_chain {
        out.push_str(&render_numeric_strip_widget(ch, data, true));
    }
    out.push_str("</div>\n");

    out.push_str("<div class=\"pane\" data-pane=\"lean\" data-focused=\"false\">\n");
    out.push_str(&format!(
        "<h3 class=\"pane-title\"><span>4층 · Lean 4 증명 보기</span><span class=\"badge badge--lean\">{}</span></h3>\n",
        escape_html(&data.lean_toolchain)
    ));
    out.push_str("<div id=\"insp-lean-body\" class=\"section-block\">\n");
    let mods_to_show: Vec<&String> = art.lean_modules.iter().take(3).collect();
    if mods_to_show.is_empty() {
        if let Some(m) = data.lean_modules.iter().find(|m| !m.theorems.is_empty()) {
            out.push_str(&render_lean_module_summary(m, data));
        }
    } else {
        for mn in mods_to_show {
            if let Some(m) = data.lean_modules.iter().find(|x| &x.module_name == mn) {
                out.push_str(&render_lean_module_summary(m, data));
            } else {
                out.push_str(&format!(
                    "<div class=\"compare-col\"><div class=\"cand-head\"><span class=\"badge badge--lean\">λ 증명</span><code>{}</code></div></div>\n",
                    escape_html(mn)
                ));
            }
        }
    }
    out.push_str("</div>\n");

    if let Some(v) = data
        .verifications
        .iter()
        .find(|v| filter_domain.is_none_or(|d| v.domain == d))
        .or_else(|| data.verifications.first())
    {
        out.push_str(&format!(
            "<div class=\"compare-col\">\n\
<div class=\"cand-head\"><strong>항진 방지 음성 대조 (Negative Controls)</strong><span class=\"badge badge--lean\">{} / {} 반박 통과</span></div>\n\
<p class=\"muted\">{}</p>\n\
<p class=\"mono-wrap muted\">#print axioms 표준 공리만 사용: {} · 이중 빌드 일치: {} · .olean SHA-256: {}</p>\n\
</div>\n",
            v.neg_controls_passed,
            v.neg_controls_total,
            escape_html(&v.antecedent_summary),
            v.axioms_standard_only,
            v.double_build_match,
            escape_html(&v.olean_sha256),
        ));
    }

    out.push_str("</div>\n</div>\n</section>\n");
    out
}

fn render_lean_module_summary(m: &crate::model::LeanModuleInfo, data: &AtlasData) -> String {
    let preview = m
        .theorems
        .iter()
        .take(10)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "<div class=\"compare-col\">\n\
<div class=\"cand-head\"><span class=\"badge badge--lean\">λ 증명</span><code>{}</code><span class=\"badge\">{}</span></div>\n\
<p class=\"muted\">파일: {} · 정리 {}건 · 금지 토큰 {}건 (Mathlib 미사용)</p>\n\
<pre class=\"code-block\">{}</pre>\n\
</div>\n",
        escape_html(&m.module_name),
        escape_html(&data.lean_toolchain),
        escape_html(&m.rel_path),
        m.theorems.len(),
        m.forbidden_hits,
        escape_html(&preview),
    )
}

fn render_numeric_strip_widget(ch: &NumericChain, data: &AtlasData, with_selector: bool) -> String {
    let bound_label = ch.op.label(&ch.unit);
    let (lo_r, hi_r) = ch.op.interval();
    let lo_f = lo_r.as_f64();
    let hi_f = hi_r.as_f64();
    let span = (hi_f - lo_f).abs().max(1e-9);
    let scale_min = (lo_f - span * 0.2).max(0.0);
    let scale_max = hi_f + span * 0.2;
    let total_span = (scale_max - scale_min).max(1e-9);

    let bound_left_pct = (((lo_f - scale_min) / total_span) * 100.0).clamp(0.0, 100.0);
    let bound_right_pct = (((hi_f - scale_min) / total_span) * 100.0).clamp(0.0, 100.0);
    let bound_width_pct = (bound_right_pct - bound_left_pct).max(4.0);

    let mut selector_html = String::new();
    if with_selector {
        let total_dots: usize = data.chains.iter().map(|c| c.dots.len()).sum();
        selector_html.push_str(&format!(
            "<label class=\"muted\" for=\"chain-select\">숫자 사슬 선택 ({}개 경계 · {}개 조례 수치)</label>\n<select id=\"chain-select\" class=\"region-select\">\n",
            format_usize(data.chains.len()),
            format_usize(total_dots),
        ));
        for item in &data.chains {
            let sel = if item.chain_id == ch.chain_id {
                " selected"
            } else {
                ""
            };
            selector_html.push_str(&format!(
                "<option value=\"{}\"{}>{} · {} ({}건)</option>\n",
                escape_html(&item.chain_id),
                sel,
                escape_html(&item.upper_law_name),
                escape_html(&item.key_label),
                item.dots.len()
            ));
        }
        selector_html.push_str("</select>\n");
    }

    let mut markers_html = String::new();
    let mut dots_html = String::new();
    let lane_tops = [28.0_f64, 50.0, 72.0];
    let visible_dots = select_strip_dots(&ch.dots, 24);
    let dots_total = ch.dots.len();
    let dots_shown = visible_dots.len();
    for (idx, d) in visible_dots.iter().enumerate() {
        let pct = (((d.value.as_f64() - scale_min) / total_span) * 100.0).clamp(2.0, 98.0);
        let top_pct = lane_tops[idx % lane_tops.len()];
        let cls = if d.in_range {
            "dot-btn dot-btn--in"
        } else {
            "dot-btn dot-btn--out"
        };
        let mcls = if d.in_range {
            "strip-marker strip-marker--in"
        } else {
            "strip-marker strip-marker--out"
        };
        let glyph = if d.in_range { "●" } else { "▲" };
        let val_lbl = d.value.format_with_unit(&d.unit);
        markers_html.push_str(&format!(
            "<span class=\"{mcls}\" style=\"left:{pct:.1}%;top:{top_pct:.0}%\" aria-hidden=\"true\">{glyph}</span>"
        ));
        dots_html.push_str(&format!(
            "<button class=\"{cls}\" type=\"button\" aria-pressed=\"{}\" aria-label=\"{} {} {}\" title=\"{} · {}\" data-dot-lg=\"{}\" data-dot-val=\"{}\" data-dot-in=\"{}\" data-dot-quote=\"{}\" data-dot-site=\"{}\" data-dot-sha=\"{}\" data-dot-url=\"{}\">{glyph} {} · {}</button>",
            idx == 0,
            escape_html(&d.lg_name),
            escape_html(&val_lbl),
            if d.in_range { "범위 안" } else { "범위 밖 후보" },
            escape_html(&d.lg_name),
            escape_html(&val_lbl),
            escape_html(&d.lg_name),
            escape_html(&val_lbl),
            d.in_range,
            escape_html(&d.quote),
            escape_html(&d.site),
            escape_html(&d.quote_sha256),
            escape_html(d.law_url.as_deref().unwrap_or("")),
            escape_html(&d.lg_name),
            escape_html(&val_lbl),
        ));
    }

    if !data.unverified_dots.is_empty() && with_selector {
        markers_html.push_str(
            "<span class=\"strip-marker strip-marker--unverified\" style=\"left:96%;top:50%\" aria-hidden=\"true\">○</span>",
        );
        dots_html.push_str(&format!(
            "<span class=\"badge badge--unverified\" title=\"미확인·비교 보류 {}건 (values_v3_1216/review.jsonl)\">○ 미확인 {}건</span>",
            data.unverified_dots.len(),
            data.unverified_dots.len()
        ));
    }

    let first_dot_html = if let Some(d) = visible_dots.first().copied() {
        let val_lbl = d.value.format_with_unit(&d.unit);
        let url_html = d
            .law_url
            .as_ref()
            .map(|u| {
                format!(
                    "<a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">국가법령정보센터 자치법규 원문</a>",
                    escape_html(u)
                )
            })
            .unwrap_or_default();
        format!(
            "<div class=\"cand-head\"><strong>{} · {}</strong><span class=\"badge {}\">{}</span><span class=\"badge badge--human-no\">사람 미확인</span></div>\n\
<blockquote class=\"quote\">{}<cite class=\"mono-wrap\">조례 ID: {} · quote SHA-256: {}</cite></blockquote>\n\
{url_html}",
            escape_html(&d.lg_name),
            escape_html(&val_lbl),
            if d.in_range {
                "badge--range"
            } else {
                "badge--review"
            },
            if d.in_range {
                "● 범위 안"
            } else {
                "▲ 범위 밖 후보"
            },
            escape_html(&d.quote),
            escape_html(&d.site),
            escape_html(&d.quote_sha256),
        )
    } else {
        "<p class=\"muted\">추출된 조례 값이 아직 없거나 미검사 상태입니다.</p>".to_string()
    };

    let cap_note = if dots_shown < dots_total {
        format!(
            " · 표시 {} / 전체 {}건 · 범위 밖 우선",
            format_usize(dots_shown),
            format_usize(dots_total)
        )
    } else {
        String::new()
    };

    format!(
        "<div id=\"{box_id}\" class=\"strip-box\" data-chain-id=\"{cid}\" data-dots-total=\"{dots_total}\" data-dots-shown=\"{dots_shown}\">\n\
{selector_html}\
<div class=\"strip-head\">\n\
<strong id=\"{title_id}\">{law} · {key} ({cid})</strong>\n\
<span id=\"{bound_id}\" class=\"badge badge--range\">상위 범위 {bound}</span>\n\
</div>\n\
<p id=\"{stats_id}\" class=\"muted\">범위 안 {inside}건 · 범위 밖 후보 {outside}건 · 미확인 회색 보류 {unv}건{cap_note}{lean_note}</p>\n\
<div class=\"strip-track-wrap\">\n\
<div class=\"strip-track\">\n\
<div class=\"strip-bound\" style=\"left:{bl:.1}%;width:{bw:.1}%\"></div>\n\
<div id=\"{markers_id}\" class=\"strip-markers\">{markers_html}</div>\n\
</div>\n\
<div class=\"strip-scale\"><span>하한 {lo_lbl}</span><span>상위 허용 구간 {bound}</span><span>상한 {hi_lbl}</span></div>\n\
<div id=\"{dots_id}\" class=\"strip-dots dot-pills\" role=\"group\" aria-label=\"자치단체 수치 점 선택\">{dots_html}</div>\n\
</div>\n\
<div class=\"dot-compare\">\n\
<div id=\"{uq_id}\" class=\"compare-col\">\n\
<strong>상위 법령 ({upper_node})</strong>\n\
<blockquote class=\"quote\">{quote}<cite class=\"mono-wrap\">SHA-256: {sha}</cite></blockquote>\n\
</div>\n\
<div id=\"{oq_id}\" class=\"compare-col\" data-dot-detail=\"true\">\n\
{first_dot_html}\n\
</div>\n\
</div>\n\
</div>\n",
        box_id = if with_selector {
            "numeric-strip".to_string()
        } else {
            format!("strip-{}", escape_html(&ch.chain_id))
        },
        title_id = if with_selector {
            "strip-title".to_string()
        } else {
            format!("strip-title-{}", escape_html(&ch.chain_id))
        },
        bound_id = if with_selector {
            "strip-bound-label".to_string()
        } else {
            format!("strip-bound-{}", escape_html(&ch.chain_id))
        },
        stats_id = if with_selector {
            "strip-stats".to_string()
        } else {
            format!("strip-stats-{}", escape_html(&ch.chain_id))
        },
        dots_id = if with_selector {
            "strip-dots".to_string()
        } else {
            format!("strip-dots-{}", escape_html(&ch.chain_id))
        },
        markers_id = if with_selector {
            "strip-markers".to_string()
        } else {
            format!("strip-markers-{}", escape_html(&ch.chain_id))
        },
        uq_id = if with_selector {
            "strip-upper-quote".to_string()
        } else {
            format!("strip-uq-{}", escape_html(&ch.chain_id))
        },
        oq_id = if with_selector {
            "strip-ordin-quote".to_string()
        } else {
            format!("strip-oq-{}", escape_html(&ch.chain_id))
        },
        cid = escape_html(&ch.chain_id),
        law = escape_html(&ch.upper_law_name),
        key = escape_html(&ch.key_label),
        bound = escape_html(&bound_label),
        inside = format_usize(ch.inside_count),
        outside = format_usize(ch.outside_count),
        unv = format_usize(data.unverified_dots.len()),
        lean_note = ch
            .lean_module
            .as_ref()
            .map(|m| format!(" · Lean: {}", escape_html(m)))
            .unwrap_or_default(),
        bl = bound_left_pct,
        bw = bound_width_pct,
        lo_lbl = escape_html(&lo_r.format_with_unit(&ch.unit)),
        hi_lbl = escape_html(&hi_r.format_with_unit(&ch.unit)),
        upper_node = escape_html(&ch.upper_node_id),
        quote = escape_html(&ch.quote),
        sha = escape_html(&ch.source_sha256),
    )
}

fn render_candidate_card(c: &CandidateRecord) -> String {
    let human_badge = if c.human_checked {
        format!(
            "<span class=\"badge badge--human-yes\">사람 확인 {}건 (human_checked: true)</span>",
            c.human_checked_count
        )
    } else {
        "<span class=\"badge badge--human-no\">사람 미확인 (human_checked: false)</span>"
            .to_string()
    };
    let model_badge = if c.model_reviewed {
        let extra = c
            .sample30_verdict
            .as_ref()
            .map(|v| format!(" · {v}"))
            .unwrap_or_default();
        format!(
            "<span class=\"badge badge--model\">모델 표본 검수 (model_reviewed: true{})</span>",
            escape_html(&extra)
        )
    } else {
        "<span class=\"badge badge--stub\">모델 표본 미포함 (model_reviewed: false)</span>"
            .to_string()
    };
    let lean_html = if c.lean_refs.is_empty() {
        String::new()
    } else {
        format!(
            "<span class=\"badge badge--lean\">Lean: {}</span>",
            escape_html(&c.lean_refs.join(", "))
        )
    };
    let secondary_html = c
        .secondary_quote
        .as_ref()
        .map(|sq| {
            let tsha = c
                .target_sha256
                .as_ref()
                .map(|s| format!(" · 대상 SHA-256: {s}"))
                .unwrap_or_default();
            format!(
                "<blockquote class=\"quote quote--review\">{}<cite class=\"mono-wrap\">대상: {}{}</cite></blockquote>\n",
                escape_html(sq),
                escape_html(c.target_node_id.as_deref().unwrap_or("")),
                escape_html(&tsha),
            )
        })
        .unwrap_or_default();

    format!(
        "<article class=\"cand-card\" data-domain=\"{}\" data-method=\"{}\" data-human-checked=\"{}\" data-model-reviewed=\"{}\">\n\
<header class=\"cand-head\">\n\
<span class=\"badge badge--review\">▲ {}</span>\n\
<strong>{}</strong>\n\
<span class=\"badge {}\">{}</span>\n\
{human_badge}\n\
{model_badge}\n\
{lean_html}\n\
</header>\n\
<p>{}</p>\n\
<dl class=\"cand-meta\">\n\
<div><dt>분야</dt><dd>{}</dd></div>\n\
<div><dt>법령</dt><dd>{}</dd></div>\n\
<div><dt>시행일</dt><dd>{}</dd></div>\n\
<div><dt>아는 방법</dt><dd>{}</dd></div>\n\
<div class=\"cand-meta-wide\"><dt>노드 ID</dt><dd><code>{}</code></dd></div>\n\
</dl>\n\
<blockquote class=\"quote\">{}<cite class=\"mono-wrap\">출처 파일: {} · 원문 SHA-256: {}</cite></blockquote>\n\
{secondary_html}\
</article>\n",
        escape_html(&c.domain),
        c.method.key(),
        c.human_checked,
        c.model_reviewed,
        escape_html(&c.status_label),
        escape_html(&c.id),
        c.method.css_class(),
        c.method.badge_text(),
        escape_html(&c.statement),
        escape_html(domain_korean_label(&c.domain)),
        escape_html(&c.law_name),
        escape_html(&format_ef_yd(&c.ef_yd)),
        escape_html(&c.method_detail),
        escape_html(&c.node_id),
        escape_html(&c.quote),
        escape_html(&format_public_source_file(&c.source_file)),
        escape_html(&c.source_sha256),
    )
}

fn render_domain_html(data: &AtlasData, dom: &DomainMeta) -> String {
    let title = format!("{} 학습 지도 · kr-delegation-atlas", dom.label);
    let desc = format!(
        "{} 분야 법령 {}건, 위임 사슬 {}건, 불일치 후보 {}건(사람 확인 {}건), Lean 정리 {}건의 2D 학습 지도입니다.",
        dom.label,
        dom.statute_count,
        dom.chain_count,
        dom.candidate_count,
        dom.human_checked_count,
        dom.lean_theorem_count
    );

    let mut body = String::new();
    body.push_str(&format!(
        "<nav class=\"crumbs\" aria-label=\"현재 위치\"><a href=\"../../index.html\">2D 학습 지도</a><span aria-hidden=\"true\">/</span><span>{}</span></nav>\n\
<header class=\"page-head\">\n\
<h1>{}</h1>\n\
<p class=\"lead\">{}</p>\n\
</header>\n",
        escape_html(&dom.label),
        escape_html(&title),
        escape_html(&desc)
    ));

    let dom_exams: Vec<&ExamScope> = data.exams.iter().filter(|e| e.domain == dom.slug).collect();
    if !dom_exams.is_empty() {
        body.push_str("<section class=\"section-block\" aria-labelledby=\"dom-exams\">\n<div class=\"section-head\"><h2 id=\"dom-exams\">국가자격 시험 범위 (공고 원문 단위 준수)</h2></div>\n");
        for ex in &dom_exams {
            let notice_link = ex
                .notice_url
                .as_ref()
                .map(|u| {
                    let link_lbl = if u.contains("law.go.kr") {
                        "법령 별표 원문"
                    } else {
                        "공고 원문"
                    };
                    format!(
                        " · <a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">{link_lbl}</a>",
                        escape_html(u)
                    )
                })
                .unwrap_or_default();
            let lim_html = if ex.limitations.is_empty() {
                String::new()
            } else {
                format!(
                    "<p class=\"exam-limit\">한정 있음: {}</p>",
                    escape_html(&ex.limitations.join(" | "))
                )
            };
            body.push_str(&format!(
                "<article class=\"exam-banner\" data-active=\"true\">\n\
<div class=\"exam-banner-head\"><span class=\"badge badge--exam\">◆ 시험 범위</span><strong>{}</strong><span class=\"badge\">{}</span></div>\n\
<p>과목: {} · 출처: {}{notice_link}</p>\n\
{lim_html}\n",
                escape_html(&ex.exam_name),
                escape_html(&ex.scope_unit),
                escape_html(&ex.subject),
                escape_html(&ex.notice_title),
            ));
            if !ex.items.is_empty() {
                body.push_str("<div class=\"table-wrap\"><table class=\"table\"><thead><tr><th>범위 항목</th><th>법령·장</th><th>한정 문구 / 공고 원문</th></tr></thead><tbody>\n");
                for it in ex.items.iter().take(24) {
                    let laws = it.law_names.join(", ");
                    let ch = it
                        .chapter
                        .as_ref()
                        .map(|c| format!(" ({c})"))
                        .unwrap_or_default();
                    let lim_cell = it.limitation.as_deref().unwrap_or(&it.quote);
                    body.push_str(&format!(
                        "<tr><td>{}</td><td>{}{}</td><td>{}</td></tr>\n",
                        escape_html(&it.label),
                        escape_html(&laws),
                        escape_html(&ch),
                        escape_html(&truncate_chars(lim_cell, 140)),
                    ));
                }
                body.push_str("</tbody></table></div>\n");
            }
            body.push_str("</article>\n");
        }
        body.push_str("</section>\n");
    }

    if dom.slug == "housing" {
        body.push_str(&render_public_law_6_section(data));
    }

    body.push_str("<section class=\"section-block\" aria-labelledby=\"dom-map\">\n<div class=\"section-head\"><h2 id=\"dom-map\">2D 고정 열 법령 묶음</h2></div>\n");
    body.push_str(&render_2d_map(data, Some(&dom.slug), "../../"));
    body.push_str("</section>\n");

    body.push_str(&render_inspector_section(data, Some(&dom.slug)));

    let dom_concepts: Vec<_> = data
        .concepts
        .iter()
        .filter(|c| c.domain == dom.slug)
        .collect();
    if !dom_concepts.is_empty() {
        body.push_str("<section class=\"section-block\" aria-labelledby=\"dom-concepts\">\n<div class=\"section-head\"><h2 id=\"dom-concepts\">개념 의존과 조문 앵커</h2></div>\n<div class=\"table-wrap\"><table class=\"table\"><thead><tr><th>개념</th><th>조문 앵커 (spec/ids.md)</th><th>Lean 모듈</th></tr></thead><tbody>\n");
        for c in dom_concepts.iter().take(40) {
            let anchors = c.anchors.join(", ");
            let lean = if c.lean_modules.is_empty() {
                "-".to_string()
            } else {
                c.lean_modules.join(", ")
            };
            body.push_str(&format!(
                "<tr><td>{}</td><td><code>{}</code></td><td><code>{}</code></td></tr>\n",
                escape_html(&c.label),
                escape_html(&anchors),
                escape_html(&lean),
            ));
        }
        body.push_str("</tbody></table></div>\n</section>\n");
    }

    let dom_tables: Vec<&DecisionTable> = data
        .decision_tables
        .iter()
        .filter(|t| t.domain == dom.slug || (dom.slug == "fire" && t.id == "bldfire-use-cases"))
        .collect();
    for dt in dom_tables {
        body.push_str(&render_decision_table(dt));
    }

    let dom_cands: Vec<&CandidateRecord> = data
        .candidates
        .iter()
        .filter(|c| c.domain == dom.slug)
        .collect();
    body.push_str(&format!(
        "<section class=\"section-block\" aria-labelledby=\"dom-cands\">\n\
<div class=\"section-head\"><h2 id=\"dom-cands\">{} 불일치 후보 ({}건)</h2><a href=\"../../candidates.html\">전체 후보 목록</a></div>\n",
        escape_html(&dom.label),
        format_usize(dom_cands.len())
    ));
    if dom_cands.is_empty() {
        body.push_str("<p class=\"muted\">이 분야의 활성 불일치 후보가 0건입니다.</p>\n");
    } else {
        let cap = dom_cands.len().min(60);
        if dom_cands.len() > cap {
            body.push_str(&format!(
                "<p class=\"muted\">총 {}건 중 상위 {}건을 미리 표시합니다.</p>\n",
                format_usize(dom_cands.len()),
                format_usize(cap)
            ));
        }
        body.push_str("<div class=\"cand-list\">\n");
        for c in dom_cands.iter().take(cap) {
            body.push_str(&render_candidate_card(c));
        }
        body.push_str("</div>\n");
    }
    body.push_str("</section>\n");

    render_page(
        &PageShell {
            title: &title,
            description: &desc,
            page_kind: "domain",
            active_nav: &dom.slug,
            rel_prefix: "../../",
            body_html: &body,
        },
        data,
    )
}

pub fn render_decision_table(dt: &DecisionTable) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "<section class=\"section-block\" aria-labelledby=\"dt-{}\">\n\
<div class=\"section-head\"><h2 id=\"dt-{}\">{}</h2><span class=\"muted\">{}</span></div>\n\
<div class=\"table-wrap\"><table class=\"table\"><thead><tr>",
        escape_html(&dt.id),
        escape_html(&dt.id),
        escape_html(&dt.title),
        escape_html(&dt.source_label),
    ));
    for h in &dt.headers {
        out.push_str(&format!("<th>{}</th>", escape_html(h)));
    }
    out.push_str("<th>상태 · 아는 방법 · 확인</th><th>Lean / SHA-256</th></tr></thead><tbody>\n");
    for row in &dt.rows {
        out.push_str("<tr>");
        for cell in &row.cells {
            out.push_str(&format!("<td>{}</td>", escape_html(cell)));
        }
        let st_cls = if row.status == "불일치 후보" {
            "badge--review"
        } else if row.status == "범위 안"
            || row.status == "상위법 기준값"
            || row.status == "추출 완료"
            || row.status == "HWP 추출"
        {
            "badge--range"
        } else if row.status == "상위 규칙 준용" {
            "badge--tier"
        } else {
            "badge--unverified"
        };
        let hc = if row.human_checked {
            "사람 확인"
        } else {
            "사람 미확인"
        };
        let ref_txt = match (&row.lean_ref, row.source_sha256.is_empty()) {
            (Some(l), false) => format!("{l} · {}…", take_char_prefix(&row.source_sha256, 12)),
            (Some(l), true) => l.clone(),
            (None, false) => take_char_prefix(&row.source_sha256, 16).to_string(),
            (None, true) => "-".to_string(),
        };
        out.push_str(&format!(
            "<td><span class=\"badge {st_cls}\">{}</span> <span class=\"badge {}\">{}</span> <span class=\"badge badge--human-no\">{hc}</span></td><td><code class=\"code-id\">{}</code></td></tr>\n",
            escape_html(&row.status),
            row.method.css_class(),
            row.method.badge_text(),
            escape_html(&ref_txt),
        ));
    }
    out.push_str("</tbody></table></div>\n</section>\n");
    out
}

fn render_chains_html(data: &AtlasData) -> String {
    let total_values: usize = data.chains.iter().map(|c| c.dots.len()).sum();
    let title = "숫자 사슬 띠 전체 · kr-delegation-atlas";
    let desc = format!(
        "상위법 숫자 범위 경계 {}건과 전국 지자체 조례 수치 {}건의 Lean 4 증명 대조 및 미확인 검토 대기 {}건 목록입니다.",
        data.chains.len(),
        total_values,
        data.unverified_dots.len()
    );

    let mut body = String::new();
    body.push_str(&format!(
        "<nav class=\"crumbs\"><a href=\"index.html\">2D 학습 지도</a><span aria-hidden=\"true\">/</span><span>숫자 사슬 띠</span></nav>\n\
<header class=\"page-head\"><h1>{title}</h1><p class=\"lead\">{}</p></header>\n",
        escape_html(&desc)
    ));

    body.push_str("<section class=\"section-block\" aria-labelledby=\"chains-strips\">\n<div class=\"section-head\"><h2 id=\"chains-strips\">상위법 범위 ↔ 지자체 조례 숫자 사슬 띠 (대표 12개 사슬 인터랙티브 보기)</h2></div>\n");
    for ch in data.chains.iter().take(12) {
        body.push_str(&render_numeric_strip_widget(ch, data, false));
    }
    body.push_str("</section>\n");

    body.push_str(&format!(
        "<section class=\"section-block\" aria-labelledby=\"chains-all\">\n<div class=\"section-head\"><h2 id=\"chains-all\">전체 L5 숫자 범위 경계표 ({}건)</h2></div>\n<div class=\"table-wrap\"><table class=\"table\"><thead><tr><th>사슬 ID</th><th>상위 법령 노드</th><th>허용 범위 [a, b]</th><th class=\"num\">범위 안</th><th class=\"num\">범위 밖 후보</th><th>Lean 모듈</th></tr></thead><tbody>\n",
        format_usize(data.chains.len())
    ));
    for (idx, ch) in data.chains.iter().enumerate() {
        let row_id = if idx >= 12 {
            format!(" id=\"strip-{}\"", escape_html(&ch.chain_id))
        } else {
            String::new()
        };
        body.push_str(&format!(
            "<tr{row_id}><td><code class=\"code-id\">{}</code></td><td>{}<br><code class=\"code-id muted\">{}</code></td><td><span class=\"badge badge--range\">{}</span></td><td class=\"num\">{}</td><td class=\"num\">{}</td><td><code class=\"code-id\">{}</code></td></tr>\n",
            escape_html(&ch.chain_id),
            escape_html(&ch.upper_law_name),
            escape_html(&ch.upper_node_id),
            escape_html(&ch.op.label(&ch.unit)),
            format_usize(ch.inside_count),
            format_usize(ch.outside_count),
            escape_html(ch.lean_module.as_deref().unwrap_or("미검사(값 0건)")),
        ));
    }
    body.push_str("</tbody></table></div>\n</section>\n");

    if !data.unverified_dots.is_empty() {
        body.push_str("<section class=\"section-block\" aria-labelledby=\"chains-unverified\">\n<div class=\"section-head\"><h2 id=\"chains-unverified\">미확인·비교 보류 회색 표식 항목 (○ 검토 대기)</h2><span class=\"badge badge--unverified\">비교 단위·근거 미확정</span></div>\n<div class=\"table-wrap\"><table class=\"table\"><thead><tr><th>자치단체</th><th>조례 노드 ID</th><th>사유</th><th>원문 발췌</th></tr></thead><tbody>\n");
        for u in &data.unverified_dots {
            body.push_str(&format!(
                "<tr><td>{}</td><td><code>{}</code></td><td><span class=\"badge badge--unverified\">{}</span></td><td>{}</td></tr>\n",
                escape_html(&u.lg_name),
                escape_html(&u.site),
                escape_html(&u.reason),
                escape_html(&u.quote),
            ));
        }
        body.push_str("</tbody></table></div>\n</section>\n");
    }

    render_page(
        &PageShell {
            title,
            description: &desc,
            page_kind: "chains",
            active_nav: "chains",
            rel_prefix: "",
            body_html: &body,
        },
        data,
    )
}

fn render_candidates_html(data: &AtlasData) -> String {
    let total = data.candidates.len();
    let human = data.candidates.iter().filter(|c| c.human_checked).count();
    let model = data.candidates.iter().filter(|c| c.model_reviewed).count();
    let title = "불일치 후보 목록 · kr-delegation-atlas";
    let desc = format!(
        "전체 불일치 후보 {}건(사람 확인 {}건 · 모델 표본 검수 {}건)을 원문 SHA-256과 아는 방법(증명·기계 검사·모델 읽기)으로 분리해 표시합니다.",
        total, human, model
    );

    let mut body = String::new();
    body.push_str(&format!(
        "<nav class=\"crumbs\"><a href=\"index.html\">2D 학습 지도</a><span aria-hidden=\"true\">/</span><span>불일치 후보</span></nav>\n\
<header class=\"page-head\"><h1>{title}</h1><p class=\"lead\">{}</p></header>\n",
        escape_html(&desc)
    ));
    body.push_str(&render_candidate_honesty_plate(data));

    body.push_str("<section class=\"controls-panel\" aria-label=\"후보 필터\">\n\
<div class=\"control-row\"><span class=\"control-label\">분야 필터</span><div class=\"filter-group\">\n\
<button class=\"btn\" type=\"button\" data-filter-domain=\"all\" aria-pressed=\"true\">전체</button>\n");
    for d in &data.domains {
        body.push_str(&format!(
            "<button class=\"btn\" type=\"button\" data-filter-domain=\"{}\" aria-pressed=\"false\">{}</button>\n",
            escape_html(&d.slug),
            escape_html(&d.label)
        ));
    }
    body.push_str("</div></div>\n\
<div class=\"control-row\"><span class=\"control-label\">아는 방법</span><div class=\"filter-group\">\n\
<button class=\"btn\" type=\"button\" data-filter-method=\"all\" aria-pressed=\"true\">전체</button>\n\
<button class=\"btn\" type=\"button\" data-filter-method=\"proof\" aria-pressed=\"false\">λ 증명</button>\n\
<button class=\"btn\" type=\"button\" data-filter-method=\"machine\" aria-pressed=\"false\">기계 검사</button>\n\
<button class=\"btn\" type=\"button\" data-filter-method=\"read\" aria-pressed=\"false\">모델 읽기</button>\n\
</div></div>\n</section>\n");

    let featured = select_featured_candidates(data, 160);
    body.push_str(&format!(
        "<p class=\"muted\">전체 {}건 중 증명·핵심 대표 {}건을 표시합니다(분야별 세부 목록은 각 분야 쪽 참조).</p>\n<div class=\"cand-list\">\n",
        format_usize(total),
        format_usize(featured.len())
    ));
    for c in featured {
        body.push_str(&render_candidate_card(c));
    }
    body.push_str("</div>\n");

    render_page(
        &PageShell {
            title,
            description: &desc,
            page_kind: "candidates",
            active_nav: "candidates",
            rel_prefix: "",
            body_html: &body,
        },
        data,
    )
}

fn render_lean_html(data: &AtlasData) -> Result<String, PlateError> {
    let total_theorems: usize = data.lean_modules.iter().map(|m| m.theorems.len()).sum();
    let total_forb: usize = data.lean_modules.iter().map(|m| m.forbidden_hits).sum();
    let title = "Lean 4.35 증명 및 음성 대조 · kr-delegation-atlas";
    let desc = format!(
        "도구체인 {} (코어 전용, Mathlib 미사용) 기준 {}개 모듈, {}개 정리, 금지 토큰 {}건과 항진 방지 음성 대조 결과입니다.",
        data.lean_toolchain,
        data.lean_modules.len(),
        total_theorems,
        total_forb
    );

    let mut body = String::new();
    body.push_str(&format!(
        "<nav class=\"crumbs\"><a href=\"index.html\">2D 학습 지도</a><span aria-hidden=\"true\">/</span><span>Lean 증명</span></nav>\n\
<header class=\"page-head\"><h1>{title}</h1><p class=\"lead\">{}</p></header>\n",
        escape_html(&desc)
    ));
    body.push_str(&render_lean_library_plate(data)?);

    body.push_str("<section class=\"section-block\" aria-labelledby=\"lean-verif\">\n<div class=\"section-head\"><h2 id=\"lean-verif\">트랙별 이중 빌드 · 공리 · 항진 방지 음성 대조</h2></div>\n");
    for v in &data.verifications {
        body.push_str(&format!(
            "<article class=\"compare-col\">\n\
<div class=\"cand-head\"><span class=\"badge badge--lean\">λ {}</span><span class=\"badge\">{}</span><span class=\"badge badge--range\">음성 대조 {}/{} 반박</span><span class=\"badge\">표준 공리만={}</span><span class=\"badge\">이중 빌드 일치={}</span></div>\n\
<p>선행조건 적중: {}</p>\n\
<p>표본 대조: {} · 역사 회귀: {}</p>\n\
<p class=\"mono-wrap muted\">.olean SHA-256: {}</p>\n",
            escape_html(&v.track),
            escape_html(&v.lean_toolchain),
            v.neg_controls_passed,
            v.neg_controls_total,
            v.axioms_standard_only,
            v.double_build_match,
            escape_html(&v.antecedent_summary),
            escape_html(&v.sample30_summary),
            escape_html(&v.regression_summary),
            escape_html(&v.olean_sha256),
        ));
        if !v.neg_controls.is_empty() {
            body.push_str("<div class=\"table-wrap\"><table class=\"table\"><thead><tr><th>음성 대조 ID</th><th>대상</th><th>주입 변이</th><th>커널 반박</th></tr></thead><tbody>\n");
            for nc in &v.neg_controls {
                body.push_str(&format!(
                    "<tr><td><code class=\"code-id\">{}</code></td><td><code class=\"code-id\">{}</code></td><td>{}</td><td><span class=\"badge badge--lean\">{}</span> {}</td></tr>\n",
                    escape_html(&nc.id),
                    escape_html(&nc.target),
                    escape_html(&nc.mutation),
                    if nc.refuted { "rc=1 반박" } else { "미확인" },
                    escape_html(&truncate_chars(&nc.error_excerpt, 80)),
                ));
            }
            body.push_str("</tbody></table></div>\n");
        }
        body.push_str("</article>\n");
    }
    body.push_str("</section>\n");

    body.push_str(&format!(
        "<section class=\"section-block\" aria-labelledby=\"lean-mods\">\n<div class=\"section-head\"><h2 id=\"lean-mods\">전체 Lean 모듈 목록 ({}개)</h2></div>\n<div class=\"table-wrap\"><table class=\"table\"><thead><tr><th>패키지</th><th>모듈</th><th>경로</th><th class=\"num\">정리 수</th><th class=\"num\">금지 토큰</th><th>대표 정리 이름</th></tr></thead><tbody>\n",
        format_usize(data.lean_modules.len())
    ));
    for m in &data.lean_modules {
        // One representative theorem per row keeps the ledger to one line;
        // the rest are counted, and every name stays in the cell title.
        let th_sample = match m.theorems.split_first() {
            None => "-".to_string(),
            Some((first, [])) => first.clone(),
            Some((first, rest)) => format!("{first} 외 {}", format_usize(rest.len())),
        };
        body.push_str(&format!(
            "<tr><td><span class=\"badge badge--tier\">{}</span></td><td><code class=\"code-id\">{}</code></td><td><code class=\"code-id\">{}</code></td><td class=\"num\">{}</td><td class=\"num\">{}</td><td title=\"{}\"><code class=\"code-id\">{}</code></td></tr>\n",
            escape_html(&m.package),
            escape_html(&m.module_name),
            escape_html(&m.rel_path),
            m.theorems.len(),
            m.forbidden_hits,
            escape_html(&m.theorems.join(", ")),
            escape_html(&th_sample),
        ));
    }
    body.push_str("</tbody></table></div>\n</section>\n");

    for dt in &data.decision_tables {
        body.push_str(&render_decision_table(dt));
    }

    Ok(render_page(
        &PageShell {
            title,
            description: &desc,
            page_kind: "lean",
            active_nav: "lean",
            rel_prefix: "",
            body_html: &body,
        },
        data,
    ))
}

fn render_map_json(data: &AtlasData) -> String {
    let mut articles_obj = BTreeMap::new();
    for (id, art) in &data.articles {
        articles_obj.insert(id.clone(), article_to_json(art));
    }

    let mut chains_obj = BTreeMap::new();
    for ch in &data.chains {
        let (lo_r, hi_r) = ch.op.interval();
        let lo_f = lo_r.as_f64();
        let hi_f = hi_r.as_f64();
        let span = (hi_f - lo_f).abs().max(1e-9);
        let scale_min = (lo_f - span * 0.2).max(0.0);
        let scale_max = hi_f + span * 0.2;
        let total_span = (scale_max - scale_min).max(1e-9);

        let selected_dots = select_strip_dots(&ch.dots, 48);
        let dots_total = ch.dots.len();
        let dots_shown = selected_dots.len();
        let mut dots_arr = Vec::new();
        for d in selected_dots {
            let pct = (((d.value.as_f64() - scale_min) / total_span) * 100.0).clamp(2.0, 98.0);
            let mut dm = BTreeMap::new();
            dm.insert("lg_code".to_string(), Json::Str(d.lg_code.clone()));
            dm.insert("lg_name".to_string(), Json::Str(d.lg_name.clone()));
            dm.insert(
                "ordin_doc_id".to_string(),
                Json::Str(d.ordin_doc_id.clone()),
            );
            dm.insert("site".to_string(), Json::Str(d.site.clone()));
            dm.insert(
                "value_label".to_string(),
                Json::Str(d.value.format_with_unit(&d.unit)),
            );
            dm.insert("in_range".to_string(), Json::Bool(d.in_range));
            dm.insert("pct".to_string(), Json::Num(format!("{pct:.1}")));
            dm.insert("quote".to_string(), Json::Str(d.quote.clone()));
            dm.insert(
                "quote_sha256".to_string(),
                Json::Str(d.quote_sha256.clone()),
            );
            dm.insert(
                "law_url".to_string(),
                d.law_url
                    .as_ref()
                    .map(|u| Json::Str(u.clone()))
                    .unwrap_or(Json::Null),
            );
            dots_arr.push(Json::Obj(dm));
        }

        let mut cm = BTreeMap::new();
        cm.insert("chain_id".to_string(), Json::Str(ch.chain_id.clone()));
        cm.insert("domain".to_string(), Json::Str(ch.domain.clone()));
        cm.insert(
            "upper_node_id".to_string(),
            Json::Str(ch.upper_node_id.clone()),
        );
        cm.insert(
            "upper_law_name".to_string(),
            Json::Str(ch.upper_law_name.clone()),
        );
        cm.insert("key_label".to_string(), Json::Str(ch.key_label.clone()));
        cm.insert("bound_label".to_string(), Json::Str(ch.op.label(&ch.unit)));
        cm.insert("quote".to_string(), Json::Str(ch.quote.clone()));
        cm.insert(
            "source_sha256".to_string(),
            Json::Str(ch.source_sha256.clone()),
        );
        cm.insert(
            "lean_module".to_string(),
            ch.lean_module
                .as_ref()
                .map(|m| Json::Str(m.clone()))
                .unwrap_or(Json::Null),
        );
        cm.insert(
            "inside_count".to_string(),
            Json::Num(ch.inside_count.to_string()),
        );
        cm.insert(
            "outside_count".to_string(),
            Json::Num(ch.outside_count.to_string()),
        );
        cm.insert("dots_total".to_string(), Json::Num(dots_total.to_string()));
        cm.insert("dots_shown".to_string(), Json::Num(dots_shown.to_string()));
        cm.insert("dots".to_string(), Json::Arr(dots_arr));
        chains_obj.insert(ch.chain_id.clone(), Json::Obj(cm));
    }

    let mut lean_obj = BTreeMap::new();
    for m in &data.lean_modules {
        let mut lm = BTreeMap::new();
        lm.insert("package".to_string(), Json::Str(m.package.clone()));
        lm.insert("rel_path".to_string(), Json::Str(m.rel_path.clone()));
        lm.insert("namespace".to_string(), Json::Str(m.namespace.clone()));
        lm.insert(
            "forbidden_hits".to_string(),
            Json::Num(m.forbidden_hits.to_string()),
        );
        lm.insert(
            "theorems".to_string(),
            Json::Arr(
                m.theorems
                    .iter()
                    .take(24)
                    .map(|t| Json::Str(t.clone()))
                    .collect(),
            ),
        );
        lean_obj.insert(m.module_name.clone(), Json::Obj(lm));
    }

    let mut root = BTreeMap::new();
    root.insert(
        "schema".to_string(),
        Json::Str("kr-delegation-atlas.site.map.v1".to_string()),
    );
    root.insert(
        "lean_toolchain".to_string(),
        Json::Str(data.lean_toolchain.clone()),
    );
    root.insert("articles".to_string(), Json::Obj(articles_obj));
    root.insert("chains".to_string(), Json::Obj(chains_obj));
    root.insert("lean_modules".to_string(), Json::Obj(lean_obj));
    Json::Obj(root).to_compact_string()
}

fn article_to_json(art: &ArticleDetail) -> Json {
    let mut m = BTreeMap::new();
    m.insert("id".to_string(), Json::Str(art.id.clone()));
    m.insert("doc_id".to_string(), Json::Str(art.doc_id.clone()));
    m.insert("domain".to_string(), Json::Str(art.domain.clone()));
    m.insert("law_name".to_string(), Json::Str(art.law_name.clone()));
    m.insert(
        "article_label".to_string(),
        Json::Str(art.article_label.clone()),
    );
    m.insert("ef_yd".to_string(), Json::Str(format_ef_yd(&art.ef_yd)));
    m.insert("quote".to_string(), Json::Str(art.quote.clone()));
    m.insert(
        "study_summary".to_string(),
        art.study_summary
            .as_ref()
            .map(|s| Json::Str(s.clone()))
            .unwrap_or(Json::Null),
    );
    m.insert(
        "source_sha256".to_string(),
        Json::Str(art.source_sha256.clone()),
    );
    m.insert(
        "law_url".to_string(),
        art.law_url
            .as_ref()
            .map(|u| Json::Str(u.clone()))
            .unwrap_or(Json::Null),
    );
    let links = art
        .delegation_links
        .iter()
        .map(|l| {
            let mut lm = BTreeMap::new();
            lm.insert("kind".to_string(), Json::Str(l.kind.clone()));
            lm.insert(
                "target_label".to_string(),
                Json::Str(l.target_label.clone()),
            );
            lm.insert("detail".to_string(), Json::Str(l.detail.clone()));
            Json::Obj(lm)
        })
        .collect();
    m.insert("delegation_links".to_string(), Json::Arr(links));
    m.insert(
        "chain_ids".to_string(),
        Json::Arr(art.chain_ids.iter().map(|c| Json::Str(c.clone())).collect()),
    );
    m.insert(
        "lean_modules".to_string(),
        Json::Arr(
            art.lean_modules
                .iter()
                .map(|c| Json::Str(c.clone()))
                .collect(),
        ),
    );
    Json::Obj(m)
}

fn render_build_json(data: &AtlasData, files: &BTreeMap<String, String>) -> String {
    let mut input_hash_buf = String::new();
    let mut inputs_arr = Vec::new();
    for inp in &data.inputs {
        input_hash_buf.push_str(&inp.rel_path);
        input_hash_buf.push(':');
        input_hash_buf.push_str(&inp.sha256);
        input_hash_buf.push('\n');
        let mut obj = BTreeMap::new();
        obj.insert("path".to_string(), Json::Str(inp.rel_path.clone()));
        obj.insert("sha256".to_string(), Json::Str(inp.sha256.clone()));
        obj.insert("bytes".to_string(), Json::Num(inp.bytes.to_string()));
        inputs_arr.push(Json::Obj(obj));
    }
    let input_sha256 = sha256::digest_hex(input_hash_buf.as_bytes());

    let mut outputs_arr = Vec::new();
    for (rel, content) in files {
        let mut obj = BTreeMap::new();
        obj.insert("path".to_string(), Json::Str(rel.clone()));
        obj.insert(
            "sha256".to_string(),
            Json::Str(sha256::digest_hex(content.as_bytes())),
        );
        obj.insert("bytes".to_string(), Json::Num(content.len().to_string()));
        outputs_arr.push(Json::Obj(obj));
    }

    let mut counts = BTreeMap::new();
    counts.insert(
        "domains".to_string(),
        Json::Num(data.domains.len().to_string()),
    );
    counts.insert(
        "statutes".to_string(),
        Json::Num(
            data.statutes
                .iter()
                .filter(|s| !s.is_stub)
                .count()
                .to_string(),
        ),
    );
    counts.insert(
        "numeric_chains".to_string(),
        Json::Num(data.chains.len().to_string()),
    );
    counts.insert(
        "numeric_values".to_string(),
        Json::Num(
            data.chains
                .iter()
                .map(|c| c.dots.len())
                .sum::<usize>()
                .to_string(),
        ),
    );
    counts.insert(
        "candidates".to_string(),
        Json::Num(data.candidates.len().to_string()),
    );
    counts.insert(
        "candidates_human_checked".to_string(),
        Json::Num(
            data.candidates
                .iter()
                .filter(|c| c.human_checked)
                .count()
                .to_string(),
        ),
    );
    counts.insert(
        "candidates_model_reviewed".to_string(),
        Json::Num(
            data.candidates
                .iter()
                .filter(|c| c.model_reviewed)
                .count()
                .to_string(),
        ),
    );
    counts.insert(
        "lean_modules".to_string(),
        Json::Num(data.lean_modules.len().to_string()),
    );
    counts.insert(
        "lean_theorems".to_string(),
        Json::Num(
            data.lean_modules
                .iter()
                .map(|m| m.theorems.len())
                .sum::<usize>()
                .to_string(),
        ),
    );
    counts.insert("exams".to_string(), Json::Num(data.exams.len().to_string()));

    let mut sha_verif = BTreeMap::new();
    sha_verif.insert(
        "verified_scope".to_string(),
        Json::Str("tracked_repo_files".to_string()),
    );
    sha_verif.insert(
        "tracked_prefixes".to_string(),
        Json::Arr(
            ["domains/", "results/", "lean/", "spec/", "tools/"]
                .iter()
                .map(|s| Json::Str((*s).to_string()))
                .collect(),
        ),
    );
    sha_verif.insert(
        "untracked_upstream_scope".to_string(),
        Json::Str("source_manifest_at_extraction".to_string()),
    );
    sha_verif.insert(
        "tracked_inputs_verified".to_string(),
        Json::Num(data.inputs.len().to_string()),
    );
    sha_verif.insert(
        "tracked_source_refs_verified".to_string(),
        Json::Num(data.tracked_source_refs_verified.to_string()),
    );
    sha_verif.insert(
        "untracked_upstream_refs_recorded".to_string(),
        Json::Num(data.untracked_upstream_refs_recorded.to_string()),
    );

    let mut root = BTreeMap::new();
    root.insert(
        "schema".to_string(),
        Json::Str("kr-delegation-atlas.site.build.v1".to_string()),
    );
    root.insert(
        "generator".to_string(),
        Json::Str("sitegen 0.1.0 (zero-dep Rust)".to_string()),
    );
    root.insert(
        "lean_toolchain".to_string(),
        Json::Str(data.lean_toolchain.clone()),
    );
    root.insert("input_sha256".to_string(), Json::Str(input_sha256));
    root.insert("sha_verification".to_string(), Json::Obj(sha_verif));
    root.insert("counts".to_string(), Json::Obj(counts));
    root.insert("inputs".to_string(), Json::Arr(inputs_arr));
    root.insert("outputs".to_string(), Json::Arr(outputs_arr));
    root.insert(
        "warnings".to_string(),
        Json::Arr(data.warnings.iter().map(|w| Json::Str(w.clone())).collect()),
    );
    Json::Obj(root).to_pretty_string()
}

fn select_featured_candidates(data: &AtlasData, limit: usize) -> Vec<&CandidateRecord> {
    let mut picked = Vec::new();
    let mut seen = BTreeSet::new();
    for c in data
        .candidates
        .iter()
        .filter(|c| c.method == crate::model::Method::Proof)
    {
        if picked.len() >= limit {
            break;
        }
        if seen.insert(c.id.clone()) {
            picked.push(c);
        }
    }
    for domain in [
        "housing", "building", "fire", "osh", "envfood", "tax", "customs", "local",
    ] {
        let mut count_for_dom = 0usize;
        let dom_cap = if limit <= 12 { 2 } else { 30 };
        for c in data.candidates.iter().filter(|c| c.domain == domain) {
            if picked.len() >= limit || count_for_dom >= dom_cap {
                break;
            }
            if seen.insert(c.id.clone()) {
                picked.push(c);
                count_for_dom += 1;
            }
        }
    }
    picked
}

fn short_exam_label(name: &str) -> String {
    let base = name.split('(').next().unwrap_or(name).trim();
    let cleaned = base
        .replace(" 자격시험 제1차·제2차 시험", "")
        .replace(" 자격시험 제2차 시험", "")
        .replace(" 자격시험 제1차 필기시험", "")
        .replace(" 제1차 시험", " 1차")
        .replace(" 자격시험", "")
        .replace(" 필기", "");
    truncate_chars(cleaned.trim(), 18)
}

fn format_public_source_file(raw: &str) -> String {
    let norm = raw.trim().replace('\\', "/");
    if let Some(rest) = norm.strip_prefix(concat!("up", "stream/")) {
        format!("수집 원본({rest})")
    } else {
        norm
    }
}

fn render_public_law_6_section(data: &AtlasData) -> String {
    let Some(ex) = data
        .exams
        .iter()
        .find(|e| e.domain == "housing" && e.exam_name.contains("공인중개사"))
    else {
        return String::new();
    };
    let Some(item) = ex.items.iter().find(|it| it.label.contains("부동산공법")) else {
        return String::new();
    };
    let ordered_laws = [
        "국토의 계획 및 이용에 관한 법률",
        "도시개발법",
        "도시 및 주거환경정비법",
        "주택법",
        "건축법",
        "농지법",
    ];
    let present_laws: Vec<&str> = ordered_laws
        .iter()
        .copied()
        .filter(|ln| item.law_names.iter().any(|x| x == ln))
        .collect();
    if present_laws.len() != 6 {
        return String::new();
    }

    let lim_text = item
        .limitation
        .as_deref()
        .unwrap_or("부동산 중개에 관련되는 규정");
    let qnet_url = "https://www.q-net.or.kr/crf005.do?id=crf00503s01&gSite=L&jmCd=9630";

    let mut loaded_count = 0usize;
    let mut stub_count = 0usize;
    let mut cards_html = String::new();

    for (idx, law_name) in present_laws.iter().enumerate() {
        let loaded_cards: Vec<&StatuteCard> = data
            .statutes
            .iter()
            .filter(|s| !s.is_stub && s.law_name == *law_name)
            .collect();
        if let Some(first) = loaded_cards.first() {
            loaded_count += 1;
            let lean_mods: BTreeSet<&String> = loaded_cards
                .iter()
                .flat_map(|s| s.lean_modules.iter())
                .collect();
            let lean_badge = if lean_mods.is_empty() {
                String::new()
            } else {
                format!(
                    "<span class=\"badge badge--lean\">λ Lean {}</span>",
                    lean_mods.len()
                )
            };
            let dom_href = if first.domain == "housing" {
                "#dom-map".to_string()
            } else {
                format!("../{}/index.html", first.domain)
            };
            cards_html.push_str(&format!(
                "<article class=\"card public-law-card\" data-public-law-status=\"loaded\">\n\
<div class=\"plaw-head\"><span class=\"plaw-no\">{:02}</span><span class=\"badge badge--range\">● 수록 완료</span></div>\n\
<span class=\"card-name\">{}</span>\n\
<div class=\"card-badges\"><span class=\"badge badge--tier\">{}</span>{lean_badge}</div>\n\
<a class=\"stub-link\" href=\"{}\">{} 분야 지도에서 보기</a>\n\
</article>\n",
                idx + 1,
                escape_html(law_name),
                escape_html(domain_korean_label(&first.domain)),
                escape_html(&dom_href),
                escape_html(domain_korean_label(&first.domain)),
            ));
        } else {
            stub_count += 1;
            let decree_link = ex
                .notice_url
                .as_ref()
                .map(|u| {
                    format!(
                        " · <a class=\"stub-link\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">시행령 별표 1 원문</a>",
                        escape_html(u)
                    )
                })
                .unwrap_or_default();
            cards_html.push_str(&format!(
                "<article class=\"card card--stub public-law-card\" data-public-law-status=\"stub\">\n\
<div class=\"plaw-head\"><span class=\"plaw-no\">{:02}</span><span class=\"badge badge--stub\">○ 아직 싣지 않은 법령</span></div>\n\
<span class=\"card-name\">{}</span>\n\
<p class=\"muted\">본 저장소에 아직 수록·증명하지 않은 시험 범위 법률입니다.</p>\n\
<p class=\"plaw-src\"><a class=\"stub-link\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">출처: 한국산업인력공단(큐넷) 공고 제2026-117호</a>{decree_link}</p>\n\
</article>\n",
                idx + 1,
                escape_html(law_name),
                escape_html(qnet_url),
            ));
        }
    }

    format!(
        "<section class=\"section-block\" aria-labelledby=\"public-law-6\">\n\
<div class=\"section-head\"><h2 id=\"public-law-6\">공인중개사 2차 부동산공법 6개 시험 법률 구성 (수록 {} · 아직 싣지 않은 법령 {})</h2><span class=\"badge badge--exam\">한정 있음: {}</span></div>\n\
<p class=\"muted\">한국산업인력공단(큐넷) 공고 제2026-117호 · 「공인중개사법 시행령」 별표 1 원문 기준 6개 법률 전체 목록입니다. 수록된 {}개 법률과 아직 싣지 않은 {}개 법률(도시개발법·농지법)을 그대로 구분해 표시합니다.</p>\n\
<div class=\"public-law-grid\">\n\
{cards_html}\
</div>\n\
</section>\n",
        loaded_count,
        stub_count,
        escape_html(lim_text),
        loaded_count,
        stub_count,
    )
}

pub fn select_strip_dots(dots: &[MunicipalDot], base_cap: usize) -> Vec<&MunicipalDot> {
    let mut out_of_range: Vec<&MunicipalDot> = dots.iter().filter(|d| !d.in_range).collect();
    out_of_range.sort_by(|a, b| a.lg_code.cmp(&b.lg_code).then_with(|| a.site.cmp(&b.site)));
    let mut in_range: Vec<&MunicipalDot> = dots.iter().filter(|d| d.in_range).collect();
    in_range.sort_by(|a, b| a.lg_code.cmp(&b.lg_code).then_with(|| a.site.cmp(&b.site)));
    let in_cap = base_cap.saturating_sub(out_of_range.len());
    out_of_range.extend(in_range.into_iter().take(in_cap));
    out_of_range
}

pub fn take_char_prefix(s: &str, max_chars: usize) -> &str {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => &s[..idx],
        None => s,
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let mut out = String::new();
    for _ in 0..max_chars {
        if let Some(c) = chars.next() {
            out.push(c);
        } else {
            return out;
        }
    }
    if chars.next().is_some() {
        out.push('…');
    }
    out
}

fn short_svg_num(n: usize) -> String {
    if n >= 10_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        format_usize(n)
    }
}

/// Plate 01 (Ref 3 SpaceX S-1 Milestones): Always-drawn 5-tier delegation architecture SVG.
fn render_s1_delegation_map_svg(data: &AtlasData) -> String {
    let total_statutes = data.statutes.iter().filter(|s| !s.is_stub).count();
    let total_values: usize = data.chains.iter().map(|c| c.dots.len()).sum();
    let total_theorems: usize = data.lean_modules.iter().map(|m| m.theorems.len()).sum();
    let total_tables = data.decision_tables.len();
    let total_cells: usize = data
        .decision_tables
        .iter()
        .map(|t| t.rows.len() * t.headers.len().max(1))
        .sum();
    let mut svg = String::with_capacity(6_000);
    svg.push_str("<figure class=\"s1-plate\" aria-labelledby=\"pro-plate-map\">\n");
    svg.push_str(&format!(
        "<div class=\"s1-plate-head\"><div><span class=\"eyebrow\">01 · 위임 경로</span><figcaption id=\"pro-plate-map\">법률의 기준이 조례로 이어지는 다섯 단계</figcaption></div><div class=\"s1-plate-kpis\"><span><strong class=\"num\">{}</strong> 중앙 법령</span><span><strong class=\"num\">{}</strong> L5 경계</span><span><strong class=\"num\">{}</strong> 지자체 수치</span><span><strong class=\"num\">{}</strong> Lean 정리</span></div></div>\n",
        format_usize(total_statutes),
        format_usize(data.chains.len()),
        format_usize(total_values),
        format_usize(total_theorems),
    ));
    svg.push_str("<svg class=\"s1-svg s1-svg--wide\" viewBox=\"0 0 1120 296\" role=\"img\" aria-label=\"법률, 대통령령, 시행규칙·별표, 자치법규, Lean 4 검증 5단계 위임 아키텍처 지도\">\n");
    svg.push_str("<defs><linearGradient id=\"pro-s1-grad\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\"><stop offset=\"0%\" stop-color=\"#FFFFFF\"/><stop offset=\"100%\" stop-color=\"#EAE7DF\"/></linearGradient></defs>\n");
    svg.push_str("<rect x=\"0\" y=\"0\" width=\"1120\" height=\"296\" fill=\"#F8F7F3\"/>\n");
    svg.push_str("<path d=\"M120,264 C440,258 720,204 975,46\" fill=\"none\" stroke=\"#3B71A8\" stroke-width=\"1.6\" opacity=\"0.85\"/>\n");
    svg.push_str("<path d=\"M280,264 C560,256 800,198 1045,62\" fill=\"none\" stroke=\"#1A3D6B\" stroke-width=\"1.9\" opacity=\"0.92\"/>\n");

    let tiers = [
        DelegationTier {
            pill: "01 · ACT · 법률".to_string(),
            metric: format!(
                "{}개 중앙 법령 · {}개 분야",
                format_usize(total_statutes),
                data.domains.len()
            ),
            desc: "세무·관세·건축·소방·주택·산안·환경·자치".to_string(),
        },
        DelegationTier {
            pill: "02 · DECREE · 대통령령".to_string(),
            metric: format!(
                "{}개 자치위임 사슬 · L5 경계 {}건",
                format_usize(data.ordinance_groups.len()),
                format_usize(data.chains.len())
            ),
            desc: "상위 법령이 부여한 [하한, 상한] 숫자 범위".to_string(),
        },
        DelegationTier {
            pill: "03 · RULE · 별표 결정표".to_string(),
            metric: format!(
                "별표 결정표 {}건 · {}셀 구조화",
                format_usize(total_tables),
                format_usize(total_cells)
            ),
            desc: "건축 용도·소방시설·중개보수·환경 기준표".to_string(),
        },
        DelegationTier {
            pill: "04 · MUNICIPAL · 자치법규".to_string(),
            metric: format!(
                "지자체 추출 수치 {}건 · 기관코드 {}곳",
                format_usize(total_values),
                format_usize(data.lg_codes.len())
            ),
            desc: "범위 안·밖 판정 및 원문 SHA-256 근거 보존".to_string(),
        },
        DelegationTier {
            pill: "05 · LEAN 4.35 KERNEL".to_string(),
            metric: format!(
                "{}모듈 · {}정리 · Mathlib 미사용",
                format_usize(data.lean_modules.len()),
                format_usize(total_theorems)
            ),
            desc: "표준 공리 검증 · 항진 방지 음성 대조 반박".to_string(),
        },
    ];
    // S-1 staircase: each tier steps right and down on the wide plate.
    let steps = [(28, 26), (152, 76), (286, 126), (420, 176), (554, 226)];

    for (tier, (x, y)) in tiers.iter().zip(steps) {
        let (pill, metric, desc) = (
            escape_html(&tier.pill),
            tier.metric.as_str(),
            escape_html(&tier.desc),
        );
        svg.push_str(&format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"198\" height=\"28\" rx=\"2\" fill=\"url(#pro-s1-grad)\" stroke=\"#14161A\" stroke-width=\"1\"/>\n"
        ));
        svg.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-family=\"var(--font-mono)\" font-size=\"10\" font-weight=\"600\" fill=\"#14161A\" letter-spacing=\"0.05em\">{pill}</text>\n",
            x + 10,
            y + 18
        ));
        let lx = x + 208;
        svg.push_str(&format!(
            "<line x1=\"{lx}\" y1=\"{}\" x2=\"1090\" y2=\"{}\" stroke=\"#A8A49A\" stroke-width=\"1\"/>\n",
            y + 14,
            y + 14
        ));
        svg.push_str(&format!(
            "<circle cx=\"{lx}\" cy=\"{}\" r=\"3.5\" fill=\"#1A3D6B\"/>\n",
            y + 14
        ));
        svg.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-family=\"var(--font-sans)\" font-size=\"12\" font-weight=\"700\" fill=\"#14161A\" stroke=\"#F8F7F3\" stroke-width=\"4\" paint-order=\"stroke\">{}</text>\n",
            lx + 12,
            y + 10,
            escape_html(metric)
        ));
        svg.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-family=\"var(--font-sans)\" font-size=\"10.5\" fill=\"#5D6470\" stroke=\"#F8F7F3\" stroke-width=\"3.5\" paint-order=\"stroke\">{desc}</text>\n",
            lx + 12,
            y + 26
        ));
    }

    svg.push_str("<line x1=\"28\" y1=\"270\" x2=\"1090\" y2=\"270\" stroke=\"#14161A\" stroke-width=\"1\"/>\n");
    svg.push_str("<text x=\"28\" y=\"286\" font-family=\"var(--font-mono)\" font-size=\"10\" fill=\"#5D6470\">STATUTORY PRINCIPLE → DELEGATED RANGE → MUNICIPAL VALUES → LEAN 4.35 KERNEL PROOF</text>\n");
    svg.push_str("</svg>\n");
    svg.push_str(&delegation_tiers_narrow_svg(&tiers));
    svg.push_str("</figure>\n");
    svg
}

fn short_domain_label(slug: &str) -> &'static str {
    match slug {
        "tax" => "세무",
        "customs" => "관세",
        "building" => "건축",
        "fire" => "소방",
        "housing" => "주택",
        "osh" => "산안",
        "envfood" => "환경",
        "local" => "자치",
        _ => "기타",
    }
}

/// PLATE 03 (lean.html): seven Lean libraries side by side — modules,
/// theorems and forbidden-token hits on one shared library column.
fn render_lean_library_plate(data: &AtlasData) -> Result<String, PlateError> {
    let stats = lean_library_stats(&data.lean_modules);
    if stats.is_empty() {
        return Ok(String::new());
    }
    let panels = [
        HBarPanel {
            title: "MODULES · 모듈".to_string(),
            color: "#2F6A71",
        },
        HBarPanel {
            title: "THEOREMS · 정리".to_string(),
            color: "#1A3D6B",
        },
        HBarPanel {
            title: "FORBIDDEN · 금지 토큰".to_string(),
            color: "#C9462D",
        },
    ];
    let rows: Vec<HBarRow> = stats
        .iter()
        .map(|s| HBarRow {
            label: s.library.clone(),
            note: s.package.clone(),
            values: vec![s.modules, s.theorems, s.forbidden],
        })
        .collect();
    let aria = format!(
        "Lean 라이브러리 {}개별 모듈 수, 정리 수, 금지 토큰 수 가로 막대 도표",
        stats.len()
    );
    let wide = hbar_panels_svg("lean-libraries", &aria, &panels, &rows, PlateWidth::Wide)?;
    let narrow = hbar_panels_svg("lean-libraries", &aria, &panels, &rows, PlateWidth::Narrow)?;
    let modules: usize = stats.iter().map(|s| s.modules).sum();
    let theorems: usize = stats.iter().map(|s| s.theorems).sum();
    let forbidden: usize = stats.iter().map(|s| s.forbidden).sum();
    Ok(plate_figure(
        &format!(
            "PLATE 03 · {}-LIBRARY LEAN 4.35 FORMALIZATION LEDGER",
            stats.len()
        ),
        "pro-plate-lean",
        "Lean 라이브러리별 모듈·정리 분포와 금지 토큰(sorry·admit·axiom 등) 검사 결과",
        &[
            (format_usize(stats.len()), "라이브러리"),
            (format_usize(modules), "모듈"),
            (format_usize(theorems), "정리"),
            (format_usize(forbidden), "금지 토큰"),
        ],
        &[wide, narrow],
    ))
}

/// PLATE 04 (candidates.html): Ref 2 stippled honesty ledger.
fn render_candidate_honesty_plate(data: &AtlasData) -> String {
    let counts = honesty_counts(&data.candidates);
    plate_figure(
        "PLATE 04 · REVIEW-LAYER HONESTY LEDGER",
        "pro-plate-honesty",
        "불일치 후보 전체 중 모델 표본 검수와 사람 확인을 같은 축척으로 분리한 점묘 막대",
        &[
            (format_usize(counts.total), "전체 후보"),
            (format_usize(counts.model), "모델 표본 검수"),
            (format_usize(counts.human), "사람 확인"),
        ],
        &[
            honesty_ledger_svg(&counts, PlateWidth::Wide),
            honesty_ledger_svg(&counts, PlateWidth::Narrow),
        ],
    )
}

/// Plate 02 (Ref 1 Swiss Multi-Panel Bar Chart): 8-Domain Distribution across Statutes, Chains, Lean Theorems.
fn render_domain_bars_svg(data: &AtlasData) -> Result<String, PlateError> {
    if data.domains.is_empty() {
        return Ok(String::new());
    }
    let mut svg = String::with_capacity(8_000);
    svg.push_str("<figure class=\"s1-plate\" aria-labelledby=\"pro-plate-bars\">\n");
    svg.push_str("<div class=\"s1-plate-head\"><div><span class=\"eyebrow\">02 · 분야별 비교</span><figcaption id=\"pro-plate-bars\">8개 전문 분야별 수록 법령 · Lean 4.35 정리 · 불일치 후보 분포</figcaption></div></div>\n");
    svg.push_str("<svg class=\"s1-svg s1-svg--wide\" viewBox=\"0 0 1120 356\" role=\"img\" aria-label=\"8개 분야별 법령, 위임 사슬, Lean 정리 다중 패널 막대 차트\">\n");
    svg.push_str("<rect x=\"0\" y=\"0\" width=\"1120\" height=\"356\" fill=\"#F4F3EF\"/>\n");
    svg.push_str(
        "<line x1=\"28\" y1=\"16\" x2=\"1092\" y2=\"16\" stroke=\"#22252A\" stroke-width=\"1\"/>\n",
    );
    svg.push_str("<text x=\"28\" y=\"33\" font-family=\"var(--font-mono)\" font-size=\"11\" font-weight=\"600\" fill=\"#22252A\" letter-spacing=\"0.08em\">DELEGATION COVERAGE &amp; FORMALIZATION BY DOMAIN</text>\n");
    svg.push_str(
        "<line x1=\"28\" y1=\"42\" x2=\"1092\" y2=\"42\" stroke=\"#D2D0C8\" stroke-width=\"1\"/>\n",
    );

    let short_lbl = short_domain_label;

    let stat_items: Vec<(&str, usize)> = data
        .domains
        .iter()
        .map(|d| (short_lbl(&d.slug), d.statute_count))
        .collect();
    let lean_items: Vec<(&str, usize)> = data
        .domains
        .iter()
        .map(|d| (short_lbl(&d.slug), d.lean_theorem_count))
        .collect();
    let cand_items: Vec<(&str, usize)> = data
        .domains
        .iter()
        .map(|d| (short_lbl(&d.slug), d.candidate_count))
        .collect();

    let panels = [
        (
            52.0_f64,
            314.0_f64,
            "STATUTES · 중앙 법령",
            "#2F6A71",
            stat_items,
        ),
        (
            410.0_f64,
            314.0_f64,
            "LEAN 4 · 커널 정리",
            "#1A3D6B",
            lean_items,
        ),
        (
            768.0_f64,
            314.0_f64,
            "CANDIDATES · 검토 후보",
            "#C9462D",
            cand_items,
        ),
    ];

    let plot_top = 138.0_f64;
    let plot_h = 150.0_f64;
    let plot_bot = plot_top + plot_h;

    for (px, pw, header, color, items) in panels {
        let pill_w = 196.0;
        let pill_x = px + (pw - pill_w) / 2.0;
        svg.push_str(&format!(
            "<rect x=\"{pill_x:.1}\" y=\"56\" width=\"{pill_w:.1}\" height=\"24\" rx=\"3\" fill=\"#26282C\"/>\n"
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"72\" text-anchor=\"middle\" font-family=\"var(--font-mono)\" font-size=\"10.5\" font-weight=\"600\" fill=\"#FFFFFF\" letter-spacing=\"0.05em\">{header}</text>\n",
            px + pw / 2.0
        ));

        let raw_max = items.iter().map(|(_, v)| *v).max().unwrap_or(0);
        let max_v = raw_max.max(1);
        let min_v = items.iter().map(|(_, v)| *v).min().unwrap_or(0);
        svg.push_str(&format!(
            "<line x1=\"{px:.1}\" y1=\"90\" x2=\"{:.1}\" y2=\"90\" stroke=\"#26282C\" stroke-width=\"1\"/>\n",
            px + pw
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"109\" text-anchor=\"middle\" font-family=\"var(--font-mono)\" font-size=\"11\" font-weight=\"600\" fill=\"#14161A\">MAX {}  <tspan fill=\"{color}\">━━</tspan>  MIN {}</text>\n",
            px + pw / 2.0,
            short_svg_num(raw_max),
            short_svg_num(min_v)
        ));

        for step in 0..=3 {
            let y = plot_bot - (plot_h * (step as f64 / 3.0));
            let sw = if step == 0 || step == 3 { "1.1" } else { "0.6" };
            let st = if step == 0 || step == 3 {
                "#3A3D42"
            } else {
                "#CECDC6"
            };
            svg.push_str(&format!(
                "<line x1=\"{px:.1}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{y:.1}\" stroke=\"{st}\" stroke-width=\"{sw}\"/>\n",
                px + pw
            ));
            let tick_val = (max_v * step) / 3;
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-family=\"var(--font-mono)\" font-size=\"9.5\" fill=\"#5D6470\">{}</text>\n",
                px - 6.0,
                y + 3.0,
                short_svg_num(tick_val)
            ));
        }

        let n = items.len().max(1);
        let slot_w = pw / n as f64;
        for (i, (label, val)) in items.iter().enumerate() {
            let sx = px + i as f64 * slot_w;
            if *val == max_v {
                svg.push_str(&format!(
                    "<rect x=\"{:.1}\" y=\"{plot_top:.1}\" width=\"{:.1}\" height=\"{plot_h:.1}\" fill=\"#E3E1D9\" opacity=\"0.72\"/>\n",
                    sx + 1.5,
                    slot_w - 3.0
                ));
            }
            let h = if *val == 0 {
                0.0
            } else {
                ((*val as f64 / max_v as f64) * plot_h).max(3.0)
            };
            let bw = (slot_w - 10.0).clamp(12.0, 28.0);
            let bx = sx + (slot_w - bw) / 2.0;
            let by = plot_bot - h;
            svg.push_str(&format!(
                "<rect x=\"{bx:.1}\" y=\"{by:.1}\" width=\"{bw:.1}\" height=\"{h:.1}\" fill=\"{color}\"/>\n"
            ));
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"var(--font-mono)\" font-size=\"9.5\" font-weight=\"700\" fill=\"#14161A\">{}</text>\n",
                sx + slot_w / 2.0,
                by - 5.0,
                short_svg_num(*val)
            ));
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"var(--font-sans)\" font-size=\"10.5\" font-weight=\"600\" fill=\"#26282C\">{}</text>\n",
                sx + slot_w / 2.0,
                plot_bot + 18.0,
                escape_html(label)
            ));
        }
    }
    svg.push_str("<text x=\"28\" y=\"342\" font-family=\"var(--font-mono)\" font-size=\"10\" fill=\"#5D6470\">SOURCE: kr-delegation-atlas data/build.json · CANDIDATES ARE REVIEW QUEUES ONLY (HUMAN CHECK SEPARATED)</text>\n");
    svg.push_str("</svg>\n");

    // Phone variant: the same three measures as horizontal small multiples.
    let narrow_panels = [
        HBarPanel {
            title: "STATUTES · 중앙 법령".to_string(),
            color: "#2F6A71",
        },
        HBarPanel {
            title: "LEAN 4 · 커널 정리".to_string(),
            color: "#1A3D6B",
        },
        HBarPanel {
            title: "CANDIDATES · 검토 후보".to_string(),
            color: "#C9462D",
        },
    ];
    let narrow_rows: Vec<HBarRow> = data
        .domains
        .iter()
        .map(|d| HBarRow {
            label: short_domain_label(&d.slug).to_string(),
            note: String::new(),
            values: vec![d.statute_count, d.lean_theorem_count, d.candidate_count],
        })
        .collect();
    svg.push_str(&hbar_panels_svg(
        "domain-ledger",
        "8개 분야별 법령, Lean 정리, 검토 후보 가로 막대 도표 (세로 배치)",
        &narrow_panels,
        &narrow_rows,
        PlateWidth::Narrow,
    )?);
    svg.push_str("</figure>\n");
    Ok(svg)
}

fn render_agent_manifest_json(data: &AtlasData) -> String {
    let base = "https://rnlwpql0928-ui.github.io/kr-delegation-atlas";
    let total_statutes = data.statutes.iter().filter(|s| !s.is_stub).count();
    let total_values: usize = data.chains.iter().map(|c| c.dots.len()).sum();
    let total_theorems: usize = data.lean_modules.iter().map(|m| m.theorems.len()).sum();
    let total_human: usize = data.candidates.iter().filter(|c| c.human_checked).count();
    let total_model: usize = data.candidates.iter().filter(|c| c.model_reviewed).count();

    let mut counts = BTreeMap::new();
    counts.insert("domains".into(), Json::Num(data.domains.len().to_string()));
    counts.insert("statutes".into(), Json::Num(total_statutes.to_string()));
    counts.insert("exams".into(), Json::Num(data.exams.len().to_string()));
    counts.insert(
        "ordinance_chains".into(),
        Json::Num(data.ordinance_groups.len().to_string()),
    );
    counts.insert(
        "numeric_bounds_l5".into(),
        Json::Num(data.chains.len().to_string()),
    );
    counts.insert(
        "municipal_values".into(),
        Json::Num(total_values.to_string()),
    );
    counts.insert(
        "lean_modules".into(),
        Json::Num(data.lean_modules.len().to_string()),
    );
    counts.insert(
        "lean_theorems".into(),
        Json::Num(total_theorems.to_string()),
    );
    counts.insert(
        "candidates".into(),
        Json::Num(data.candidates.len().to_string()),
    );
    counts.insert(
        "candidates_human_checked".into(),
        Json::Num(total_human.to_string()),
    );
    counts.insert(
        "candidates_model_reviewed".into(),
        Json::Num(total_model.to_string()),
    );

    let mut endpoints = BTreeMap::new();
    endpoints.insert("llms_txt".into(), Json::Str(format!("{base}/llms.txt")));
    endpoints.insert(
        "llms_full_txt".into(),
        Json::Str(format!("{base}/llms-full.txt")),
    );
    endpoints.insert("openapi".into(), Json::Str(format!("{base}/openapi.json")));
    endpoints.insert(
        "agent_card".into(),
        Json::Str(format!("{base}/.well-known/agent-card.json")),
    );
    endpoints.insert(
        "search_index".into(),
        Json::Str(format!("{base}/api/v1/search-index.json")),
    );
    endpoints.insert(
        "graph".into(),
        Json::Str(format!("{base}/api/v1/graph.json")),
    );
    endpoints.insert(
        "faults".into(),
        Json::Str(format!("{base}/api/v1/faults.json")),
    );
    endpoints.insert(
        "map_json".into(),
        Json::Str(format!("{base}/data/map.json")),
    );
    endpoints.insert(
        "build_provenance".into(),
        Json::Str(format!("{base}/data/build.json")),
    );

    let mut neutrality = BTreeMap::new();
    neutrality.insert("legal_advice".into(), Json::Bool(false));
    neutrality.insert(
        "review_candidates_are_not_verdicts".into(),
        Json::Bool(true),
    );
    neutrality.insert("human_checked_distinguished".into(), Json::Bool(true));

    let mut root = BTreeMap::new();
    root.insert(
        "schema".into(),
        Json::Str("kr-delegation-atlas.agent-manifest.v1".into()),
    );
    root.insert("name".into(), Json::Str(SITE_NAME.into()));
    root.insert("description".into(), Json::Str(SITE_DESC.into()));
    root.insert("base_url".into(), Json::Str(base.into()));
    root.insert(
        "repository".into(),
        Json::Str("https://github.com/rnlwpql0928-ui/kr-delegation-atlas".into()),
    );
    root.insert(
        "sister_unified_atlas".into(),
        Json::Str("https://rnlwpql0928-ui.github.io/kr-law-atlas/".into()),
    );
    root.insert(
        "lean_toolchain".into(),
        Json::Str(data.lean_toolchain.clone()),
    );
    root.insert("neutrality_policy".into(), Json::Obj(neutrality));
    root.insert("counts".into(), Json::Obj(counts));
    root.insert("endpoints".into(), Json::Obj(endpoints));
    let mut s = Json::Obj(root).to_compact_string();
    s.push('\n');
    s
}

fn render_agent_search_index_json(data: &AtlasData) -> String {
    let mut items = Vec::new();
    for d in &data.domains {
        let mut o = BTreeMap::new();
        o.insert("id".into(), Json::Str(format!("domain-{}", d.slug)));
        o.insert("kind".into(), Json::Str("domain".into()));
        o.insert("title".into(), Json::Str(d.label.clone()));
        o.insert("summary".into(), Json::Str(d.description.clone()));
        o.insert(
            "url".into(),
            Json::Str(format!("domains/{}/index.html", d.slug)),
        );
        o.insert("statutes".into(), Json::Num(d.statute_count.to_string()));
        o.insert("chains".into(), Json::Num(d.chain_count.to_string()));
        o.insert(
            "lean_theorems".into(),
            Json::Num(d.lean_theorem_count.to_string()),
        );
        o.insert(
            "candidates".into(),
            Json::Num(d.candidate_count.to_string()),
        );
        items.push(Json::Obj(o));
    }
    for ex in &data.exams {
        let mut o = BTreeMap::new();
        o.insert("id".into(), Json::Str(format!("exam-{}", ex.exam_id)));
        o.insert("kind".into(), Json::Str("exam".into()));
        o.insert("title".into(), Json::Str(ex.exam_name.clone()));
        o.insert("domain".into(), Json::Str(ex.domain.clone()));
        o.insert("scope_unit".into(), Json::Str(ex.scope_unit.clone()));
        o.insert(
            "url".into(),
            Json::Str(format!("domains/{}/index.html", ex.domain)),
        );
        items.push(Json::Obj(o));
    }
    for ch in &data.chains {
        let mut o = BTreeMap::new();
        o.insert("id".into(), Json::Str(format!("chain-{}", ch.chain_id)));
        o.insert("kind".into(), Json::Str("numeric_chain".into()));
        o.insert("domain".into(), Json::Str(ch.domain.clone()));
        o.insert(
            "title".into(),
            Json::Str(format!("{} {}", ch.upper_law_name, ch.key_label)),
        );
        o.insert("bound".into(), Json::Str(ch.op.label(&ch.unit)));
        o.insert("dots_total".into(), Json::Num(ch.dots.len().to_string()));
        o.insert(
            "outside_count".into(),
            Json::Num(ch.outside_count.to_string()),
        );
        o.insert(
            "url".into(),
            Json::Str(format!("chains.html#strip-{}", ch.chain_id)),
        );
        items.push(Json::Obj(o));
    }
    let mut root = BTreeMap::new();
    root.insert(
        "schema".into(),
        Json::Str("kr-delegation-atlas.agent-search-index.v1".into()),
    );
    root.insert("total_items".into(), Json::Num(items.len().to_string()));
    root.insert("items".into(), Json::Arr(items));
    let mut s = Json::Obj(root).to_compact_string();
    s.push('\n');
    s
}

fn render_agent_graph_json(data: &AtlasData) -> String {
    let nodes: Vec<Json> = data
        .domains
        .iter()
        .map(|d| {
            let mut o = BTreeMap::new();
            o.insert("id".into(), Json::Str(format!("domain-{}", d.slug)));
            o.insert("label".into(), Json::Str(d.label.clone()));
            o.insert("statutes".into(), Json::Num(d.statute_count.to_string()));
            o.insert("chains".into(), Json::Num(d.chain_count.to_string()));
            o.insert(
                "lean_theorems".into(),
                Json::Num(d.lean_theorem_count.to_string()),
            );
            o.insert(
                "url".into(),
                Json::Str(format!("domains/{}/index.html", d.slug)),
            );
            Json::Obj(o)
        })
        .collect();
    let mut root = BTreeMap::new();
    root.insert(
        "schema".into(),
        Json::Str("kr-delegation-atlas.agent-graph.v1".into()),
    );
    root.insert(
        "tiers".into(),
        Json::Arr(vec![
            Json::Str("act".into()),
            Json::Str("decree".into()),
            Json::Str("rule_byeolpyo".into()),
            Json::Str("ordinance".into()),
            Json::Str("lean4_kernel".into()),
        ]),
    );
    let mut edges: Vec<Json> = vec![
        ("act", "decree", "delegates_to"),
        ("decree", "rule_byeolpyo", "specifies_table"),
        ("rule_byeolpyo", "ordinance", "delegates_numeric_bound"),
        ("ordinance", "lean4_kernel", "verified_by"),
    ]
    .into_iter()
    .map(|(f, t, k)| {
        let mut e = BTreeMap::new();
        e.insert("from".into(), Json::Str(f.into()));
        e.insert("to".into(), Json::Str(t.into()));
        e.insert("kind".into(), Json::Str(k.into()));
        Json::Obj(e)
    })
    .collect();
    for d in &data.domains {
        let mut e = BTreeMap::new();
        e.insert("from".into(), Json::Str(format!("domain-{}", d.slug)));
        e.insert("to".into(), Json::Str("lean4_kernel".into()));
        e.insert("kind".into(), Json::Str("formalized_in".into()));
        edges.push(Json::Obj(e));
    }
    root.insert("domains".into(), Json::Arr(nodes));
    root.insert("edges".into(), Json::Arr(edges));
    let mut s = Json::Obj(root).to_compact_string();
    s.push('\n');
    s
}

fn render_agent_faults_json(data: &AtlasData) -> String {
    let total_human: usize = data.candidates.iter().filter(|c| c.human_checked).count();
    let total_model: usize = data.candidates.iter().filter(|c| c.model_reviewed).count();
    let verifs: Vec<Json> = data
        .verifications
        .iter()
        .map(|v| {
            let mut o = BTreeMap::new();
            o.insert("track".into(), Json::Str(v.track.clone()));
            o.insert("toolchain".into(), Json::Str(v.lean_toolchain.clone()));
            o.insert(
                "neg_controls_passed".into(),
                Json::Num(v.neg_controls_passed.to_string()),
            );
            o.insert(
                "neg_controls_total".into(),
                Json::Num(v.neg_controls_total.to_string()),
            );
            o.insert(
                "axioms_standard_only".into(),
                Json::Bool(v.axioms_standard_only),
            );
            o.insert(
                "double_build_match".into(),
                Json::Bool(v.double_build_match),
            );
            Json::Obj(o)
        })
        .collect();
    let mut root = BTreeMap::new();
    root.insert(
        "schema".into(),
        Json::Str("kr-delegation-atlas.agent-faults.v1".into()),
    );
    root.insert(
        "neutrality".into(),
        Json::Str("Review candidates only; not legal advice. human_checked and model_reviewed are strictly separated.".into()),
    );
    root.insert(
        "candidates_total".into(),
        Json::Num(data.candidates.len().to_string()),
    );
    root.insert("human_checked".into(), Json::Num(total_human.to_string()));
    root.insert("model_reviewed".into(), Json::Num(total_model.to_string()));
    root.insert("verifications".into(), Json::Arr(verifs));
    let mut s = Json::Obj(root).to_compact_string();
    s.push('\n');
    s
}

fn render_openapi_json() -> String {
    let base = "https://rnlwpql0928-ui.github.io/kr-delegation-atlas";
    let mut info = BTreeMap::new();
    info.insert(
        "title".into(),
        Json::Str("kr-delegation-atlas Static Agent API".into()),
    );
    info.insert("version".into(), Json::Str("1.0.0".into()));
    info.insert(
        "description".into(),
        Json::Str("Read-only static JSON API for Korean 8-domain statutory delegation chains, L5 numeric bounds, HWP decision tables, 17 qualification exam scopes, and Lean 4.35 proofs.".into()),
    );
    let mut srv = BTreeMap::new();
    srv.insert("url".into(), Json::Str(base.into()));

    let mk_op = |op_id: &str, summary: &str| -> Json {
        let mut r200 = BTreeMap::new();
        r200.insert("description".into(), Json::Str("OK".into()));
        let mut resp = BTreeMap::new();
        resp.insert("200".into(), Json::Obj(r200));
        let mut get = BTreeMap::new();
        get.insert("operationId".into(), Json::Str(op_id.into()));
        get.insert("summary".into(), Json::Str(summary.into()));
        get.insert("responses".into(), Json::Obj(resp));
        let mut path = BTreeMap::new();
        path.insert("get".into(), Json::Obj(get));
        Json::Obj(path)
    };
    let mut paths = BTreeMap::new();
    paths.insert(
        "/api/v1/manifest.json".into(),
        mk_op(
            "getManifest",
            "Atlas counts, provenance, and endpoint directory",
        ),
    );
    paths.insert(
        "/api/v1/search-index.json".into(),
        mk_op(
            "getSearchIndex",
            "Flat entity index for 8 domains, 17 exams, and L5 numeric bounds",
        ),
    );
    paths.insert(
        "/api/v1/graph.json".into(),
        mk_op(
            "getDelegationGraph",
            "5-tier statutory delegation hierarchy graph",
        ),
    );
    paths.insert(
        "/api/v1/faults.json".into(),
        mk_op(
            "getFaultsSummary",
            "Lean verification tracks and human/model review candidate split",
        ),
    );
    paths.insert(
        "/data/map.json".into(),
        mk_op(
            "getFullMapJson",
            "Complete article quotes, numeric strip dots, and Lean modules",
        ),
    );

    let mut root = BTreeMap::new();
    root.insert("openapi".into(), Json::Str("3.1.0".into()));
    root.insert("info".into(), Json::Obj(info));
    root.insert("servers".into(), Json::Arr(vec![Json::Obj(srv)]));
    root.insert("paths".into(), Json::Obj(paths));
    let mut s = Json::Obj(root).to_compact_string();
    s.push('\n');
    s
}

fn render_agent_card_json() -> String {
    let base = "https://rnlwpql0928-ui.github.io/kr-delegation-atlas";
    let mut auth = BTreeMap::new();
    auth.insert("type".into(), Json::Str("none".into()));
    let mut caps = BTreeMap::new();
    caps.insert("static_json_api".into(), Json::Bool(true));
    caps.insert("non_js_html_visible".into(), Json::Bool(true));
    caps.insert("lean4_kernel_verified".into(), Json::Bool(true));
    caps.insert("neutrality_enforced".into(), Json::Bool(true));

    let mut sister = BTreeMap::new();
    sister.insert("name".into(), Json::Str("kr-law-atlas".into()));
    sister.insert(
        "url".into(),
        Json::Str(
            "https://rnlwpql0928-ui.github.io/kr-law-atlas/.well-known/agent-card.json".into(),
        ),
    );

    let mut root = BTreeMap::new();
    root.insert("schema".into(), Json::Str("agent-card.v1".into()));
    root.insert("name".into(), Json::Str("kr-delegation-atlas".into()));
    root.insert("display_name".into(), Json::Str(SITE_NAME.into()));
    root.insert("url".into(), Json::Str(base.into()));
    root.insert(
        "documentation_url".into(),
        Json::Str(format!("{base}/llms.txt")),
    );
    root.insert(
        "openapi_url".into(),
        Json::Str(format!("{base}/openapi.json")),
    );
    root.insert(
        "manifest_url".into(),
        Json::Str(format!("{base}/api/v1/manifest.json")),
    );
    root.insert("authentication".into(), Json::Obj(auth));
    root.insert("capabilities".into(), Json::Obj(caps));
    root.insert("sister_agents".into(), Json::Arr(vec![Json::Obj(sister)]));
    let mut s = Json::Obj(root).to_compact_string();
    s.push('\n');
    s
}

fn render_llms_full_txt(data: &AtlasData) -> String {
    let base = "https://rnlwpql0928-ui.github.io/kr-delegation-atlas";
    let mut out = format!(
        "# {SITE_NAME} — Full AI Agent Index\n\n> {SITE_DESC}\n> Base URL: {base}\n> Agent API: `{base}/api/v1/manifest.json` | OpenAPI: `{base}/openapi.json` | Agent Card: `{base}/.well-known/agent-card.json`\n> Unified Sister Atlas: https://rnlwpql0928-ui.github.io/kr-law-atlas/\n\n"
    );
    out.push_str("## 1. 8 Domains\n\n");
    for d in &data.domains {
        out.push_str(&format!(
            "- **{}** (`{}`): {}법령 · {}위임사슬 · {} Lean 정리 · {}후보(사람 확인 {}) — `{base}/domains/{}/index.html`\n",
            d.label,
            d.slug,
            format_usize(d.statute_count),
            format_usize(d.chain_count),
            format_usize(d.lean_theorem_count),
            format_usize(d.candidate_count),
            format_usize(d.human_checked_count),
            d.slug
        ));
    }
    out.push_str("\n## 2. Qualification Exam & Study Scopes\n\n");
    for ex in &data.exams {
        out.push_str(&format!(
            "- **{}** (`{}` / {}): {} — `{base}/domains/{}/index.html`\n",
            ex.exam_name, ex.domain, ex.scope_unit, ex.notice_title, ex.domain
        ));
    }
    out.push_str("\n## 3. L5 Numeric Delegation Bounds\n\n");
    for ch in &data.chains {
        out.push_str(&format!(
            "- **{} {}** (`{}`): 범위 `{}` · 지자체 {}건(범위 밖 {}건) — `{base}/chains.html#strip-{}`\n",
            ch.upper_law_name,
            ch.key_label,
            ch.chain_id,
            ch.op.label(&ch.unit),
            ch.dots.len(),
            ch.outside_count,
            ch.chain_id
        ));
    }
    out
}
