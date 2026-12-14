//! 입력 읽기와 쓰기: T0 법령 묶음 지도(bundle.json)·위임 사슬 표(delegation.csv), T2 후보 파일.
//! 경로는 모두 인자로 받고, 결과 파일에는 실행 폴더 기준 상대 경로만 적는다.

use crate::doc::{load_doc, Doc};
use crate::refs::Level;
use crate::scan::{self, DelegRow, Kind, LawDoc, ScanOut};
use crate::util::{
    csv_field, parse_ymd, pat, read_text, sha256_file, write_atomic, Error, Pat, Result,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const GOV_ROOT: &str = "정부조직법";
pub const DOMAINS: [&str; 2] = ["tax", "customs"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Bundle,
    Scan,
    All,
}

#[derive(Clone, Debug)]
pub struct Opts {
    pub src: PathBuf,
    pub lawgokr: PathBuf,
    pub requests: PathBuf,
    pub as_of: String,
    pub domains_out: Option<PathBuf>,
    pub t2_out: Option<PathBuf>,
    /// 옛 정부조직법 판(`<커밋 sha>.md`)을 모은 폴더. 없으면 staleName을 보지 않는다.
    pub gov_old: Option<PathBuf>,
    /// 법제처 공식 HTML 폴더(`upstream/central_web`). 있으면 `<mst>_<ef_yd>.html`의 SHA-256을 원문 근거로 적는다.
    pub central_web: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct LogRow {
    pub root: String,
    pub ftype: String,
    pub folder: String,
    pub mst: String,
    pub ef_yd: String,
    pub commits: String,
    pub sha: String,
    pub latest_mst: String,
}

#[derive(Clone, Debug)]
pub struct Req {
    pub law_name: String,
    pub mst: String,
    pub ef_yd: String,
    pub kind_name: String,
    pub domain: String,
}

#[derive(Clone, Debug)]
pub struct Info {
    pub row: LogRow,
    pub req: Req,
    pub source_file: String,
}

pub fn read_log(path: &Path) -> Result<Vec<LogRow>> {
    let text = read_text(path)?;
    let mut rows = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let c: Vec<&str> = line.split('\t').map(str::trim).collect();
        if c.len() < 8 {
            return Err(Error::Parse {
                what: format!("asof_log.tsv {}줄", i + 1),
                msg: format!("칸이 8개가 아님({}개)", c.len()),
            });
        }
        rows.push(LogRow {
            root: c[0].to_string(),
            ftype: c[1].to_string(),
            folder: c[2].to_string(),
            mst: c[3].to_string(),
            ef_yd: c[4].to_string(),
            commits: c[5].to_string(),
            sha: c[6].to_string(),
            latest_mst: c[7].to_string(),
        });
    }
    if rows.is_empty() {
        return Err(Error::Parse {
            what: "asof_log.tsv".to_string(),
            msg: "빈 표".to_string(),
        });
    }
    Ok(rows)
}

pub fn read_requests(path: &Path) -> Result<HashMap<String, Req>> {
    let text = read_text(path)?;
    let mut m = HashMap::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let what = format!("요청 파일 {}줄", i + 1);
        let v: Value = serde_json::from_str(line).map_err(|e| Error::Parse {
            what: what.clone(),
            msg: e.to_string(),
        })?;
        if v.get("kind").and_then(Value::as_str) != Some("law") {
            continue;
        }
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let req = Req {
            law_name: s("law_name"),
            mst: s("mst"),
            ef_yd: s("ef_yd"),
            kind_name: s("kind_name"),
            domain: s("domain"),
        };
        if req.mst.is_empty() || req.law_name.is_empty() {
            return Err(Error::Parse {
                what,
                msg: "law_name·mst 없음".to_string(),
            });
        }
        m.insert(req.mst.clone(), req);
    }
    if m.is_empty() {
        return Err(Error::Parse {
            what: "요청 파일".to_string(),
            msg: "kind:law 줄 없음".to_string(),
        });
    }
    Ok(m)
}

fn level_of(ftype: &str) -> Result<Level> {
    match ftype {
        "법률" => Ok(Level::Act),
        "시행령" => Ok(Level::Decree),
        "시행규칙" => Ok(Level::Rule),
        x => Err(Error::Input(format!("파일종류를 모름: {x}"))),
    }
}

/// 법령 파일을 모두 연다. 하나라도 못 열면 멈춘다.
pub fn load_all(
    p: &Pat,
    src: &Path,
    rows: &[LogRow],
    reqs: &HashMap<String, Req>,
    central_web: Option<&Path>,
) -> Result<(Vec<LawDoc>, Vec<Info>, Doc)> {
    let mut laws = Vec::new();
    let mut infos = Vec::new();
    let mut gov: Option<Doc> = None;
    for row in rows {
        let matched = row.sha != "NO_MATCH";
        let rel = if matched {
            format!("asof/{}/{}.md", row.root, row.ftype)
        } else {
            format!("kr/{}/{}.md", row.root, row.ftype)
        };
        let md_path = src.join(&rel);
        let doc = load_doc(p, &md_path, &rel)?;
        if row.root == GOV_ROOT {
            gov = Some(doc);
            continue;
        }
        let req = reqs.get(&row.mst).ok_or_else(|| {
            Error::Input(format!(
                "요청 파일에 mst {} ({} {}) 없음",
                row.mst, row.root, row.ftype
            ))
        })?;
        let level = level_of(&row.ftype)?;
        let node_id = format!("KR:{}:{}:{}", level.code(), doc.meta.law_id, req.ef_yd);
        let (source_ref, source_sha256) = match central_web {
            Some(cw) => {
                let fname = format!("{}_{}.html", req.mst, req.ef_yd);
                let hpath = cw.join(&fname);
                if hpath.is_file() {
                    (
                        format!("upstream/central_web/{fname}"),
                        sha256_file(&hpath)?,
                    )
                } else {
                    (rel.clone(), sha256_file(&md_path)?)
                }
            }
            None => (rel.clone(), sha256_file(&md_path)?),
        };
        laws.push(LawDoc {
            root: row.root.clone(),
            level,
            name: req.law_name.clone(),
            node_id,
            edition_match: matched,
            source_ref,
            source_sha256,
            doc,
        });
        infos.push(Info {
            row: row.clone(),
            req: req.clone(),
            source_file: rel,
        });
    }
    let gov = gov.ok_or_else(|| Error::Input("asof_log.tsv에 정부조직법 줄 없음".to_string()))?;
    let row_msts: HashSet<&str> = rows.iter().map(|r| r.mst.as_str()).collect();
    let mut missing: Vec<&str> = reqs
        .keys()
        .map(|k| k.as_str())
        .filter(|k| !row_msts.contains(k))
        .collect();
    missing.sort_unstable();
    if !missing.is_empty() {
        return Err(Error::Input(format!(
            "asof_log.tsv에 없는 요청 mst: {}",
            missing.join(",")
        )));
    }
    Ok((laws, infos, gov))
}

fn amendments(p: &Pat, src: &Path, row: &LogRow, from: &str, to: &str) -> Value {
    let rel = format!("commits/{}__{}.json", row.root, row.ftype);
    let Ok(text) = read_text(&src.join(&rel)) else {
        return json!({"amendments_note": "커밋 목록 파일 없음"});
    };
    let arr = match serde_json::from_str::<Value>(&text) {
        Ok(Value::Array(a)) => a,
        _ => return json!({"amendments_note": "커밋 목록을 읽지 못함"}),
    };
    let mut list = Vec::new();
    let mut oldest: Option<String> = None;
    for c in &arr {
        let msg = c
            .pointer("/commit/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        let first = msg.lines().next().unwrap_or("");
        let kind = p
            .commit_kind
            .captures(first)
            .and_then(|m| m.get(1))
            .map(|m| m.as_str().to_string())
            .unwrap_or_default();
        let date = p
            .commit_date
            .captures(msg)
            .and_then(|m| m.get(1))
            .map(|m| m.as_str().to_string())
            .or_else(|| {
                c.pointer("/commit/author/date")
                    .and_then(Value::as_str)
                    .map(|s| s.chars().take(10).collect())
            })
            .unwrap_or_default();
        let mst = p
            .commit_mst
            .captures(msg)
            .and_then(|m| m.get(1))
            .map(|m| m.as_str().to_string())
            .unwrap_or_default();
        let older = match &oldest {
            Some(o) => date < *o,
            None => true,
        };
        if older {
            oldest = Some(date.clone());
        }
        if date.as_str() >= from && date.as_str() <= to {
            list.push(json!({"date": date, "mst": mst, "type": kind}));
        }
    }
    let truncated = arr.len() >= 100 && matches!(oldest.as_deref(), Some(o) if o >= from);
    json!({
        "amendments_5y": list.len(),
        "amendments_5y_list": list,
        "amendments_5y_truncated": truncated,
        "commits_fetched": arr.len(),
        "oldest_fetched": oldest,
    })
}

fn load_hier(dir: &Path) -> Result<Vec<(String, Value)>> {
    let rd = std::fs::read_dir(dir).map_err(|e| Error::Io {
        path: dir.display().to_string(),
        msg: e.to_string(),
    })?;
    let mut out = Vec::new();
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().to_string();
        if !name.contains("_hier_") || !name.ends_with(".json") {
            continue;
        }
        let perr = |m: String| Error::Parse {
            what: name.clone(),
            msg: m,
        };
        let text = read_text(&ent.path())?;
        let env: Value = serde_json::from_str(&text).map_err(|e| perr(e.to_string()))?;
        let inner = env
            .pointer("/result/content/0/text")
            .and_then(Value::as_str)
            .ok_or_else(|| perr("result.content[0].text 없음".to_string()))?;
        let v: Value = serde_json::from_str(inner).map_err(|e| perr(e.to_string()))?;
        out.push((name.clone(), v.get("체계").cloned().unwrap_or(Value::Null)));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn find_node<'a>(v: &'a Value, law_id: &str) -> Option<&'a Value> {
    if v.get("법령ID").and_then(Value::as_str) == Some(law_id) {
        return Some(v);
    }
    v.get("하위법령")
        .and_then(Value::as_array)
        .and_then(|arr| arr.iter().find_map(|c| find_node(c, law_id)))
}

fn admrules(hier: &[(String, Value)], root: &str, law_id: &str) -> (Value, Value) {
    let Some((file, tree)) = hier
        .iter()
        .find(|(_, t)| t.get("법령").and_then(Value::as_str) == Some(root))
    else {
        return (
            Value::Null,
            json!(format!(
                "체계도 응답 없음(받은 체계도 {}개 법률 밖)",
                hier.len()
            )),
        );
    };
    match find_node(tree, law_id) {
        Some(n) => (
            n.get("행정규칙").cloned().unwrap_or_else(|| json!([])),
            json!(format!("src/lawgokr/{file}")),
        ),
        None => (
            Value::Null,
            json!(format!("체계도({file})에 같은 법령ID 없음")),
        ),
    }
}

struct BundleCtx<'a> {
    p: &'a Pat,
    src: &'a Path,
    laws: &'a [LawDoc],
    hier: &'a [(String, Value)],
    from: &'a str,
    to: &'a str,
}

fn law_json(cx: &BundleCtx, law: &LawDoc, info: &Info) -> Value {
    let d = &law.doc;
    let node_of = |lv: Level| {
        cx.laws
            .iter()
            .find(|l| l.root == law.root && l.level == lv)
            .map(|l| json!(l.node_id))
            .unwrap_or(Value::Null)
    };
    let parent = match law.level {
        Level::Act => Value::Null,
        Level::Decree => node_of(Level::Act),
        Level::Rule => node_of(Level::Decree),
    };
    let byeol: Vec<_> = d
        .meta
        .attachments
        .iter()
        .filter(|a| a.kind == "별표")
        .collect();
    let byeol_deleted = byeol
        .iter()
        .filter(|a| a.title.trim_start().starts_with("삭제"))
        .count();
    let forms = d
        .meta
        .attachments
        .iter()
        .filter(|a| a.kind == "서식")
        .count();
    let (adm, adm_note) = admrules(cx.hier, &law.root, &d.meta.law_id);
    let am = amendments(cx.p, cx.src, &info.row, cx.from, cx.to);
    let g = |k: &str| am.get(k).cloned().unwrap_or(Value::Null);
    json!({
        "root": law.root,
        "name": law.name,
        "kind": law.level.code(),
        "kind_name": info.req.kind_name,
        "law_id": d.meta.law_id,
        "mst": info.req.mst,
        "ef_yd": info.req.ef_yd,
        "mst_in_file": d.meta.mst,
        "node_id": law.node_id,
        "parent": parent,
        "source_file": info.source_file,
        "edition_match": law.edition_match,
        "articles": d.articles.len(),
        "articles_deleted": d.articles.iter().filter(|a| a.deleted).count(),
        "byeolpyo": byeol.len(),
        "byeolpyo_deleted": byeol_deleted,
        "forms": forms,
        "amendments_5y": g("amendments_5y"),
        "amendments_5y_list": g("amendments_5y_list"),
        "amendments_5y_truncated": g("amendments_5y_truncated"),
        "amendments_note": g("amendments_note"),
        "commits_fetched": g("commits_fetched"),
        "oldest_commit_fetched": g("oldest_fetched"),
        "admrules": adm,
        "admrules_note": adm_note,
    })
}

fn delegation_csv(rows: &[&DelegRow]) -> String {
    let mut s = String::from(
        "상위 node,상위 조,위임 말,하위 법령,하위에서 「법 제N조」를 인용한 조 목록,파일:줄\n",
    );
    for r in rows {
        let citing = r.citing.join(" ");
        let cols = [
            r.upper_node.as_str(),
            r.upper_art.as_str(),
            r.phrase.as_str(),
            r.lower.as_str(),
            citing.as_str(),
            r.at.as_str(),
        ];
        let line: Vec<String> = cols.iter().map(|c| csv_field(c)).collect();
        s.push_str(&line.join(","));
        s.push('\n');
    }
    s
}

fn to_json_text(v: &Value) -> Result<String> {
    serde_json::to_string_pretty(v)
        .map(|mut s| {
            s.push('\n');
            s
        })
        .map_err(|e| Error::Input(format!("JSON 쓰기 오류: {e}")))
}

/// 옛 정부조직법 판을 읽는다. 파일 이름(확장자 뺀 것)이 커밋 sha이고, 공포일자·sha 차례로 놓는다.
/// 결과에 실리는 경로는 넘겨받은 폴더가 아니라 `gov_old/<sha>.md`로 고정한다.
pub fn load_gov_old(p: &Pat, dir: &Path) -> Result<Vec<(String, Doc)>> {
    let io = |e: std::io::Error| Error::Io {
        path: dir.display().to_string(),
        msg: e.to_string(),
    };
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let path = entry.map_err(io)?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let sha = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| {
                Error::Input(format!(
                    "옛 판 파일 이름을 읽을 수 없음: {}",
                    path.display()
                ))
            })?
            .to_string();
        let rel = format!("gov_old/{sha}.md");
        let doc = load_doc(p, &path, &rel)?;
        out.push((sha, doc));
    }
    if out.is_empty() {
        return Err(Error::Input(format!(
            "--gov-old 폴더에 .md 판이 없음: {}",
            dir.display()
        )));
    }
    out.sort_by(|a, b| {
        (a.1.meta.prom_date.as_str(), a.0.as_str())
            .cmp(&(b.1.meta.prom_date.as_str(), b.0.as_str()))
    });
    Ok(out)
}

fn write_t2(dir: &Path, so: &ScanOut, laws: &[LawDoc], as_of: &str) -> Result<()> {
    let mut cands: Vec<&scan::Cand> = so.cands.iter().collect();
    cands.sort_by(|a, b| {
        (a.kind, &a.file, a.line, &a.target).cmp(&(b.kind, &b.file, b.line, &b.target))
    });
    let mut jsonl = String::new();
    let mut csv = String::from(
        "id,kind,family,law,node,file,source_ref,source_sha256,line,quote,target,evidence,method,reviewed\n",
    );
    for c in &cands {
        jsonl.push_str(&c.to_json().to_string());
        jsonl.push('\n');
        let cols = [
            c.id(),
            c.kind.name().to_string(),
            c.kind.family().to_string(),
            c.law.clone(),
            c.node.clone(),
            c.file.clone(),
            c.source_ref.clone(),
            c.source_sha256.clone(),
            c.line.to_string(),
            c.quote.clone(),
            c.target.clone(),
            c.evidence.to_string(),
            "machine".to_string(),
            "false".to_string(),
        ];
        let line: Vec<String> = cols.iter().map(|x| csv_field(x)).collect();
        csv.push_str(&line.join(","));
        csv.push('\n');
    }
    let mut by_kind = serde_json::Map::new();
    for k in Kind::ALL {
        let n = so.cands.iter().filter(|c| c.kind == k).count();
        by_kind.insert(k.name().to_string(), json!(n));
    }
    let mut by_law: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for c in &so.cands {
        *by_law
            .entry(c.law.clone())
            .or_default()
            .entry(c.kind.name().to_string())
            .or_insert(0) += 1;
    }
    let mut by_anchor: BTreeMap<String, usize> = BTreeMap::new();
    for c in &so.cands {
        if let Some(a) = c.evidence.get("anchor").and_then(Value::as_str) {
            *by_anchor
                .entry(format!("{}:{}", c.kind.name(), a))
                .or_insert(0) += 1;
        }
    }
    let unresolved_total: usize = so.unresolved.values().sum();
    let mismatch: Vec<String> = laws
        .iter()
        .filter(|l| !l.edition_match)
        .map(|l| l.doc.rel_path.clone())
        .collect();
    let summary = json!({
        "schema": "law-atlas-pro.taxcus.t2.summary.v1",
        "as_of": as_of,
        "method": "machine",
        "scope_note": "본문만 봄(부칙 절, <개정 …> 같은 꺾쇠 꼬리표, [본조신설 …] 같은 대괄호 꼬리표 제외). 결과는 기계가 찾은 불일치 후보이며 판정이 아니다.",
        "files_scanned": so.files,
        "articles_scanned": so.articles,
        "body_lines_scanned": so.lines,
        "candidates": so.cands.len(),
        "by_kind": by_kind,
        "by_law": by_law,
        "reference_candidates_by_anchor": by_anchor,
        "cites_total": so.cites_total,
        "unresolved": {"total": unresolved_total, "by_reason": so.unresolved},
        "figure_pairs_found": so.figure_pairs,
        "delegation_rows": so.deleg.len(),
        "delegation_lower_missing": so.delegation_lower_missing,
        "staleName_reference": so.stale_ref,
        "node_id_check": {
            "spec": "spec/ids.md",
            "checked": so.node_check.checked,
            "mismatched": so.node_check.mismatched,
            "lower_missing_rows": so.node_check.lower_missing_rows,
        },
        "edition_mismatch_files": mismatch,
    });
    write_atomic(&dir.join("candidates.jsonl"), &jsonl)?;
    write_atomic(&dir.join("candidates.csv"), &csv)?;
    write_atomic(&dir.join("summary.json"), &to_json_text(&summary)?)?;
    Ok(())
}

/// 읽기 → 검사 → 쓰기. 돌려주는 글은 사람이 볼 한 묶음 요약.
pub fn run(opts: &Opts, mode: Mode) -> Result<String> {
    let p = pat()?;
    let (y, m, d) = parse_ymd(&opts.as_of)?;
    let to = format!("{y:04}-{m:02}-{d:02}");
    let from = format!("{:04}-{m:02}-{d:02}", y.saturating_sub(5));
    let rows = read_log(&opts.src.join("asof_log.tsv"))?;
    let reqs = read_requests(&opts.requests)?;
    let (laws, infos, gov) = load_all(p, &opts.src, &rows, &reqs, opts.central_web.as_deref())?;
    let old = match &opts.gov_old {
        Some(dir) => load_gov_old(p, dir)?,
        None => Vec::new(),
    };
    let gr = scan::GovRef::build(p, &gov, &old);
    let so = scan::run(p, &laws, Some(&gr), (y, m, d));
    let mut msg = format!(
        "법령 파일 {}개, 조 {}개, 본문 줄 {}개, 인용 {}건(못 푼 것 {}건), 후보 {}건",
        laws.len(),
        so.articles,
        so.lines,
        so.cites_total,
        so.unresolved.values().sum::<usize>(),
        so.cands.len()
    );
    for k in Kind::ALL {
        let n = so.cands.iter().filter(|c| c.kind == k).count();
        msg.push_str(&format!("\n  {}: {n}", k.name()));
    }
    msg.push_str(&format!(
        "\nstaleName 옛 판 {}개, 옛 판에만 있던 이름 {}개\nnode id 검사 {}개, 어긋남 {}개",
        gr.editions.len(),
        gr.old_only.len(),
        so.node_check.checked,
        so.node_check.mismatched
    ));
    if matches!(mode, Mode::Bundle | Mode::All) {
        let out = opts
            .domains_out
            .as_ref()
            .ok_or_else(|| Error::Input("--domains-out 필요".to_string()))?;
        let hier = load_hier(&opts.lawgokr)?;
        let cx = BundleCtx {
            p,
            src: &opts.src,
            laws: &laws,
            hier: &hier,
            from: &from,
            to: &to,
        };
        let req_file = opts
            .requests
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let mut sources = vec![
            json!({"file": "src/legalize/asof_log.tsv", "role": "법제처 목록 mst·ef_yd와 legalize-kr 판 맞춤(NO_MATCH면 kr 최신판)"}),
            json!({"file": format!("upstream/requests/{req_file}"), "role": "kind:law 줄(law_name·mst·ef_yd·kind_name·domain)"}),
            json!({"file": "src/legalize/asof/<뿌리>/<종류>.md", "role": "조·별표·서식 수와 법령ID(YAML)"}),
            json!({"file": "src/legalize/commits/<뿌리>__<종류>.json", "role": "개정 이력(GitHub 커밋 최근 100개)"}),
        ];
        for (f, _) in &hier {
            sources.push(
                json!({"file": format!("src/lawgokr/{f}"), "role": "법제처 체계도(행정규칙 제목)"}),
            );
        }
        let mut placed = 0usize;
        for domain in DOMAINS {
            let idx: Vec<usize> = (0..laws.len())
                .filter(|&i| infos[i].req.domain == domain)
                .collect();
            placed += idx.len();
            let law_list: Vec<Value> = idx
                .iter()
                .map(|&i| law_json(&cx, &laws[i], &infos[i]))
                .collect();
            let bundle = json!({
                "schema": "law-atlas-pro.taxcus.bundle.v1",
                "as_of": to,
                "domain": domain,
                "laws": law_list,
                "sources": sources,
            });
            let dir = out.join(domain);
            write_atomic(&dir.join("bundle.json"), &to_json_text(&bundle)?)?;
            let set: HashSet<usize> = idx.iter().copied().collect();
            let rows: Vec<&DelegRow> = so.deleg.iter().filter(|r| set.contains(&r.upper)).collect();
            write_atomic(&dir.join("delegation.csv"), &delegation_csv(&rows))?;
            msg.push_str(&format!(
                "\n{domain}: 법령 {}개, 위임 줄 {}개",
                idx.len(),
                rows.len()
            ));
        }
        if placed != laws.len() {
            msg.push_str(&format!(
                "\n도메인이 tax·customs가 아닌 법령 {}개는 묶음에 넣지 않음",
                laws.len() - placed
            ));
        }
    }
    if matches!(mode, Mode::Scan | Mode::All) {
        let dir = opts
            .t2_out
            .as_ref()
            .ok_or_else(|| Error::Input("--t2-out 필요".to_string()))?;
        write_t2(dir, &so, &laws, &to)?;
    }
    Ok(msg)
}
