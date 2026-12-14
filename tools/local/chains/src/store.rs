//! 원 응답 읽기. 판정 코드는 이 trait만 보고, 파일 시스템은 `FsStore`가 맡는다.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// 뿌리 상대 경로(`/` 구분)로 읽는 저장소.
pub trait Store {
    /// 파일 바이트. 없으면 `Ok(None)`.
    fn read(&self, rel: &str) -> Result<Option<Vec<u8>>, String>;
    /// 파일이 있는가.
    fn exists(&self, rel: &str) -> bool;
    /// 바로 아래 폴더 이름(정렬).
    fn list_dirs(&self, rel: &str) -> Result<Vec<String>, String>;
}

/// 디스크의 `upstream` 뿌리.
pub struct FsStore {
    root: PathBuf,
}

impl FsStore {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    fn full(&self, rel: &str) -> PathBuf {
        let mut p = self.root.clone();
        for part in rel.split('/').filter(|s| !s.is_empty()) {
            p.push(part);
        }
        p
    }
}

impl Store for FsStore {
    fn read(&self, rel: &str) -> Result<Option<Vec<u8>>, String> {
        match std::fs::read(self.full(rel)) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("read {rel}: {e}")),
        }
    }

    fn exists(&self, rel: &str) -> bool {
        self.full(rel).is_file()
    }

    fn list_dirs(&self, rel: &str) -> Result<Vec<String>, String> {
        let rd = match std::fs::read_dir(self.full(rel)) {
            Ok(r) => r,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("read_dir {rel}: {e}")),
        };
        let mut out = Vec::new();
        for ent in rd {
            let ent = ent.map_err(|e| format!("read_dir {rel}: {e}"))?;
            let ft = ent
                .file_type()
                .map_err(|e| format!("file_type {rel}: {e}"))?;
            if !ft.is_dir() {
                continue;
            }
            match ent.file_name().into_string() {
                Ok(s) => out.push(s),
                Err(n) => return Err(format!("non-UTF-8 name under {rel}: {n:?}")),
            }
        }
        out.sort();
        Ok(out)
    }
}

/// 시험용 메모리 저장소.
#[derive(Debug, Default, Clone)]
pub struct MemStore {
    pub files: BTreeMap<String, Vec<u8>>,
}

impl MemStore {
    pub fn put(&mut self, rel: &str, bytes: &[u8]) {
        self.files.insert(rel.to_string(), bytes.to_vec());
    }
}

impl Store for MemStore {
    fn read(&self, rel: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.files.get(rel).cloned())
    }

    fn exists(&self, rel: &str) -> bool {
        self.files.contains_key(rel)
    }

    fn list_dirs(&self, rel: &str) -> Result<Vec<String>, String> {
        let prefix = format!("{rel}/");
        let mut set = BTreeSet::new();
        for k in self.files.keys() {
            if let Some((dir, _)) = k.strip_prefix(&prefix).and_then(|r| r.split_once('/')) {
                set.insert(dir.to_string());
            }
        }
        Ok(set.into_iter().collect())
    }
}
