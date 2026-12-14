use std::collections::BTreeMap;

use crate::json::Json;
use crate::model::AtlasData;

pub const SITE_NAME: &str = "kr-delegation-atlas 법령 학습 지도";
pub const SITE_DESC: &str = "상위법 숫자 범위와 전국 지자체 조례 수치(우선 수집 1,466 / 계획 3,499건 기준)의 Lean 4 커널 증명 대조, 별표 결정표 실행화, 국가자격 시험 범위 연계 2D 학습 지도입니다.";
pub const NOTICE_BANNER: &str = "학습·참고용 실험이며 법률 자문이 아닙니다 · 효력은 관보와 국가법령정보센터 원문에 따릅니다 · 이 화면은 조문·경로·근거와 불일치 후보만 표시합니다 · 출처: 국가법령정보센터 · 큐넷";

pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

pub fn build_grounded_jsonld(page_title: &str, page_desc: &str) -> String {
    let mut site_obj = BTreeMap::new();
    site_obj.insert("@id".to_string(), Json::Str("#site".to_string()));
    site_obj.insert("@type".to_string(), Json::Str("WebSite".to_string()));
    site_obj.insert("name".to_string(), Json::Str(SITE_NAME.to_string()));
    site_obj.insert("description".to_string(), Json::Str(SITE_DESC.to_string()));

    let mut is_part_of_site = BTreeMap::new();
    is_part_of_site.insert("@id".to_string(), Json::Str("#site".to_string()));

    let mut dataset_obj = BTreeMap::new();
    dataset_obj.insert("@id".to_string(), Json::Str("#dataset".to_string()));
    dataset_obj.insert("@type".to_string(), Json::Str("Dataset".to_string()));
    dataset_obj.insert("name".to_string(), Json::Str(SITE_NAME.to_string()));
    dataset_obj.insert("description".to_string(), Json::Str(SITE_DESC.to_string()));
    dataset_obj.insert(
        "license".to_string(),
        Json::Str("https://creativecommons.org/publicdomain/zero/1.0/".to_string()),
    );
    dataset_obj.insert("isPartOf".to_string(), Json::Obj(is_part_of_site.clone()));

    let mut code_obj = BTreeMap::new();
    code_obj.insert("@id".to_string(), Json::Str("#code".to_string()));
    code_obj.insert(
        "@type".to_string(),
        Json::Str("SoftwareSourceCode".to_string()),
    );
    code_obj.insert(
        "name".to_string(),
        Json::Str("kr-delegation-atlas".to_string()),
    );
    code_obj.insert(
        "programmingLanguage".to_string(),
        Json::Str("Rust".to_string()),
    );
    code_obj.insert(
        "license".to_string(),
        Json::Str("https://opensource.org/license/mit".to_string()),
    );
    code_obj.insert("isPartOf".to_string(), Json::Obj(is_part_of_site.clone()));

    let mut about_ds = BTreeMap::new();
    about_ds.insert("@id".to_string(), Json::Str("#dataset".to_string()));

    let mut page_obj = BTreeMap::new();
    page_obj.insert("@id".to_string(), Json::Str("#page".to_string()));
    page_obj.insert("@type".to_string(), Json::Str("WebPage".to_string()));
    page_obj.insert("name".to_string(), Json::Str(page_title.to_string()));
    page_obj.insert("description".to_string(), Json::Str(page_desc.to_string()));
    page_obj.insert("isPartOf".to_string(), Json::Obj(is_part_of_site));
    page_obj.insert("about".to_string(), Json::Obj(about_ds));

    let mut root = BTreeMap::new();
    root.insert(
        "@context".to_string(),
        Json::Str("https://schema.org".to_string()),
    );
    root.insert(
        "@graph".to_string(),
        Json::Arr(vec![
            Json::Obj(site_obj),
            Json::Obj(dataset_obj),
            Json::Obj(code_obj),
            Json::Obj(page_obj),
        ]),
    );
    Json::Obj(root).to_compact_string()
}

pub struct PageShell<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub page_kind: &'a str,
    pub active_nav: &'a str,
    pub rel_prefix: &'a str,
    pub body_html: &'a str,
}

pub fn render_page(shell: &PageShell<'_>, data: &AtlasData) -> String {
    let p = shell.rel_prefix;
    let jsonld = build_grounded_jsonld(shell.title, shell.description);
    let mut nav_links = String::new();
    let top_items = [
        ("map", format!("{p}index.html"), "2D 학습 지도"),
        ("chains", format!("{p}chains.html"), "숫자 사슬 띠"),
        ("candidates", format!("{p}candidates.html"), "불일치 후보"),
        ("lean", format!("{p}lean.html"), "Lean 증명"),
    ];
    for (key, href, label) in top_items {
        let cur = if shell.active_nav == key {
            " aria-current=\"page\""
        } else {
            ""
        };
        nav_links.push_str(&format!(
            "<a href=\"{}\"{}>{}</a>",
            escape_html(&href),
            cur,
            escape_html(label)
        ));
    }
    nav_links.push_str(&format!(
        "<a class=\"nav-ext\" href=\"{p}api/v1/manifest.json\">Agent API</a>\
<a class=\"nav-ext\" href=\"https://rnlwpql0928-ui.github.io/kr-law-atlas/\" target=\"_blank\" rel=\"noopener\">통합 법령 지도 ↗</a>"
    ));

    let mut domain_links = String::new();
    for d in &data.domains {
        let href = format!("{p}domains/{}/index.html", d.slug);
        let cur = if shell.active_nav == d.slug {
            " aria-current=\"page\""
        } else {
            ""
        };
        domain_links.push_str(&format!(
            "<a href=\"{}\"{}>{}</a>",
            escape_html(&href),
            cur,
            escape_html(&d.label)
        ));
    }

    let font_links = "<link rel=\"preconnect\" href=\"https://cdn.jsdelivr.net\" crossorigin>\n\
<link rel=\"preconnect\" href=\"https://fonts.googleapis.com\">\n\
<link rel=\"preconnect\" href=\"https://fonts.gstatic.com\" crossorigin>\n\
<link rel=\"stylesheet\" href=\"https://cdn.jsdelivr.net/gh/orioncactus/pretendard@v1.3.9/dist/web/variable/pretendardvariable-dynamic-subset.min.css\">\n\
<link rel=\"stylesheet\" href=\"https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500;600&family=Space+Grotesk:wght@500;600;700&display=swap\">";

    format!(
        "<!doctype html>\n\
<html lang=\"ko\">\n\
<head>\n\
<meta charset=\"utf-8\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
<title>{title}</title>\n\
<meta name=\"description\" content=\"{desc}\">\n\
<meta name=\"robots\" content=\"index, follow, max-snippet:-1, max-image-preview:large\">\n\
<link rel=\"icon\" href=\"data:,\">\n\
{font_links}\n\
<link rel=\"stylesheet\" href=\"{p}assets/tokens.css\">\n\
<link rel=\"stylesheet\" href=\"{p}assets/components.css\">\n\
<link rel=\"describedby\" type=\"text/markdown\" href=\"{p}llms.txt\">\n\
<link rel=\"alternate\" type=\"text/markdown\" title=\"Full AI Agent Index\" href=\"{p}llms-full.txt\">\n\
<link rel=\"alternate\" type=\"application/json\" title=\"Agent API Manifest\" href=\"{p}api/v1/manifest.json\">\n\
</head>\n\
<body data-page=\"{kind}\" data-map-json=\"{p}data/map.json\">\n\
<a class=\"skip-link\" href=\"#main\">본문으로 건너뛰기</a>\n\
<header class=\"site-header\">\n\
<div class=\"header-inner\">\n\
<a class=\"site-title\" href=\"{p}index.html\"><svg class=\"brand-mark\" width=\"14\" height=\"14\" viewBox=\"0 0 14 14\" aria-hidden=\"true\" focusable=\"false\"><rect x=\"4\" y=\"4\" width=\"10\" height=\"10\" fill=\"#1A3D6B\"/><rect x=\"0\" y=\"0\" width=\"10\" height=\"10\" fill=\"#2F6A71\"/></svg><span>{site_name}</span><span class=\"brand-ver\">2.0</span></a>\n\
<nav class=\"site-nav\" aria-label=\"주 메뉴\">{nav_links}</nav>\n\
</div>\n\
<nav class=\"domain-strip\" aria-label=\"8개 분야 빠른 이동\"><div class=\"domain-strip-inner\"><span class=\"domain-strip-label\">DOMAINS</span>{domain_links}</div></nav>\n\
</header>\n\
<p class=\"notice\"><span class=\"notice-inner\">{notice}</span></p>\n\
<main id=\"main\" class=\"page\">\n\
{body}\n\
<script type=\"application/ld+json\">{jsonld}</script>\n\
</main>\n\
<footer class=\"site-footer\">\n\
<div class=\"footer-inner\">\n\
<span>{site_name}</span>\n\
<span>{site_desc}</span>\n\
<span>출처 <a href=\"https://www.law.go.kr\">국가법령정보센터</a> · <a href=\"https://www.q-net.or.kr\">큐넷</a></span>\n\
<span>자료·증명·문서 <a href=\"https://creativecommons.org/publicdomain/zero/1.0/\">CC0 1.0</a> · Rust 코드 <a href=\"https://opensource.org/license/mit\">MIT</a></span>\n\
<a href=\"{p}llms.txt\">llms.txt</a>\n\
<a href=\"{p}llms-full.txt\">llms-full.txt</a>\n\
<a href=\"{p}openapi.json\">openapi.json</a>\n\
<a href=\"{p}.well-known/agent-card.json\">agent-card</a>\n\
<a href=\"{p}api/v1/manifest.json\">manifest.json</a>\n\
<a href=\"{p}data/build.json\">build.json</a>\n\
</div>\n\
</footer>\n\
<script defer src=\"{p}assets/app.js\"></script>\n\
</body>\n\
</html>\n",
        title = escape_html(shell.title),
        desc = escape_html(shell.description),
        p = escape_html(p),
        kind = escape_html(shell.page_kind),
        site_name = escape_html(SITE_NAME),
        site_desc = escape_html(SITE_DESC),
        nav_links = nav_links,
        domain_links = domain_links,
        notice = escape_html(NOTICE_BANNER),
        body = shell.body_html,
        jsonld = jsonld,
        font_links = font_links,
    )
}
