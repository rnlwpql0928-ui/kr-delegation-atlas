(function () {
  "use strict";

  var mapDataCache = null;

  function loadMapData() {
    if (mapDataCache) {
      return Promise.resolve(mapDataCache);
    }
    var url = document.body.getAttribute("data-map-json") || "data/map.json";
    return fetch(url)
      .then(function (res) {
        if (!res.ok) {
          throw new Error("HTTP " + res.status);
        }
        return res.json();
      })
      .then(function (data) {
        mapDataCache = data;
        return data;
      });
  }

  function qs(sel, root) {
    return (root || document).querySelector(sel);
  }

  function qsa(sel, root) {
    return Array.prototype.slice.call((root || document).querySelectorAll(sel));
  }

  function clearEl(el) {
    while (el && el.firstChild) {
      el.removeChild(el.firstChild);
    }
  }

  function el(tag, cls, text) {
    var node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text !== undefined && text !== null) node.textContent = String(text);
    return node;
  }

  function isSafeHttpsUrl(u) {
    return typeof u === "string" && /^https:\/\//i.test(u);
  }

  var filterState = {
    domain: "all",
    method: "all",
    region: "all",
  };

  function applyCombinedFilters() {
    var domain = filterState.domain;
    var method = filterState.method;
    var region = filterState.region;

    var mapCards = qsa(".card[data-domain]");
    var candCards = qsa(".cand-card[data-domain]");
    var visibleCount = 0;

    mapCards.forEach(function (c) {
      var d = c.getAttribute("data-domain") || "";
      var show = domain === "all" || d === domain;
      if (show && c.hasAttribute("data-ordin-regions") && region !== "all") {
        var regions = (c.getAttribute("data-ordin-regions") || "").split(",").filter(Boolean);
        show = regions.indexOf(region) >= 0;
      }
      c.hidden = !show;
      if (show) visibleCount += 1;
    });

    candCards.forEach(function (c) {
      var d = c.getAttribute("data-domain") || "";
      var m = c.getAttribute("data-method") || "";
      var show = (domain === "all" || d === domain) && (method === "all" || m === method);
      c.hidden = !show;
      if (show) visibleCount += 1;
    });

    var status = qs("#filter-status");
    if (status) {
      status.setAttribute("data-active-domain", domain);
      status.setAttribute("data-active-method", method);
      if (domain === "all" && method === "all" && region === "all") {
        status.textContent = "전체 표시 중 (" + visibleCount + "건)";
      } else {
        var parts = [];
        var selected = qsa('[data-filter-domain][aria-pressed="true"], [data-filter-method][aria-pressed="true"]');
        selected.forEach(function (button) {
          if ((button.dataset.filterDomain || button.dataset.filterMethod) !== "all") {
            parts.push(button.textContent.trim());
          }
        });
        var regionMenu = qs("#region-select");
        if (region !== "all" && regionMenu) parts.push(regionMenu.selectedOptions[0].textContent);
        status.textContent = parts.join(" · ") + " (" + visibleCount + "건)";
      }
    }
  }

  function initDomainFilters() {
    var btns = qsa("[data-filter-domain]");
    if (!btns.length) return;

    btns.forEach(function (btn) {
      btn.addEventListener("click", function () {
        filterState.domain = btn.getAttribute("data-filter-domain") || "all";
        btns.forEach(function (b) {
          b.setAttribute("aria-pressed", String(b.getAttribute("data-filter-domain") === filterState.domain));
        });
        applyCombinedFilters();
      });
    });
  }

  function initMethodFilters() {
    var btns = qsa("[data-filter-method]");
    if (!btns.length) return;

    btns.forEach(function (btn) {
      btn.addEventListener("click", function () {
        filterState.method = btn.getAttribute("data-filter-method") || "all";
        btns.forEach(function (b) {
          b.setAttribute("aria-pressed", String(b.getAttribute("data-filter-method") === filterState.method));
        });
        applyCombinedFilters();
      });
    });
  }

  function initExamOverlay() {
    var btns = qsa("[data-exam-id]");
    if (!btns.length) return;
    var banner = qs("#exam-banner");

    function applyExam(examId) {
      btns.forEach(function (b) {
        b.setAttribute("aria-pressed", String(b.getAttribute("data-exam-id") === examId));
      });

      var cards = qsa(".map .card[data-exams]");
      var matchedCount = 0;
      cards.forEach(function (card) {
        var list = (card.getAttribute("data-exams") || "").split(",").filter(Boolean);
        if (examId === "none") {
          card.removeAttribute("data-exam-match");
          card.classList.remove("is-dim");
        } else if (list.indexOf(examId) >= 0) {
          card.setAttribute("data-exam-match", "true");
          card.classList.remove("is-dim");
          matchedCount += 1;
        } else {
          card.setAttribute("data-exam-match", "false");
          card.classList.add("is-dim");
        }
      });

      if (!banner) return;
      if (examId === "none") {
        banner.setAttribute("data-active", "false");
        banner.setAttribute("data-exam", "none");
        clearEl(banner);
        banner.appendChild(
          el("p", "", "시험 범위 겹쳐 보기 꺼짐 · 위 시험 단추를 누르면 공고 원문 범위 법령에 테두리가 표시됩니다.")
        );
        return;
      }

      var activeBtn = btns.find(function (b) {
        return b.getAttribute("data-exam-id") === examId;
      });
      banner.setAttribute("data-active", "true");
      banner.setAttribute("data-exam", examId);
      clearEl(banner);

      var head = el("div", "exam-banner-head");
      head.appendChild(el("span", "badge badge--exam", "◆ 시험 범위"));
      head.appendChild(
        el("strong", "", activeBtn ? activeBtn.getAttribute("data-exam-name") || examId : examId)
      );
      if (activeBtn && activeBtn.getAttribute("data-exam-unit")) {
        head.appendChild(el("span", "badge", activeBtn.getAttribute("data-exam-unit")));
      }
      head.appendChild(el("span", "badge", "해당 법령 " + matchedCount + "건"));
      banner.appendChild(head);

      if (activeBtn && activeBtn.getAttribute("data-exam-notice")) {
        var pNotice = el("p", "");
        pNotice.appendChild(document.createTextNode("공고 출처: " + activeBtn.getAttribute("data-exam-notice") + " "));
        var url = activeBtn.getAttribute("data-exam-url");
        if (url && url.indexOf("https://") === 0) {
          var a = el("a", "", url.indexOf("law.go.kr") >= 0 ? "법령 별표 원문 보기" : "공고 원문 보기");
          a.href = url;
          a.target = "_blank";
          a.rel = "noopener noreferrer";
          pNotice.appendChild(a);
        }
        banner.appendChild(pNotice);
      }

      if (activeBtn && activeBtn.getAttribute("data-exam-limits")) {
        var limText = activeBtn.getAttribute("data-exam-limits");
        if (limText) {
          banner.appendChild(el("p", "exam-limit", "한정 있음: " + limText));
        }
      }
    }

    btns.forEach(function (btn) {
      btn.addEventListener("click", function () {
        applyExam(btn.getAttribute("data-exam-id") || "none");
      });
    });
  }

  function renderInspectorArticle(art, data) {
    var titleEl = qs("#insp-title");
    var metaEl = qs("#insp-meta");
    var quoteEl = qs("#insp-quote");
    var linksEl = qs("#insp-links");
    var leanEl = qs("#insp-lean-body");
    var insp = qs("#inspector");
    if (!insp) return;

    insp.setAttribute("data-selected-node", art.id);
    if (titleEl) {
      titleEl.textContent = art.law_name + " " + art.article_label;
    }
    if (metaEl) {
      clearEl(metaEl);
      metaEl.appendChild(el("span", "badge", art.id));
      if (art.ef_yd) {
        metaEl.appendChild(el("span", "badge badge--tier", "시행 " + art.ef_yd));
      }
      if (art.source_sha256) {
        metaEl.appendChild(el("span", "badge", "SHA-256 " + art.source_sha256.slice(0, 12) + "…"));
      }
      if (isSafeHttpsUrl(art.law_url)) {
        var a = el("a", "badge", "국가법령정보센터 원문");
        a.href = art.law_url;
        a.target = "_blank";
        a.rel = "noopener noreferrer";
        metaEl.appendChild(a);
      }
    }
    if (quoteEl) {
      clearEl(quoteEl);
      if (art.quote && art.source_sha256) {
        quoteEl.className = "quote";
        quoteEl.appendChild(document.createTextNode(art.quote));
        var cite = el("cite", "mono-wrap", "근거 ID: " + art.id + " · 원문 SHA-256: " + art.source_sha256);
        quoteEl.appendChild(cite);
      } else {
        quoteEl.className = "quote quote--summary";
        quoteEl.appendChild(el("span", "badge badge--stub", "학습 개념 요약 · 원문 아님"));
        quoteEl.appendChild(
          el("p", "", art.study_summary || "조문 원문 발췌 미수록 · 국가법령정보센터 원문 링크에서 확인합니다.")
        );
        quoteEl.appendChild(el("cite", "mono-wrap", "근거 ID: " + art.id + " · 원문 SHA-256 미수록"));
      }
    }
    if (linksEl) {
      clearEl(linksEl);
      if (art.delegation_links && art.delegation_links.length) {
        art.delegation_links.forEach(function (lk) {
          var li = el("li", "");
          li.appendChild(el("span", "badge badge--range", lk.kind));
          li.appendChild(document.createTextNode(" " + lk.target_label + (lk.detail ? " (" + lk.detail + ")" : "")));
          linksEl.appendChild(li);
        });
      } else {
        linksEl.appendChild(el("li", "muted", "직접 연결된 위임 사슬 요약은 아래 숫자 사슬 띠 또는 분야 쪽에서 확인합니다."));
      }
    }

    if (art.chain_ids && art.chain_ids.length && data && data.chains) {
      var ch = data.chains[art.chain_ids[0]];
      if (ch) {
        renderStrip(ch);
      }
    }

    if (leanEl && data && data.lean_modules) {
      clearEl(leanEl);
      var modNames = art.lean_modules || [];
      if (!modNames.length) {
        leanEl.appendChild(el("p", "muted", "이 조문에 직접 매핑된 Lean 모듈이 아직 없으며 기계 검사·원문 대조 기록만 있습니다."));
      } else {
        modNames.forEach(function (mn) {
          var info = data.lean_modules[mn];
          var box = el("div", "compare-col");
          var top = el("div", "cand-head");
          top.appendChild(el("span", "badge badge--lean", "λ 증명"));
          top.appendChild(el("code", "", mn));
          top.appendChild(el("span", "badge", data.lean_toolchain || "v4.35.0"));
          box.appendChild(top);
          if (info) {
            box.appendChild(
              el(
                "p",
                "muted",
                "파일: " + info.rel_path + " · 정리 " + info.theorems.length + "건 · 금지 토큰 " + info.forbidden_hits + "건"
              )
            );
            if (info.theorems.length) {
              box.appendChild(el("pre", "code-block", info.theorems.slice(0, 12).join("\n")));
            }
          }
          leanEl.appendChild(box);
        });
      }
    }
  }

  function renderStrip(ch) {
    var box = qs("#numeric-strip");
    if (!box) return;
    var dots = ch.dots || [];
    var dotsTotal = typeof ch.dots_total === "number" ? ch.dots_total : dots.length;
    var dotsShown = typeof ch.dots_shown === "number" ? ch.dots_shown : dots.length;
    box.setAttribute("data-chain-id", ch.chain_id);
    box.setAttribute("data-dots-total", String(dotsTotal));
    box.setAttribute("data-dots-shown", String(dotsShown));
    var chainSel = qs("#chain-select");
    if (chainSel && chainSel.value !== ch.chain_id) {
      chainSel.value = ch.chain_id;
    }
    var headTitle = qs("#strip-title");
    var boundBadge = qs("#strip-bound-label");
    var statsEl = qs("#strip-stats");
    var dotsWrap = qs("#strip-dots");
    var upperQ = qs("#strip-upper-quote");
    var ordinQ = qs("#strip-ordin-quote");

    if (headTitle) headTitle.textContent = ch.upper_law_name + " · " + ch.key_label + " (" + ch.chain_id + ")";
    if (boundBadge) boundBadge.textContent = "상위 범위 " + ch.bound_label;
    if (statsEl) {
      var capNote =
        dotsShown < dotsTotal
          ? " · 표시 " + dotsShown + " / 전체 " + dotsTotal + "건 · 범위 밖 우선"
          : "";
      statsEl.textContent =
        "범위 안 " + ch.inside_count + "건 · 범위 밖 후보 " + ch.outside_count + "건" +
        capNote +
        (ch.lean_module ? " · Lean: " + ch.lean_module : "");
    }
    if (upperQ) {
      clearEl(upperQ);
      upperQ.appendChild(el("strong", "", "상위 법령 (" + ch.upper_node_id + ")"));
      var q1 = el("blockquote", "quote", ch.quote);
      q1.appendChild(el("cite", "mono-wrap", "SHA-256: " + ch.source_sha256));
      upperQ.appendChild(q1);
    }
    var markersWrap = qs("#strip-markers");
    if (markersWrap) {
      clearEl(markersWrap);
      var laneTops = [28, 50, 72];
      dots.forEach(function (d, idx) {
        var m = el(
          "span",
          "strip-marker " + (d.in_range ? "strip-marker--in" : "strip-marker--out"),
          d.in_range ? "●" : "▲"
        );
        m.style.left = d.pct + "%";
        m.style.top = laneTops[idx % laneTops.length] + "%";
        m.setAttribute("aria-hidden", "true");
        markersWrap.appendChild(m);
      });
    }
    if (dotsWrap) {
      clearEl(dotsWrap);
      dots.forEach(function (d, idx) {
        var glyph = d.in_range ? "●" : "▲";
        var b = el(
          "button",
          "dot-btn " + (d.in_range ? "dot-btn--in" : "dot-btn--out"),
          glyph + " " + d.lg_name + " · " + d.value_label
        );
        b.type = "button";
        b.setAttribute("aria-label", d.lg_name + " " + d.value_label + (d.in_range ? " 범위 안" : " 범위 밖 후보"));
        b.setAttribute("title", d.lg_name + " · " + d.value_label);
        b.setAttribute("aria-pressed", String(idx === 0));
        b.addEventListener("click", function () {
          qsa(".dot-btn", dotsWrap).forEach(function (x) {
            x.setAttribute("aria-pressed", "false");
          });
          b.setAttribute("aria-pressed", "true");
          renderOrdinDot(ordinQ, d);
        });
        dotsWrap.appendChild(b);
      });
      if (ordinQ) {
        if (dots.length) {
          renderOrdinDot(ordinQ, dots[0]);
        } else {
          clearEl(ordinQ);
          ordinQ.removeAttribute("data-selected-ordin");
          ordinQ.appendChild(el("p", "muted", "추출된 조례 값이 아직 없거나 미검사 상태입니다."));
        }
      }
    }
  }

  function renderOrdinDot(targetEl, dot) {
    if (!targetEl || !dot) return;
    targetEl.setAttribute("data-selected-ordin", dot.site || dot.ordin_doc_id);
    clearEl(targetEl);
    var head = el("div", "cand-head");
    head.appendChild(el("strong", "", dot.lg_name + " · " + dot.value_label));
    head.appendChild(
      el(
        "span",
        "badge " + (dot.in_range ? "badge--range" : "badge--review"),
        dot.in_range ? "● 범위 안" : "▲ 범위 밖 후보"
      )
    );
    head.appendChild(el("span", "badge badge--human-no", "사람 미확인"));
    targetEl.appendChild(head);
    var q = el("blockquote", "quote", dot.quote);
    q.appendChild(
      el(
        "cite",
        "mono-wrap",
        "조례 ID: " + dot.site + " · quote SHA-256: " + dot.quote_sha256
      )
    );
    targetEl.appendChild(q);
    if (isSafeHttpsUrl(dot.law_url)) {
      var link = el("a", "", "국가법령정보센터 자치법규 원문");
      link.href = dot.law_url;
      link.target = "_blank";
      link.rel = "noopener noreferrer";
      targetEl.appendChild(link);
    }
  }

  function initArticleAndStripSelection() {
    var stopBtns = qsa("[data-select-node]");
    stopBtns.forEach(function (btn) {
      btn.addEventListener("click", function () {
        var nid = btn.getAttribute("data-select-node");
        stopBtns.forEach(function (b) {
          b.setAttribute("data-selected", String(b === btn));
        });
        loadMapData().then(function (data) {
          var art = data.articles && data.articles[nid];
          if (art) {
            renderInspectorArticle(art, data);
            try {
              history.replaceState(null, "", "#a=" + encodeURIComponent(nid));
            } catch (_) {}
          }
        });
      });
    });

    var chainSel = qs("#chain-select");
    if (chainSel) {
      chainSel.addEventListener("change", function () {
        var cid = chainSel.value;
        loadMapData().then(function (data) {
          var ch = data.chains && data.chains[cid];
          if (ch) renderStrip(ch);
        });
      });
    }

    qsa(".strip-dots .dot-btn[data-dot-quote]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var wrap = btn.closest(".strip-box");
        if (!wrap) return;
        qsa(".dot-btn", wrap).forEach(function (x) {
          x.setAttribute("aria-pressed", "false");
        });
        btn.setAttribute("aria-pressed", "true");
        var out = qs("[data-dot-detail]", wrap);
        if (out) {
          renderOrdinDot(out, {
            lg_name: btn.getAttribute("data-dot-lg") || "",
            value_label: btn.getAttribute("data-dot-val") || "",
            in_range: btn.getAttribute("data-dot-in") === "true",
            quote: btn.getAttribute("data-dot-quote") || "",
            site: btn.getAttribute("data-dot-site") || "",
            quote_sha256: btn.getAttribute("data-dot-sha") || "",
            law_url: btn.getAttribute("data-dot-url") || "",
          });
        }
      });
    });
  }

  function initInspectorTabs() {
    var tabs = qsa("[data-pane-tab]");
    var insp = qs("#inspector");
    if (!tabs.length || !insp) return;

    tabs.forEach(function (tab) {
      tab.addEventListener("click", function () {
        var target = tab.getAttribute("data-pane-tab");
        insp.setAttribute("data-active-pane", target);
        tabs.forEach(function (t) {
          t.setAttribute("aria-selected", String(t === tab));
        });
        qsa(".pane[data-pane]", insp).forEach(function (pane) {
          pane.setAttribute("data-focused", String(pane.getAttribute("data-pane") === target));
        });
      });
    });
  }

  function initRegionFilter() {
    var sel = qs("#region-select");
    if (!sel) return;
    sel.addEventListener("change", function () {
      filterState.region = sel.value || "all";
      applyCombinedFilters();
    });
  }

  document.addEventListener("DOMContentLoaded", function () {
    var status = qs("#filter-status");
    if (status) status.setAttribute("role", "status");
    initDomainFilters();
    initMethodFilters();
    initExamOverlay();
    initArticleAndStripSelection();
    initInspectorTabs();
    initRegionFilter();
  });
})();
