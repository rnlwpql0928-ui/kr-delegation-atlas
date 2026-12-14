#!/usr/bin/env python3
# rust-exception: platform (Playwright Chromium headless browser E2E runner for rendered DOM and visual verification)

import argparse
import json
import os
import re
import sys
import urllib.parse
import urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright

FORBIDDEN = ["위반이다", "불법이다", "적법하다", "위법이다", "자주 나온다", "100% 커버", "한정 있음: 한정 있음"]


def http_get(url: str) -> tuple[int, str]:
    with urllib.request.urlopen(url, timeout=10) as resp:
        return resp.status, resp.read().decode("utf-8", errors="replace")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--base-url", required=True)
    ap.add_argument("--site-dir", required=True)
    ap.add_argument("--screenshot-dir", default="")
    args = ap.parse_args()

    base = args.base_url.rstrip("/")
    site_dir = Path(args.site_dir)

    routes = ["/", "/robots.txt", "/llms.txt", "/chains.html", "/candidates.html", "/lean.html", "/data/map.json", "/data/build.json"]
    domains_dir = site_dir / "domains"
    if domains_dir.exists():
        for d in sorted(p.name for p in domains_dir.iterdir() if p.is_dir()):
            routes.append(f"/domains/{d}/index.html")

    http_statuses = {}
    for route in routes:
        code, body = http_get(base + route)
        if code != 200:
            raise AssertionError(f"HTTP {code} for {route}")
        for bad in FORBIDDEN:
            if bad in body:
                raise AssertionError(f"forbidden wording '{bad}' found in {route}")
        http_statuses[route] = code

    console_errors: list[str] = []
    page_errors: list[str] = []
    failed_requests: list[str] = []
    screenshots: list[str] = []
    journey: dict[str, object] = {}

    with sync_playwright() as p:
        browser = p.chromium.launch(headless=True)
        context = browser.new_context(viewport={"width": 1440, "height": 900})
        page = context.new_page()

        page.on("console", lambda m: console_errors.append(m.text) if m.type == "error" else None)
        page.on("pageerror", lambda err: page_errors.append(str(err)))
        page.on(
            "response",
            lambda r: failed_requests.append(f"{r.status} {r.url}")
            if r.url.startswith(base) and r.status >= 400
            else None,
        )

        page.goto(base + "/", wait_until="networkidle")

        # Verify internal links and in-page anchors on index
        links = page.eval_on_selector_all(
            "a[href]",
            "els => els.map(e => e.getAttribute('href'))",
        )
        broken_links = []
        checked_urls = set()
        for href in links:
            if not href or href.startswith("https://") or href.startswith("mailto:"):
                continue
            if href.startswith("#"):
                target_id = href[1:]
                exists = page.evaluate("(id) => Boolean(document.getElementById(id))", target_id)
                if not exists:
                    broken_links.append(href)
            else:
                resolved = urllib.parse.urljoin(base + "/", href).split("#")[0]
                if resolved not in checked_urls:
                    checked_urls.add(resolved)
                    st, _ = http_get(resolved)
                    if st != 200:
                        broken_links.append(f"{href} ({st})")
        if broken_links:
            raise AssertionError(f"broken internal links: {broken_links}")
        journey["internal_links_checked"] = len(checked_urls)

        # 1. Domain filter transition
        page.click('[data-filter-domain="housing"]')
        active_dom = page.get_attribute("#filter-status", "data-active-domain")
        assert active_dom == "housing", f"expected housing domain filter, got {active_dom}"
        hidden_non_housing = page.evaluate(
            "() => Array.from(document.querySelectorAll('.map .card[data-domain]')).filter(c => c.getAttribute('data-domain') !== 'housing').every(c => c.hidden)"
        )
        assert hidden_non_housing, "non-housing cards were not hidden by domain filter"
        page.click('[data-filter-domain="all"]')
        assert page.get_attribute("#filter-status", "data-active-domain") == "all"
        journey["domain_filter_ok"] = True

        # 1b. Region filter transition on 자치법규 column
        if page.locator("#region-select").count() == 1:
            page.select_option("#region-select", "6110000")
            seoul_visible = page.evaluate(
                "() => Array.from(document.querySelectorAll('[data-ordin-regions]')).filter(c => !c.hidden).length"
            )
            assert seoul_visible >= 1, "expected >=1 ordinance chain matching Seoul (6110000)"
            page.select_option("#region-select", "all")
            journey["region_filter_seoul_visible"] = seoul_visible

        # 2. Exam-scope overlay transition (공인중개사 with 한정 있음)
        exam_btn = page.locator('[data-exam-id][data-exam-name*="공인중개사"]').first
        assert exam_btn.count() == 1, "공인중개사 exam button missing"
        exam_btn.click()
        assert page.get_attribute("#exam-banner", "data-active") == "true"
        banner_text = page.inner_text("#exam-banner")
        assert "한정 있음" in banner_text, f"expected 한정 있음 in exam banner, got: {banner_text}"
        matched_cards = page.locator('.map .card[data-exam-match="true"]').count()
        dimmed_cards = page.locator(".map .card.is-dim").count()
        assert matched_cards >= 1, "expected at least 1 matched exam card"
        assert dimmed_cards >= 1, "expected dimmed out-of-scope cards"
        journey["exam_overlay_matched"] = matched_cards
        journey["exam_overlay_dimmed"] = dimmed_cards

        if args.screenshot_dir:
            sdir = Path(args.screenshot_dir)
            sdir.mkdir(parents=True, exist_ok=True)
            p_exam = sdir / "index_1440_exam.png"
            page.screenshot(path=str(p_exam), full_page=False)
            screenshots.append(str(p_exam))

        page.click('[data-exam-id="none"]')
        assert page.get_attribute("#exam-banner", "data-active") == "false"

        # 2b. Wave 3 envfood exam overlay check when envfood domain is present
        if (site_dir / "domains" / "envfood" / "index.html").exists():
            ef_exam_btn = page.locator('[data-exam-id][data-exam-name*="대기환경기사"], [data-exam-id][data-exam-name*="식품기사"], [data-exam-id][data-exam-name*="폐기물처리기사"]').first
            assert ef_exam_btn.count() == 1, "expected Wave 3 envfood exam button (대기환경기사/식품기사/폐기물처리기사)"
            ef_exam_btn.click()
            assert page.get_attribute("#exam-banner", "data-active") == "true"
            ef_matched = page.locator('.map .card[data-exam-match="true"]').count()
            assert ef_matched >= 1, "expected >=1 matched envfood exam card"
            journey["envfood_exam_overlay_matched"] = ef_matched
            page.click('[data-exam-id="none"]')
            assert page.get_attribute("#exam-banner", "data-active") == "false"

        # 3. Article selection transition
        initial_node = page.get_attribute("#inspector", "data-selected-node")
        stop_btns = page.locator(".map .stop-btn[data-select-node]")
        assert stop_btns.count() >= 1, "no article stop buttons found"
        picked_node = None
        for i in range(min(stop_btns.count(), 12)):
            btn = stop_btns.nth(i)
            nid = btn.get_attribute("data-select-node")
            if nid and nid != initial_node:
                details = btn.locator("xpath=ancestor::details[1]")
                if details.count() > 0:
                    details.evaluate("d => { d.open = true; }")
                btn.click()
                page.wait_for_function(
                    "(expected) => document.querySelector('#inspector')?.getAttribute('data-selected-node') === expected",
                    arg=nid,
                    timeout=5000,
                )
                picked_node = nid
                break
        assert picked_node is not None, "could not transition to a second article node"
        assert "#a=" in page.url, f"expected #a= URL hash after article select, got {page.url}"
        journey["article_select_node"] = picked_node

        # 4. Numeric Chain Strip selector completeness (84/84), cap disclosure, and dot comparison
        map_data = json.loads((site_dir / "data" / "map.json").read_text(encoding="utf-8"))
        build_data = json.loads((site_dir / "data" / "build.json").read_text(encoding="utf-8"))
        sv = build_data.get("sha_verification", {})
        assert sv.get("verified_scope") == "tracked_repo_files", f"missing tracked_repo_files scope: {sv}"
        assert sv.get("untracked_upstream_scope") == "source_manifest_at_extraction", f"missing untracked scope: {sv}"
        journey["sha_verification_scope_ok"] = True
        sha_hex_re = re.compile(r"^[0-9a-f]{64}$")
        inverted_branch_re = re.compile(r"제\d+의\d+[조항호]")
        for nid, art in map_data.get("articles", {}).items():
            if art.get("quote") and not sha_hex_re.fullmatch(art.get("source_sha256", "")):
                raise AssertionError(f"article {nid} has quote without strict lowercase 64-hex source_sha256")
            if inverted_branch_re.search(art.get("article_label", "")):
                raise AssertionError(f"article {nid} has inverted Korean branch label: {art.get('article_label')}")
        for cid, ch in map_data.get("chains", {}).items():
            dt = ch.get("dots_total")
            ds = ch.get("dots_shown")
            cd = ch.get("dots", [])
            if not isinstance(dt, int) or not isinstance(ds, int) or ds != len(cd) or ds > dt:
                raise AssertionError(f"chain {cid} invalid dots_shown={ds}/dots_total={dt}")
            out_shown = sum(1 for d in cd if d.get("in_range") is False)
            if out_shown != ch.get("outside_count", 0):
                raise AssertionError(f"chain {cid} dropped out-of-range dots: {out_shown} != {ch.get('outside_count')}")

        expected_chains = len(map_data.get("chains", {}))
        chain_opts = page.locator("#chain-select option")
        assert chain_opts.count() == expected_chains, f"expected {expected_chains} chain options, got {chain_opts.count()}"
        journey["chain_select_options"] = chain_opts.count()

        initial_stats = page.inner_text("#strip-stats")
        initial_total = int(page.get_attribute("#numeric-strip", "data-dots-total") or "0")
        initial_shown = int(page.get_attribute("#numeric-strip", "data-dots-shown") or "0")
        if initial_shown < initial_total:
            assert "표시 " in initial_stats and "범위 밖 우선" in initial_stats, f"missing cap disclosure in #strip-stats: {initial_stats}"

        if expected_chains > 45:
            first_cid = chain_opts.nth(0).get_attribute("value")
            late_cid = chain_opts.nth(45).get_attribute("value")
            page.select_option("#chain-select", late_cid)
            page.wait_for_function(
                "(expected) => document.querySelector('#numeric-strip')?.getAttribute('data-chain-id') === expected",
                arg=late_cid,
                timeout=5000,
            )
            page.select_option("#chain-select", first_cid)
            page.wait_for_function(
                "(expected) => document.querySelector('#numeric-strip')?.getAttribute('data-chain-id') === expected",
                arg=first_cid,
                timeout=5000,
            )
            reselected_stats = page.inner_text("#strip-stats")
            reselected_total = int(page.get_attribute("#numeric-strip", "data-dots-total") or "0")
            reselected_shown = int(page.get_attribute("#numeric-strip", "data-dots-shown") or "0")
            if reselected_shown < reselected_total:
                assert "표시 " in reselected_stats and "범위 밖 우선" in reselected_stats, f"missing dynamic cap disclosure: {reselected_stats}"
            journey["chain_select_late_ok"] = True
            journey["strip_cap_disclosure_ok"] = True

        dots = page.locator("#strip-dots .dot-btn")
        assert dots.count() >= 2, f"expected >=2 municipal dots in strip, got {dots.count()}"
        dots.nth(1).click()
        assert dots.nth(1).get_attribute("aria-pressed") == "true"
        ordin_text = page.inner_text("#strip-ordin-quote")
        assert "사람 미확인" in ordin_text, "expected 사람 미확인 in municipal dot detail"
        assert "SHA-256" in ordin_text, "expected SHA-256 in municipal dot detail"
        journey["strip_dots_visible"] = dots.count()

        # 5. Lean Proof View pane transition
        page.click('[data-pane-tab="lean"]')
        assert page.get_attribute("#inspector", "data-active-pane") == "lean"
        assert page.get_attribute('.pane[data-pane="lean"]', "data-focused") == "true"
        lean_pane_text = page.inner_text('.pane[data-pane="lean"]')
        assert "v4.35.0" in lean_pane_text, "expected v4.35.0 in Lean Proof View"
        assert "음성 대조" in lean_pane_text, "expected negative controls in Lean Proof View"
        journey["lean_pane_ok"] = True

        # 6. Provenance separation & neutrality on rendered DOM
        body_text = page.inner_text("body")
        assert "사람 미확인" in body_text
        assert "model_reviewed" in body_text
        for bad in FORBIDDEN:
            assert bad not in body_text, f"forbidden text '{bad}' in rendered DOM"

        # 7. Breakpoint visual checks & horizontal overflow check (1440, 1024, 390)
        overflow_report = {}
        if args.screenshot_dir:
            sdir = Path(args.screenshot_dir)
            sdir.mkdir(parents=True, exist_ok=True)
            page.locator("#sec-map").scroll_into_view_if_needed()
            page.wait_for_timeout(120)
            p_map = sdir / "index_1440_map.png"
            page.screenshot(path=str(p_map), full_page=False)
            screenshots.append(str(p_map))
        page.evaluate("() => window.scrollTo(0, 0)")
        for w, h in [(1440, 900), (1024, 768), (390, 844)]:
            page.set_viewport_size({"width": w, "height": h})
            page.wait_for_timeout(120)
            ov = page.evaluate("() => ({scrollW: document.documentElement.scrollWidth, innerW: window.innerWidth})")
            overflow_report[str(w)] = ov
            assert ov["scrollW"] <= ov["innerW"] + 2, f"horizontal body overflow at {w}px: {ov}"
            if args.screenshot_dir:
                sdir = Path(args.screenshot_dir)
                sdir.mkdir(parents=True, exist_ok=True)
                sp = sdir / f"index_{w}.png"
                page.screenshot(path=str(sp), full_page=False)
                screenshots.append(str(sp))
        journey["breakpoints"] = overflow_report

        # 8. Visit secondary pages and verify 0 errors
        secondary = ["/chains.html", "/candidates.html", "/lean.html", "/domains/housing/index.html"]
        if (site_dir / "domains" / "osh" / "index.html").exists():
            secondary.append("/domains/osh/index.html")
        if (site_dir / "domains" / "envfood" / "index.html").exists():
            secondary.append("/domains/envfood/index.html")
        for sub in secondary:
            page.set_viewport_size({"width": 1440, "height": 900})
            page.goto(base + sub, wait_until="networkidle")
            sub_text = page.inner_text("main")
            assert len(sub_text.strip()) > 100, f"thin main content on {sub}"
            for bad in FORBIDDEN:
                assert bad not in sub_text, f"forbidden text '{bad}' on {sub}"
            if sub == "/candidates.html" and page.locator('[data-filter-domain="osh"]').count() == 1:
                page.click('[data-filter-domain="osh"]')
                page.click('[data-filter-method="all"]')
                osh_pressed = page.get_attribute('[data-filter-domain="osh"]', "aria-pressed")
                assert osh_pressed == "true", "osh domain button lost aria-pressed after method=all"
                non_osh_visible = page.evaluate(
                    "() => Array.from(document.querySelectorAll('.cand-card[data-domain]')).filter(c => !c.hidden && c.getAttribute('data-domain') !== 'osh').length"
                )
                assert non_osh_visible == 0, f"domain x method collision revealed {non_osh_visible} non-osh cards"
                osh_visible_all = page.evaluate(
                    "() => Array.from(document.querySelectorAll('.cand-card[data-domain=\"osh\"]')).filter(c => !c.hidden).length"
                )
                assert osh_visible_all >= 1, "expected >=1 visible osh candidate under domain=osh & method=all"
                page.click('[data-filter-method="proof"]')
                osh_visible_proof = page.evaluate(
                    "() => Array.from(document.querySelectorAll('.cand-card[data-domain]')).filter(c => !c.hidden).length"
                )
                assert osh_visible_proof == 0, f"expected 0 proof-method osh candidates, got {osh_visible_proof}"
                page.click('[data-filter-domain="all"]')
                page.click('[data-filter-method="all"]')
                journey["candidate_domain_x_method_ok"] = True
            if sub == "/lean.html" and page.locator('[aria-labelledby="dt-envfood-upper-numbers"]').count() == 1:
                ef_sec = page.locator('[aria-labelledby="dt-envfood-upper-numbers"]')
                ef_rows = ef_sec.locator("tbody tr").count()
                assert ef_rows == 60, f"expected 60 envfood upper_numbers rows, got {ef_rows}"
                ef_txt = ef_sec.inner_text()
                assert "상위법 기준값" in ef_txt and "범위 안" not in ef_txt
                assert ef_sec.locator(".badge--lean").count() == 0, "upper_numbers must not claim Method::Proof"
                journey["envfood_upper_60_honest_ok"] = True
            if sub == "/lean.html" and page.locator('[aria-labelledby="dt-brokerage-16sido-hwp"]').count() == 1:
                br_sec = page.locator('[aria-labelledby="dt-brokerage-16sido-hwp"]')
                assert br_sec.locator("tbody tr").count() == 16, "expected 16 sido rows in brokerage table"
                br_txt = br_sec.inner_text()
                assert "HWP 추출" in br_txt and "상위 규칙 준용" in br_txt and "범위 안" not in br_txt
                assert br_sec.locator(".badge--lean").count() == 0, "brokerage table must not fabricate Method::Proof"
                journey["brokerage_16sido_honest_ok"] = True
            if sub == "/domains/housing/index.html":
                loaded_pl = page.locator('[data-public-law-status="loaded"]').count()
                stub_pl = page.locator('[data-public-law-status="stub"]').count()
                assert loaded_pl == 4 and stub_pl == 2, f"expected 4 loaded + 2 stub public-law cards, got {loaded_pl}+{stub_pl}"
                assert "도시개발법" in sub_text and "농지법" in sub_text and "아직 싣지 않은 법령" in sub_text and "공고 제2026-117호" in sub_text
                journey["housing_public_law_6_ok"] = True
            if args.screenshot_dir and sub in ("/chains.html", "/domains/housing/index.html"):
                slug = sub.strip("/").replace("/", "_").replace(".html", "")
                sp = Path(args.screenshot_dir) / f"{slug}_1440.png"
                page.screenshot(path=str(sp), full_page=False)
                screenshots.append(str(sp))

        browser.close()

    if console_errors:
        raise AssertionError(f"console errors: {console_errors}")
    if page_errors:
        raise AssertionError(f"page errors: {page_errors}")
    if failed_requests:
        raise AssertionError(f"failed requests: {failed_requests}")

    receipt = {
        "status": "PASS",
        "routes_http_200": len(http_statuses),
        "console_errors": 0,
        "page_errors": 0,
        "failed_requests": 0,
        "broken_links": 0,
        "journey": journey,
        "screenshots": screenshots,
    }
    print(json.dumps(receipt, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
