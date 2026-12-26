//! `exclude:` in `roundhouse.yml`: files of the app that are not part of
//! what Roundhouse compiles.
//!
//! The patterns are hidden from the tree the ingest reads
//! ([`ExcludedVfs`]) rather than skipped by each pass, so no pass reads
//! them. The constants the hidden files define are recorded, so the use of
//! one says why it is missing (`analyze::attribution::explain_excluded_constants`).

use std::path::{Component, Path, PathBuf};

use crate::app::ExcludedConstant;
use crate::vfs::Vfs;

use super::path_glob;

/// `inner` without the files of the app at `dir` that a pattern covers.
pub(super) struct ExcludedVfs<'a, V: Vfs + ?Sized> {
    inner: &'a V,
    dir: PathBuf,
    patterns: Vec<String>,
    /// Where Bundler installed gems, for an app that keeps them in its tree: not the app's files.
    gem_homes: Vec<PathBuf>,
}

impl<'a, V: Vfs + ?Sized> ExcludedVfs<'a, V> {
    /// `Err` with what is wrong with an entry.
    pub(super) fn new(inner: &'a V, dir: &Path, patterns: &[String]) -> Result<Self, String> {
        for pattern in patterns {
            let relative = path_glob::expand_braces(pattern).iter().all(|pattern| {
                Path::new(pattern).components().all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
                    && Path::new(pattern).components().any(|part| matches!(part, Component::Normal(_)))
            });
            if !relative || pattern.contains('\\') {
                return Err(format!("exclude entries must be non-empty app-relative patterns without '..': {pattern:?}"));
            }
        }
        let gem_homes = if patterns.is_empty() { Vec::new() } else { crate::i18n::gems::gem_roots(inner, dir) };
        Ok(Self { inner, dir: dir.to_path_buf(), patterns: patterns.to_vec(), gem_homes })
    }

    fn excluded_by(&self, path: &Path) -> Option<&str> {
        if self.patterns.is_empty() || self.gem_homes.iter().any(|home| path.starts_with(home)) {
            return None;
        }
        let rel = path.strip_prefix(&self.dir).ok()?.to_str()?;
        if rel == "roundhouse.yml" {
            return None;
        }
        self.patterns.iter().find(|pattern| path_glob::covers(pattern, rel)).map(String::as_str)
    }

    fn check(&self, path: &Path) -> std::io::Result<()> {
        match self.excluded_by(path) {
            Some(pattern) => Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("`exclude: {pattern}` in roundhouse.yml leaves this file out"),
            )),
            None => Ok(()),
        }
    }

    /// What the excluded Ruby files define, by file and pattern.
    pub(super) fn constants(&self) -> Vec<ExcludedConstant> {
        let mut starts: Vec<PathBuf> = self
            .patterns
            .iter()
            .flat_map(|pattern| path_glob::expand_braces(pattern))
            .map(|pattern| {
                let literal = pattern.split('/').take_while(|part| !part.contains(['*', '?', '[']));
                literal.fold(self.dir.clone(), |path, part| path.join(part))
            })
            .collect();
        starts.sort();
        starts.dedup();
        let mut files = Vec::new();
        for start in &starts {
            if self.inner.is_dir(start) {
                self.walk(start, &mut files);
            } else {
                files.push(start.clone());
            }
        }
        files.sort();
        files.dedup();
        let mut out = Vec::new();
        for file in files.iter().filter(|file| file.extension().is_some_and(|e| e == "rb")) {
            let Some(pattern) = self.excluded_by(file) else { continue };
            let mut names: Vec<String> =
                super::gem_shadowed_files::defined_constants(self.inner, std::slice::from_ref(file)).into_iter().collect();
            names.sort();
            let path = file.strip_prefix(&self.dir).unwrap_or(file).display().to_string();
            out.extend(names.into_iter().map(|name| ExcludedConstant { name, path: path.clone(), pattern: pattern.to_string() }));
        }
        out
    }

    fn walk(&self, dir: &Path, out: &mut Vec<PathBuf>) {
        const NO_APP_CODE: &[&str] = &["node_modules", "tmp", "log", "vendor"];
        for entry in self.inner.read_dir(dir).unwrap_or_default() {
            if !self.inner.is_dir(&entry) {
                out.push(entry);
            } else if !self.inner.is_symlink(&entry)
                && entry.file_name().and_then(|name| name.to_str()).is_some_and(|name| !name.starts_with('.') && !NO_APP_CODE.contains(&name))
            {
                self.walk(&entry, out);
            }
        }
    }
}

impl<V: Vfs + ?Sized> Vfs for ExcludedVfs<'_, V> {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        self.check(path)?;
        self.inner.read(path)
    }

    fn read_to_string(&self, path: &Path) -> std::io::Result<String> {
        self.check(path)?;
        self.inner.read_to_string(path)
    }

    fn read_dir(&self, path: &Path) -> std::io::Result<Vec<PathBuf>> {
        let mut entries = self.inner.read_dir(path)?;
        entries.retain(|entry| self.excluded_by(entry).is_none());
        Ok(entries)
    }

    fn exists(&self, path: &Path) -> bool {
        self.excluded_by(path).is_none() && self.inner.exists(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        self.excluded_by(path).is_none() && self.inner.is_dir(path)
    }

    fn is_symlink(&self, path: &Path) -> bool {
        self.inner.is_symlink(path)
    }

    fn canonical(&self, path: &Path) -> Option<PathBuf> {
        self.inner.canonical(path)
    }
}
