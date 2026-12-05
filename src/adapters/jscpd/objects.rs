//! Git paths and raw blobs for the exact snapshot the check is judging.

use super::scan::prepare_error;
use crate::adapter::CannotCheck;
use crate::files::{excluded, regular_git_mode, split_nul};
use crate::run::{GIT_ENV, git, strip_git_env};
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::path::Path;
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

pub(super) struct Entry {
    pub path: String,
    pub oid: String,
}

pub(super) fn list(
    root: &Path,
    commit: Option<&str>,
    exclude: &[String],
) -> Result<Vec<Entry>, CannotCheck> {
    let out = match commit {
        Some(sha) => git(root, &["ls-tree", "-r", "-z", sha])?,
        None => git(root, &["ls-files", "--stage", "-z"])?,
    };
    let mut entries = Vec::new();
    for line in split_nul(&out.stdout) {
        let Some((header, path)) = line.split_once('\t') else {
            return Err(prepare_error("invalid git file listing"));
        };
        if excluded(path, exclude) {
            continue;
        }
        let fields: Vec<_> = header.split_ascii_whitespace().collect();
        let [mode, second, third] = fields[..] else {
            return Err(prepare_error(format_args!(
                "invalid git listing for {path:?}"
            )));
        };
        if commit.is_none() && third != "0" {
            return Err(prepare_error(format_args!(
                "{path:?} has unmerged index entries"
            )));
        }
        if regular_git_mode(mode) {
            let oid = if commit.is_some() { third } else { second };
            entries.push(Entry {
                path: path.into(),
                oid: oid.into(),
            });
        }
    }
    Ok(entries)
}

pub(super) struct Batch {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Batch {
    pub fn run<T>(
        root: &Path,
        read: impl FnOnce(&mut Self) -> io::Result<T>,
    ) -> Result<T, CannotCheck> {
        let mut command = Command::new("git");
        strip_git_env(&mut command);
        let mut child = command
            .args(["cat-file", "--batch"])
            .current_dir(root)
            .envs(GIT_ENV)
            .env("GIT_NO_LAZY_FETCH", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(prepare_error)?;
        let result = read(&mut Self {
            input: child.stdin.take().expect("cat-file stdin is piped"),
            output: BufReader::new(child.stdout.take().expect("cat-file stdout is piped")),
        });
        if result.is_err() {
            let _ = child.kill();
        }
        let status = child.wait().map_err(prepare_error)?;
        let result = result.map_err(prepare_error)?;
        if !status.success() {
            return Err(prepare_error(format_args!(
                "git cat-file --batch: {status}"
            )));
        }
        Ok(result)
    }

    pub fn blob<T>(
        &mut self,
        oid: &str,
        copy: impl FnOnce(&mut dyn BufRead) -> io::Result<T>,
    ) -> io::Result<T> {
        writeln!(self.input, "{oid}")?;
        let mut header = String::new();
        self.output.read_line(&mut header)?;
        let fields: Vec<_> = header.split_ascii_whitespace().collect();
        let [actual, "blob", size] = fields[..] else {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("expected blob {oid}, git returned {:?}", header.trim_end()),
            ));
        };
        if actual != oid {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("expected blob {oid}, git returned blob {actual}"),
            ));
        }
        let size = size
            .parse()
            .map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;
        let mut content = (&mut self.output).take(size);
        let copied = copy(&mut content)?;
        io::copy(&mut content, &mut io::sink())?;
        let mut end = [0];
        self.output.read_exact(&mut end)?;
        if end[0] != b'\n' {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "missing end of git blob",
            ));
        }
        Ok(copied)
    }
}
