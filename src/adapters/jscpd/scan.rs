//! Give jscpd only the selected sources. An excluded copy can become the anchor
//! of a group and hide the pair outside it, so filtering the report is too late.

use super::{markers, objects};
use crate::adapter::{CannotCheck, Context, FileSource, Language};
use crate::files::{self, code_extension};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{self, BufRead, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) struct Scan {
    scratch: PathBuf,
    paths: BTreeMap<String, String>,
}

impl Scan {
    pub(super) fn new(
        ctx: &Context,
        exclude: &[String],
        stage_files: &[String],
        source: FileSource<'_>,
    ) -> Result<Option<Self>, CannotCheck> {
        let mut scan = Self {
            scratch: reserve_scratch()?,
            paths: BTreeMap::new(),
        };
        let input = scan.scratch.join("input");
        fs::create_dir(&input).map_err(prepare_error)?;
        let ready = match source {
            FileSource::WorkingTree => {
                scan.copy_working_tree(&ctx.root, exclude, &input)?;
                true
            }
            source => {
                let commit = match source {
                    FileSource::Commit(sha) => Some(sha),
                    _ => None,
                };
                let entries = objects::list(&ctx.root, commit, exclude)?;
                scan.copy_objects(&ctx.root, entries, stage_files, &input)?
            }
        };
        if ready {
            markers::neutralize(&input, scan.paths.keys()).map_err(prepare_error)?;
        }
        Ok(ready.then_some(scan))
    }

    fn copy_working_tree(
        &mut self,
        root: &Path,
        exclude: &[String],
        input: &Path,
    ) -> Result<(), CannotCheck> {
        let files = files::without_excluded(files::tracked(root)?, exclude);
        let present: Vec<String> = files::without_links(root, files)
            .into_iter()
            .filter(|f| root.join(f).is_file())
            .collect();
        let languages = files::languages(root, &present);
        let digits = present.len().to_string().len();
        for (i, file) in present.into_iter().enumerate() {
            let extension = code_extension(&file)
                .or_else(|| languages.get(&file).copied().map(script_extension));
            if let Some(extension) = extension {
                let name = scan_name(i, digits, extension);
                fs::File::open(root.join(&file))
                    .and_then(|mut source| {
                        io::copy(&mut source, &mut fs::File::create(input.join(&name))?)
                    })
                    .map_err(|e| prepare_error(format_args!("{file:?}: {e}")))?;
                self.paths.insert(name, file);
            }
        }
        Ok(())
    }

    fn copy_objects(
        &mut self,
        root: &Path,
        entries: Vec<objects::Entry>,
        stage_files: &[String],
        input: &Path,
    ) -> Result<bool, CannotCheck> {
        let digits = entries.len().to_string().len();
        let stage: HashSet<&str> = stage_files.iter().map(String::as_str).collect();
        let (changed, rest): (Vec<_>, Vec<_>) = entries
            .into_iter()
            .enumerate()
            .partition(|(_, entry)| stage.contains(entry.path.as_str()));
        if changed.is_empty() {
            return Ok(false);
        }
        // Look for code among changed paths before reading the rest of the snapshot.
        objects::Batch::run(root, |batch| {
            let mut copy = |(i, entry): (_, objects::Entry)| {
                batch
                    .blob(&entry.oid, |content| {
                        self.copy_blob(&entry.path, content, input, i, digits)
                    })
                    .map_err(|error| {
                        io::Error::new(error.kind(), format!("{:?}: {error}", entry.path))
                    })
            };
            let mut ready = false;
            for entry in changed {
                ready |= copy(entry)?;
            }
            if !ready {
                return Ok(false);
            }
            for entry in rest {
                copy(entry)?;
            }
            Ok(true)
        })
    }

    fn copy_blob(
        &mut self,
        file: &str,
        content: &mut dyn BufRead,
        input: &Path,
        i: usize,
        digits: usize,
    ) -> io::Result<bool> {
        let mut prefix = Vec::new();
        let extension = match code_extension(file) {
            Some(ext) => ext,
            None => {
                let Some(language) = files::read_language(content, &mut prefix)? else {
                    return Ok(false);
                };
                script_extension(language)
            }
        };
        let name = scan_name(i, digits, extension);
        let mut target = fs::File::create(input.join(&name))?;
        target.write_all(&prefix)?;
        io::copy(content, &mut target)?;
        self.paths.insert(name, file.into());
        Ok(true)
    }

    pub(super) fn read_report(&self) -> io::Result<String> {
        fs::read_to_string(self.scratch.join("report/jscpd-report.json"))
    }

    pub(super) fn names(&self) -> &BTreeMap<String, String> {
        &self.paths
    }

    pub(super) fn scratch(&self) -> &Path {
        &self.scratch
    }
}

fn scratch_candidate() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("house-jscpd-{}-{id}", std::process::id()))
}

fn reserve_scratch() -> Result<PathBuf, CannotCheck> {
    let mut builder = fs::DirBuilder::new();
    builder.mode(0o700);
    // A recycled process ID may have a leftover directory from an interrupted run.
    loop {
        let candidate = scratch_candidate();
        match builder.create(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(prepare_error(e)),
        }
    }
}

impl Drop for Scan {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.scratch) {
            eprintln!("house: could not remove {}: {e}", self.scratch.display());
        }
    }
}

fn scan_name(index: usize, digits: usize, extension: &str) -> String {
    // Safe names preserve Git's path order when jscpd sorts to pick a clone anchor.
    format!("{index:0digits$}{extension}")
}

fn script_extension(language: Language) -> &'static str {
    match language {
        Language::Python => ".py",
        Language::Shell => ".sh",
        Language::Node => ".js",
    }
}

pub(super) fn prepare_error(error: impl std::fmt::Display) -> CannotCheck {
    CannotCheck {
        what: format!("jscpd's scan could not be prepared: {error}"),
        fix: "check that house can read the sources and write to the temporary folder".into(),
    }
}
