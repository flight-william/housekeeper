//! One file's text on either side of a commit: as HEAD has it and as staged, for checks
//! that judge what changed inside a file (the package.json approval rule).

use super::split_nul;
use crate::adapter::CannotCheck;
use crate::run::git;
use std::path::Path;

/// The text of `path` in HEAD: `None` when HEAD has no such file, or there is no HEAD
/// yet (the first commit).
pub fn committed_text(root: &Path, path: &str) -> Result<Option<String>, CannotCheck> {
    if git(root, &["rev-parse", "--verify", "-q", "HEAD"]).is_err() {
        return Ok(None);
    }
    crate::rules::file_at(root, "HEAD", path)
}

/// The text of `path` as staged: `None` when the index has no such file (deleted).
pub fn staged_text(root: &Path, path: &str) -> Result<Option<String>, CannotCheck> {
    let listed = git(root, &["ls-files", "-s", "-z", "--", path])?;
    let oid = split_nul(&listed.stdout).into_iter().find_map(|entry| {
        let (meta, p) = entry.split_once('\t')?;
        (p == path).then(|| meta.split(' ').nth(1).map(str::to_string))?
    });
    match oid {
        Some(oid) => Ok(Some(git(root, &["cat-file", "blob", &oid])?.stdout)),
        None => Ok(None),
    }
}
