//! hbundle: legalize-kr 마크다운과 커밋 목록으로 주택 법령 묶음(H0) 지도 숫자를 만든다.
//! 판단은 `parse`의 순수 함수가 하고, 이 파일은 폴더 읽기·조립·원자적 쓰기만 맡는다.
//! 출력에는 입력 경로 인자를 넣지 않는다(폴더·파일 이름만).

#![forbid(unsafe_code)]

pub mod parse;

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use parse::{AnnexCounts, Article, CitationSummary, PhraseHits, Revisions};

pub const USAGE: &str = "사용법: hbundle --legalize <kr 폴더> --commits <커밋 목록 폴더> --since <YYYYMMDD> --out <bundle.json>";

pub const SCHEMA: &str = "hbundle/1";

#[derive(Debug)]
pub enum Error {
    Io {
        path: String,
        source: std::io::Error,
    },
    NotDir {
        path: String,
    },
    NoFrontMatter {
        file: String,
    },
    BadFrontMatter {
        file: String,
        line: String,
    },
    MissingField {
        file: String,
        field: String,
    },
    BadDate {
        file: String,
        value: String,
    },
    UnknownKind {
        file: String,
        value: String,
    },
    EmptyDir {
        path: String,
    },
    Json {
        file: String,
        message: String,
    },
    Usage(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, source } => write!(f, "파일을 읽거나 쓰지 못함 {path}: {source}"),
            Error::NotDir { path } => write!(f, "폴더가 아님: {path}"),
            Error::NoFrontMatter { file } => write!(f, "앞머리(---) 없음: {file}"),
            Error::BadFrontMatter { file, line } => {
                write!(f, "앞머리 줄을 읽지 못함 {file}: {line}")
            }
            Error::MissingField { file, field } => write!(f, "앞머리에 {field} 없음: {file}"),
            Error::BadDate { file, value } => write!(f, "날짜 형식이 잘못됨 {file}: {value:?}"),
            Error::UnknownKind { file, value } => write!(f, "모르는 법령구분 {file}: {value}"),
            Error::EmptyDir { path } => write!(f, "법령 마크다운(.md)이 하나도 없음: {path}"),
            Error::Json { file, message } => write!(f, "JSON 오류 {file}: {message}"),
            Error::Usage(msg) => write!(f, "{msg}\n{USAGE}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub legalize: PathBuf,
    pub commits: PathBuf,
    pub since: String,
    pub out: PathBuf,
}

/// 인자 네 개를 모두 요구한다. 순서는 자유.
pub fn parse_args(args: &[String]) -> Result<Config, Error> {
    let mut legalize = None;
    let mut commits = None;
    let mut since = None;
    let mut out = None;
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let slot = match flag.as_str() {
            "--legalize" => &mut legalize,
            "--commits" => &mut commits,
            "--since" => &mut since,
            "--out" => &mut out,
            other => return Err(Error::Usage(format!("알 수 없는 인자: {other}"))),
        };
        let value = it
            .next()
            .ok_or_else(|| Error::Usage(format!("{flag} 뒤에 값이 없음")))?;
        *slot = Some(value.clone());
    }
    let need = |v: Option<String>, name: &str| {
        v.ok_or_else(|| Error::Usage(format!("{name} 인자가 없음")))
    };
    let legalize = need(legalize, "--legalize")?;
    let commits = need(commits, "--commits")?;
    let since = need(since, "--since")?;
    let out = need(out, "--out")?;
    Ok(Config {
        legalize: PathBuf::from(legalize),
        commits: PathBuf::from(commits),
        since: parse::normalize_date(&since, "--since")?,
        out: PathBuf::from(out),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct LawRecord {
    pub id: String,
    pub folder: String,
    pub file: String,
    #[serde(rename = "제목")]
    pub title: String,
    pub law_id: String,
    pub mst: String,
    #[serde(rename = "법령구분")]
    pub kind: String,
    #[serde(rename = "공포일자")]
    pub promulgated: String,
    #[serde(rename = "공포번호")]
    pub promulgation_no: String,
    #[serde(rename = "시행일자")]
    pub effective: String,
    pub articles_total: usize,
    pub articles_deleted: usize,
    pub articles_empty_body: usize,
    pub articles_live: usize,
    pub articles_deleted_list: Vec<String>,
    pub articles_empty_body_list: Vec<String>,
    pub articles_duplicate_keys: Vec<String>,
    pub has_buchik: bool,
    pub unparsed_heading_lines: Vec<usize>,
    pub annex: AnnexCounts,
    pub commits_file: String,
    pub commits_file_found: bool,
    pub revisions_since: Option<Revisions>,
    pub delegation_phrases: BTreeMap<String, PhraseHits>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChainEntry {
    pub folder: String,
    pub decree_cites_act: CitationSummary,
    pub rule_cites_act: Option<CitationSummary>,
    pub rule_cites_decree: Option<CitationSummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Bundle {
    pub schema: String,
    pub since: String,
    pub folder_count: usize,
    pub file_count: usize,
    pub notes: Vec<String>,
    pub records: Vec<LawRecord>,
    pub delegation_chain: Vec<ChainEntry>,
}

fn io_err(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.display().to_string(),
        source,
    }
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn sorted_entries(dir: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| io_err(dir, e))? {
        out.push(entry.map_err(|e| io_err(dir, e))?.path());
    }
    out.sort();
    Ok(out)
}

fn read_text(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|e| io_err(path, e))
}

fn notes() -> Vec<String> {
    [
        "조문 수는 본칙만 센다: 제목이 `부칙`으로 시작하는 머리 줄(`## 부칙`)부터 파일 끝까지 뺀다.",
        "삭제 조문: 조문 본문의 비어 있지 않은 첫 줄이 `삭제`로 시작하고 그 한 줄뿐인 조문. 항·호 단위 삭제는 세지 않는다.",
        "본문 없는 조문(empty_body): 머리만 있고 본문이 없는 조문. 범위 삭제로 보이며 live에서 뺀다. live = total - deleted - empty_body.",
        "별표 삭제: 첨부 제목이 `삭제`로 시작하거나 `삭제 <`를 담는 것(`&lt;` 엔티티 꼴 포함).",
        "개정 횟수: 커밋 공포일자 >= since. (공포일자, 공포번호)가 같은 커밋은 한 번만 센다. own은 제개정구분이 `타법`으로 시작하지 않는 것.",
        "commits_maybe_truncated: 목록이 정확히 100건이고 가장 오래된 공포일자도 since 이후이면 true(창 전체를 덮지 못했을 수 있음).",
        "위임 문구: 본칙 조문 본문에 문자열이 있으면 그 조문을 문구별로 한 번 센다.",
        "인용 사슬: `법 제N조`·`영 제N조`에서 `법`·`영` 바로 앞 글자가 한글이 아닐 때만 센다. `같은 법 제N조`도 규칙상 세지만 hits_gateun·cited_excluding_gateun으로 따로 보인다.",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

fn load_revisions(path: &Path, since: &str) -> Result<Revisions, Error> {
    let ctx = name_of(path);
    let text = read_text(path)?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| Error::Json {
        file: ctx.clone(),
        message: e.to_string(),
    })?;
    let list = value.as_array().ok_or_else(|| Error::Json {
        file: ctx.clone(),
        message: "최상위가 배열이 아님".to_string(),
    })?;
    let mut infos = Vec::new();
    let mut unparsed = 0usize;
    for (i, entry) in list.iter().enumerate() {
        let msg = entry
            .get("commit")
            .and_then(|c| c.get("message"))
            .and_then(serde_json::Value::as_str);
        let parsed = match msg {
            Some(m) => parse::parse_commit_message(m, &format!("{ctx}#{i}"))?,
            None => None,
        };
        match parsed {
            Some(info) => infos.push(info),
            None => unparsed += 1,
        }
    }
    Ok(parse::summarize_commits(
        &infos,
        list.len(),
        unparsed,
        since,
    ))
}

fn make_record(
    folder: &str,
    file: &str,
    doc: &parse::Document,
    commits_file: String,
    revisions: Option<Revisions>,
    ctx: &str,
) -> Result<LawRecord, Error> {
    let f = &doc.front;
    let kind = f.require("법령구분", ctx)?.trim().to_string();
    let code = parse::kind_code(&kind).ok_or_else(|| Error::UnknownKind {
        file: ctx.to_string(),
        value: kind.clone(),
    })?;
    let law_id = f.require("법령ID", ctx)?.trim().to_string();
    let promulgated = f.require("공포일자", ctx)?.trim().to_string();
    let effective = f.require("시행일자", ctx)?.trim().to_string();
    parse::normalize_date(&promulgated, ctx)?;
    let effective8 = parse::normalize_date(&effective, ctx)?;
    let counts = parse::count_articles(&doc.articles);
    Ok(LawRecord {
        id: format!("KR:{code}:{law_id}:{effective8}"),
        folder: folder.to_string(),
        file: file.to_string(),
        title: f.require("제목", ctx)?.trim().to_string(),
        law_id,
        mst: f.require("법령MST", ctx)?.trim().to_string(),
        kind,
        promulgated,
        promulgation_no: f.require("공포번호", ctx)?.trim().to_string(),
        effective,
        articles_total: counts.total,
        articles_deleted: counts.deleted,
        articles_empty_body: counts.empty_body,
        articles_live: counts.live,
        articles_deleted_list: counts.deleted_list,
        articles_empty_body_list: counts.empty_body_list,
        articles_duplicate_keys: counts.duplicate_keys,
        has_buchik: doc.has_buchik,
        unparsed_heading_lines: doc.unparsed_heading_lines.clone(),
        annex: parse::count_annexes(&f.attachments),
        commits_file_found: revisions.is_some(),
        commits_file,
        revisions_since: revisions,
        delegation_phrases: parse::delegation_phrases(&doc.articles),
    })
}

type FolderArticles = BTreeMap<String, BTreeMap<String, Vec<Article>>>;

fn build_chain(folders: &FolderArticles) -> Vec<ChainEntry> {
    let mut out = Vec::new();
    for (folder, files) in folders {
        let (Some(_act), Some(decree)) = (files.get("법률"), files.get("시행령")) else {
            continue;
        };
        let rule = files.get("시행규칙");
        out.push(ChainEntry {
            folder: folder.clone(),
            decree_cites_act: parse::citation_summary(decree, '법'),
            rule_cites_act: rule.map(|r| parse::citation_summary(r, '법')),
            rule_cites_decree: rule.map(|r| parse::citation_summary(r, '영')),
        });
    }
    out
}

/// `legalize/<폴더>/<파일>.md`와 `commits/<폴더>__<파일이름>.json`을 읽어 묶음을 만든다.
pub fn build_bundle(legalize: &Path, commits: &Path, since: &str) -> Result<Bundle, Error> {
    let since = parse::normalize_date(since, "--since")?;
    if !legalize.is_dir() {
        return Err(Error::NotDir {
            path: legalize.display().to_string(),
        });
    }
    if !commits.is_dir() {
        return Err(Error::NotDir {
            path: commits.display().to_string(),
        });
    }
    let mut records = Vec::new();
    let mut folders: FolderArticles = BTreeMap::new();
    for folder_path in sorted_entries(legalize)? {
        if !folder_path.is_dir() {
            continue;
        }
        let folder = name_of(&folder_path);
        for file_path in sorted_entries(&folder_path)? {
            if file_path.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }
            let file = name_of(&file_path);
            let stem = file.strip_suffix(".md").unwrap_or(&file).to_string();
            let ctx = format!("{folder}/{file}");
            let doc = parse::parse_document(&read_text(&file_path)?, &ctx)?;
            let commits_file = format!("{folder}__{stem}.json");
            let commits_path = commits.join(&commits_file);
            let revisions = if commits_path.is_file() {
                Some(load_revisions(&commits_path, &since)?)
            } else {
                None
            };
            records.push(make_record(
                &folder,
                &file,
                &doc,
                commits_file,
                revisions,
                &ctx,
            )?);
            folders
                .entry(folder.clone())
                .or_default()
                .insert(stem, doc.articles);
        }
    }
    if records.is_empty() {
        return Err(Error::EmptyDir {
            path: legalize.display().to_string(),
        });
    }
    Ok(Bundle {
        schema: SCHEMA.to_string(),
        since,
        folder_count: folders.len(),
        file_count: records.len(),
        notes: notes(),
        delegation_chain: build_chain(&folders),
        records,
    })
}

/// 임시 파일에 쓴 뒤 이름을 바꿔 원자적으로 쓴다.
fn write_atomic(path: &Path, content: &str) -> Result<(), Error> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(p) = parent {
        fs::create_dir_all(p).map_err(|e| io_err(p, e))?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, content).map_err(|e| io_err(&tmp, e))?;
    fs::rename(&tmp, path).map_err(|e| io_err(path, e))
}

/// 묶음을 만들고 `cfg.out`에 JSON으로 쓴다.
pub fn run(cfg: &Config) -> Result<Bundle, Error> {
    let bundle = build_bundle(&cfg.legalize, &cfg.commits, &cfg.since)?;
    let json = serde_json::to_string_pretty(&bundle).map_err(|e| Error::Json {
        file: name_of(&cfg.out),
        message: e.to_string(),
    })?;
    write_atomic(&cfg.out, &json)?;
    Ok(bundle)
}
