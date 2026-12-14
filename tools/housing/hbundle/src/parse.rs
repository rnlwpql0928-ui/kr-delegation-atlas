//! 순수 해석 함수 모음: 앞머리(front matter), 조문, 위임 문구, 인용, 커밋 메시지.
//! 파일·시계·네트워크를 만지지 않는다. 한글은 바이트 위치를 계산해 자르지 않고
//! `char_indices`·`strip_prefix`로만 다룬다.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::Error;

/// 조문 단위로 세는 위임 문구(조문마다 문구별로 한 번만 센다).
pub const DELEGATION_PHRASES: [&str; 6] = [
    "대통령령으로 정하",
    "국토교통부령으로 정하",
    "총리령으로 정하",
    "조례로 정하",
    "고시하",
    "별표",
];

/// GitHub 커밋 목록 API 한 쪽의 최대 건수. 이 건수와 같으면 잘렸을 수 있다.
pub const GITHUB_PAGE_SIZE: usize = 100;

/// 커밋 첫 줄에서 제개정구분을 못 찾았을 때 쓰는 이름.
pub const UNKNOWN_KIND: &str = "미상";

/// 첨부파일(별표·서식) 한 건.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attachment {
    pub kind: String,
    pub number: String,
    pub branch: String,
    pub title: String,
}

/// 앞머리 해석 결과. 최상위 스칼라 값과 첨부파일 목록만 쓴다.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrontMatter {
    pub fields: BTreeMap<String, String>,
    pub attachments: Vec<Attachment>,
}

impl FrontMatter {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields.get(key).map(String::as_str)
    }

    /// 비어 있지 않은 값을 요구한다. 없으면 파일 이름을 담은 오류.
    pub fn require(&self, key: &str, ctx: &str) -> Result<&str, Error> {
        match self.get(key) {
            Some(v) if !v.trim().is_empty() => Ok(v),
            _ => Err(Error::MissingField {
                file: ctx.to_string(),
                field: key.to_string(),
            }),
        }
    }
}

/// 본칙 조문 하나. `key`는 "12" 또는 "12의3".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Article {
    pub key: String,
    pub title: Option<String>,
    pub body: String,
    pub line: usize,
}

impl Article {
    pub fn label(&self) -> String {
        label_of(&self.key)
    }
}

/// 조문 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArticleState {
    Live,
    Deleted,
    EmptyBody,
}

/// 마크다운 문서 한 개의 해석 결과(본칙만).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub front: FrontMatter,
    pub articles: Vec<Article>,
    pub has_buchik: bool,
    pub unparsed_heading_lines: Vec<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ArticleCounts {
    pub total: usize,
    pub deleted: usize,
    pub empty_body: usize,
    pub live: usize,
    pub deleted_list: Vec<String>,
    pub empty_body_list: Vec<String>,
    pub duplicate_keys: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct AnnexCounts {
    pub byeolpyo_total: usize,
    pub byeolpyo_live: usize,
    pub byeolpyo_deleted: usize,
    pub seosik: usize,
    pub seosik_deleted: usize,
    pub other: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PhraseHits {
    pub count: usize,
    pub articles: Vec<String>,
}

/// 커밋 메시지 한 건의 해석 결과. `date`는 YYYYMMDD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitInfo {
    pub kind: String,
    pub date: String,
    pub number: Option<String>,
    pub mst: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Revisions {
    pub commits_listed: usize,
    pub commits_unparsed: usize,
    pub commits_oldest_date: Option<String>,
    pub commits_newest_date: Option<String>,
    pub commits_maybe_truncated: bool,
    pub commits_in_window: usize,
    pub duplicate_commits_in_window: usize,
    pub total: usize,
    pub own: usize,
    pub by_kind: BTreeMap<String, usize>,
}

/// `법 제N조`·`영 제N조` 인용 한 건.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    pub key: String,
    pub num: u64,
    pub branch: u64,
    pub gateun: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CitationSummary {
    pub token: String,
    pub articles_scanned: usize,
    pub articles_citing: usize,
    pub articles_citing_excluding_gateun: usize,
    pub hits_total: usize,
    pub hits_gateun: usize,
    pub cited_distinct: usize,
    pub cited: Vec<String>,
    pub cited_excluding_gateun: Vec<String>,
}

/// "12의3" -> "제12조의3", "40" -> "제40조".
pub fn label_of(key: &str) -> String {
    match key.split_once('의') {
        Some((num, branch)) => format!("제{num}조의{branch}"),
        None => format!("제{key}조"),
    }
}

/// 문자열 앞쪽의 ASCII 숫자와 나머지로 나눈다.
fn take_digits(s: &str) -> (&str, &str) {
    let end = s
        .char_indices()
        .find(|(_, c)| !c.is_ascii_digit())
        .map(|(i, _)| i)
        .unwrap_or(s.len());
    s.split_at(end)
}

fn is_hangul(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c)
        || ('\u{1100}'..='\u{11FF}').contains(&c)
        || ('\u{3130}'..='\u{318F}').contains(&c)
}

/// 날짜를 YYYYMMDD로 바꾼다. 받는 꼴: YYYY-MM-DD(월·일 한 자리 허용), YYYYMMDD.
pub fn normalize_date(value: &str, ctx: &str) -> Result<String, Error> {
    let bad = || Error::BadDate {
        file: ctx.to_string(),
        value: value.to_string(),
    };
    let v = value.trim();
    let (y, m, d) = if v.contains('-') {
        let parts: Vec<&str> = v.split('-').collect();
        if parts.len() != 3 {
            return Err(bad());
        }
        (parts[0], parts[1], parts[2])
    } else if v.len() == 8 && v.is_ascii() {
        (&v[0..4], &v[4..6], &v[6..8])
    } else {
        return Err(bad());
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !(digits(y) && digits(m) && digits(d)) || y.len() != 4 || m.len() > 2 || d.len() > 2 {
        return Err(bad());
    }
    let yy: u32 = y.parse().map_err(|_| bad())?;
    let mm: u32 = m.parse().map_err(|_| bad())?;
    let dd: u32 = d.parse().map_err(|_| bad())?;
    if !(1900..=2100).contains(&yy) || !(1..=12).contains(&mm) || !(1..=31).contains(&dd) {
        return Err(bad());
    }
    Ok(format!("{yy:04}{mm:02}{dd:02}"))
}

/// 법령구분 -> id 종류. 모르면 None.
pub fn kind_code(kind: &str) -> Option<&'static str> {
    match kind.trim() {
        "법률" => Some("act"),
        "대통령령" => Some("decree"),
        "총리령" => Some("rule"),
        k if k.ends_with("부령") => Some("rule"),
        _ => None,
    }
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    if let Some(inner) = v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        return inner.replace("''", "'");
    }
    if let Some(inner) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return inner.replace("\\\"", "\"");
    }
    v.to_string()
}

fn decode_entities(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

fn split_kv(s: &str) -> Option<(String, String)> {
    if let Some((k, v)) = s.split_once(": ") {
        return Some((k.trim().to_string(), unquote(v)));
    }
    s.trim_end()
        .strip_suffix(':')
        .map(|k| (k.trim().to_string(), String::new()))
}

/// 앞머리와 본문을 나눈다. 첫 줄이 `---`가 아니거나 닫는 `---`가 없으면 오류.
pub fn split_front_matter<'a>(text: &'a str, ctx: &str) -> Result<(&'a str, &'a str), Error> {
    let missing = || Error::NoFrontMatter {
        file: ctx.to_string(),
    };
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
        .ok_or_else(missing)?;
    let mut offset = 0usize;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            // 줄 단위로 더한 길이라 항상 글자 경계다.
            let (front, after) = rest.split_at(offset);
            let body = after.strip_prefix(line).unwrap_or(after);
            return Ok((front, body));
        }
        offset += line.len();
    }
    Err(missing())
}

fn flush_item(
    out: &mut FrontMatter,
    list_key: Option<&str>,
    item: Option<BTreeMap<String, String>>,
) {
    if let (Some("첨부파일"), Some(item)) = (list_key, item) {
        let take = |k: &str| item.get(k).cloned().unwrap_or_default();
        out.attachments.push(Attachment {
            kind: take("별표구분"),
            number: take("별표번호"),
            branch: take("별표가지번호"),
            title: decode_entities(&take("제목")),
        });
    }
}

/// legalize-kr가 쓰는 좁은 YAML 꼴만 읽는다: `키: 값`, `키:` 뒤 목록,
/// `- 키: 값`/`  키: 값` 항목, `- 값` 스칼라 항목.
pub fn parse_front_matter(fm: &str, ctx: &str) -> Result<FrontMatter, Error> {
    let mut out = FrontMatter::default();
    let mut list_key: Option<String> = None;
    let mut item: Option<BTreeMap<String, String>> = None;
    for raw in fm.lines() {
        let line = raw.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("- ") {
            flush_item(&mut out, list_key.as_deref(), item.take());
            match split_kv(rest) {
                Some((k, v)) => {
                    let mut m = BTreeMap::new();
                    m.insert(k, v);
                    item = Some(m);
                }
                None => {
                    if let Some(key) = list_key.as_deref() {
                        let slot = out.fields.entry(key.to_string()).or_default();
                        if !slot.is_empty() {
                            slot.push_str(", ");
                        }
                        slot.push_str(&unquote(rest));
                    }
                }
            }
            continue;
        }
        if line.starts_with(' ') {
            if let (Some(m), Some((k, v))) = (item.as_mut(), split_kv(line.trim_start())) {
                m.insert(k, v);
            }
            continue;
        }
        flush_item(&mut out, list_key.as_deref(), item.take());
        let (k, v) = split_kv(line).ok_or_else(|| Error::BadFrontMatter {
            file: ctx.to_string(),
            line: line.to_string(),
        })?;
        list_key = if v.is_empty() { Some(k.clone()) } else { None };
        out.fields.insert(k, v);
    }
    flush_item(&mut out, list_key.as_deref(), item.take());
    Ok(out)
}

/// `##### 제12조의3 (제목)` 꼴 조문 머리를 읽는다. 아니면 None.
pub fn parse_heading(line: &str) -> Option<(String, Option<String>)> {
    let rest = line.trim_end().strip_prefix("##### 제")?;
    let (num, rest) = take_digits(rest);
    if num.is_empty() {
        return None;
    }
    let rest = rest.strip_prefix('조')?;
    let (key, rest) = match rest.strip_prefix('의') {
        Some(r) => {
            let (branch, r2) = take_digits(r);
            if branch.is_empty() {
                return None;
            }
            (format!("{num}의{branch}"), r2)
        }
        None => (num.to_string(), rest),
    };
    let rest = rest.trim();
    if rest.is_empty() {
        return Some((key, None));
    }
    let title = rest.strip_prefix('(').and_then(|r| r.strip_suffix(')'))?;
    Some((key, Some(title.trim().to_string())))
}

/// `## 부칙`처럼 제목 글이 `부칙`으로 시작하는 머리 줄.
pub fn is_buchik_heading(line: &str) -> bool {
    line.starts_with('#') && line.trim_start_matches('#').trim().starts_with("부칙")
}

/// 본문에서 본칙 조문만 뽑는다. `first_line`은 본문 첫 줄의 파일 안 줄 번호(1부터).
pub fn parse_articles(body: &str, first_line: usize) -> (Vec<Article>, bool, Vec<usize>) {
    let mut articles = Vec::new();
    let mut unparsed = Vec::new();
    let mut current: Option<Article> = None;
    let mut has_buchik = false;
    for (i, line) in body.lines().enumerate() {
        let lineno = first_line + i;
        if is_buchik_heading(line) {
            has_buchik = true;
            break;
        }
        if line.starts_with('#') {
            if let Some(a) = current.take() {
                articles.push(a);
            }
            if line.starts_with("#####") {
                match parse_heading(line) {
                    Some((key, title)) => {
                        current = Some(Article {
                            key,
                            title,
                            body: String::new(),
                            line: lineno,
                        });
                    }
                    None => unparsed.push(lineno),
                }
            }
            continue;
        }
        if let Some(a) = current.as_mut() {
            if !a.body.is_empty() || !line.trim().is_empty() {
                a.body.push_str(line);
                a.body.push('\n');
            }
        }
    }
    if let Some(a) = current.take() {
        articles.push(a);
    }
    (articles, has_buchik, unparsed)
}

/// 마크다운 한 개를 해석한다. `ctx`는 오류에 넣을 "폴더/파일" 이름.
pub fn parse_document(text: &str, ctx: &str) -> Result<Document, Error> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (fm, body) = split_front_matter(text, ctx)?;
    let front = parse_front_matter(fm, ctx)?;
    let first_line = text
        .matches('\n')
        .count()
        .saturating_sub(body.matches('\n').count())
        + 1;
    let (articles, has_buchik, unparsed_heading_lines) = parse_articles(body, first_line);
    Ok(Document {
        front,
        articles,
        has_buchik,
        unparsed_heading_lines,
    })
}

/// 삭제 판정: 비어 있지 않은 첫 줄이 `삭제`로 시작하고 그 한 줄뿐이면 삭제 조문.
/// 본문이 아예 없으면 EmptyBody. 항·호 단위 삭제(`**③** 삭제`)는 Live로 남는다.
pub fn article_state(a: &Article) -> ArticleState {
    let mut lines = a.body.lines().map(str::trim).filter(|l| !l.is_empty());
    match lines.next() {
        None => ArticleState::EmptyBody,
        Some(first) if first.starts_with("삭제") && lines.next().is_none() => {
            ArticleState::Deleted
        }
        Some(_) => ArticleState::Live,
    }
}

pub fn count_articles(articles: &[Article]) -> ArticleCounts {
    let mut c = ArticleCounts {
        total: articles.len(),
        ..ArticleCounts::default()
    };
    let mut seen = BTreeSet::new();
    for a in articles {
        if !seen.insert(a.key.clone()) {
            c.duplicate_keys.push(a.label());
        }
        match article_state(a) {
            ArticleState::Deleted => {
                c.deleted += 1;
                c.deleted_list.push(a.label());
            }
            ArticleState::EmptyBody => {
                c.empty_body += 1;
                c.empty_body_list.push(a.label());
            }
            ArticleState::Live => c.live += 1,
        }
    }
    c
}

/// 첨부 제목이 삭제 표시인지: `삭제`로 시작하거나 `삭제 <`(엔티티 꼴 포함)를 담는다.
pub fn is_deleted_title(title: &str) -> bool {
    let t = title.trim();
    t.starts_with("삭제") || t.contains("삭제 <") || t.contains("삭제 &lt;")
}

pub fn count_annexes(attachments: &[Attachment]) -> AnnexCounts {
    let mut c = AnnexCounts::default();
    for a in attachments {
        let deleted = is_deleted_title(&a.title);
        match a.kind.trim() {
            "별표" => {
                c.byeolpyo_total += 1;
                if deleted {
                    c.byeolpyo_deleted += 1;
                } else {
                    c.byeolpyo_live += 1;
                }
            }
            "서식" => {
                c.seosik += 1;
                if deleted {
                    c.seosik_deleted += 1;
                }
            }
            _ => c.other += 1,
        }
    }
    c
}

/// 위임 문구별로 그 문구를 담은 본칙 조문 목록을 낸다(조문마다 한 번).
pub fn delegation_phrases(articles: &[Article]) -> BTreeMap<String, PhraseHits> {
    let mut map = BTreeMap::new();
    for phrase in DELEGATION_PHRASES {
        let list: Vec<String> = articles
            .iter()
            .filter(|a| a.body.contains(phrase))
            .map(Article::label)
            .collect();
        map.insert(
            phrase.to_string(),
            PhraseHits {
                count: list.len(),
                articles: list,
            },
        );
    }
    map
}

/// `marker 제N조(의M)` 인용을 찾는다. `marker` 바로 앞 글자가 한글이면 다른 낱말의
/// 일부(예: `건축법 제`)라서 세지 않는다. 앞이 `같은 `이면 `gateun`을 켠다.
pub fn find_citations(text: &str, marker: char) -> Vec<Citation> {
    let mut out = Vec::new();
    let mut prev: Option<char> = None;
    for (i, c) in text.char_indices() {
        if c == marker && !matches!(prev, Some(p) if is_hangul(p)) {
            let (before, from_marker) = text.split_at(i);
            let after = from_marker.strip_prefix(marker).unwrap_or(from_marker);
            if let Some(rest) = after.strip_prefix(" 제") {
                let (num, rest2) = take_digits(rest);
                if let (false, Some(rest3)) = (num.is_empty(), rest2.strip_prefix('조')) {
                    let branch = match rest3.strip_prefix('의') {
                        Some(r) => take_digits(r).0,
                        None => "",
                    };
                    let key = if branch.is_empty() {
                        num.to_string()
                    } else {
                        format!("{num}의{branch}")
                    };
                    out.push(Citation {
                        key,
                        num: num.parse().unwrap_or(u64::MAX),
                        branch: if branch.is_empty() {
                            0
                        } else {
                            branch.parse().unwrap_or(u64::MAX)
                        },
                        gateun: before.ends_with("같은 "),
                    });
                }
            }
        }
        prev = Some(c);
    }
    out
}

/// 살아 있는 본칙 조문에서 `marker 제N조` 인용을 모은다.
pub fn citation_summary(articles: &[Article], marker: char) -> CitationSummary {
    let mut s = CitationSummary {
        token: format!("{marker} 제N조"),
        ..CitationSummary::default()
    };
    let mut cited: BTreeMap<(u64, u64), String> = BTreeMap::new();
    let mut cited_plain: BTreeMap<(u64, u64), String> = BTreeMap::new();
    for a in articles
        .iter()
        .filter(|a| article_state(a) == ArticleState::Live)
    {
        s.articles_scanned += 1;
        let hits = find_citations(&a.body, marker);
        if hits.is_empty() {
            continue;
        }
        s.articles_citing += 1;
        if hits.iter().any(|h| !h.gateun) {
            s.articles_citing_excluding_gateun += 1;
        }
        s.hits_total += hits.len();
        s.hits_gateun += hits.iter().filter(|h| h.gateun).count();
        for h in hits {
            let label = label_of(&h.key);
            if !h.gateun {
                cited_plain
                    .entry((h.num, h.branch))
                    .or_insert_with(|| label.clone());
            }
            cited.entry((h.num, h.branch)).or_insert(label);
        }
    }
    s.cited = cited.into_values().collect();
    s.cited_excluding_gateun = cited_plain.into_values().collect();
    s.cited_distinct = s.cited.len();
    s
}

/// 커밋 메시지를 읽는다. `공포일자:` 줄이 없으면 Ok(None), 있는데 꼴이 틀리면 오류.
pub fn parse_commit_message(msg: &str, ctx: &str) -> Result<Option<CommitInfo>, Error> {
    let first = msg.lines().next().unwrap_or_default().trim();
    let kind = first
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once('('))
        .map(|(_, k)| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .unwrap_or_else(|| UNKNOWN_KIND.to_string());
    let mut date = None;
    let mut number = None;
    let mut mst = None;
    for line in msg.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("공포일자:") {
            date = Some(normalize_date(v, ctx)?);
        } else if let Some(v) = line.strip_prefix("공포번호:") {
            number = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("법령MST:") {
            mst = Some(v.trim().to_string());
        }
    }
    Ok(date.map(|date| CommitInfo {
        kind,
        date,
        number,
        mst,
    }))
}

/// `since`(YYYYMMDD) 이후 공포 커밋을 센다. (공포일자, 공포번호)가 같으면 한 번.
/// own은 제개정구분이 `타법`으로 시작하지 않는 것.
pub fn summarize_commits(
    infos: &[CommitInfo],
    listed: usize,
    unparsed: usize,
    since: &str,
) -> Revisions {
    let oldest = infos
        .iter()
        .map(|c| c.date.as_str())
        .min()
        .map(str::to_string);
    let newest = infos
        .iter()
        .map(|c| c.date.as_str())
        .max()
        .map(str::to_string);
    let truncated =
        listed == GITHUB_PAGE_SIZE && matches!(oldest.as_deref(), Some(d) if d >= since);
    let mut distinct: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut in_window = 0usize;
    for (i, c) in infos.iter().enumerate() {
        if c.date.as_str() < since {
            continue;
        }
        in_window += 1;
        let id = c
            .number
            .clone()
            .or_else(|| c.mst.clone())
            .unwrap_or_else(|| format!("#{i}"));
        distinct
            .entry((c.date.clone(), id))
            .or_insert_with(|| c.kind.clone());
    }
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    for kind in distinct.values() {
        *by_kind.entry(kind.clone()).or_insert(0) += 1;
    }
    let own = distinct.values().filter(|k| !k.starts_with("타법")).count();
    Revisions {
        commits_listed: listed,
        commits_unparsed: unparsed,
        commits_oldest_date: oldest,
        commits_newest_date: newest,
        commits_maybe_truncated: truncated,
        commits_in_window: in_window,
        duplicate_commits_in_window: in_window - distinct.len(),
        total: distinct.len(),
        own,
        by_kind,
    }
}
