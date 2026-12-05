//! The push stage: which files a push sends.
//!
//! git's pre-push hook gets one line per ref on stdin:
//! `<local ref> <local sha> <remote ref> <remote sha>`. Stdin of only
//! newlines is an empty push; a zero local sha is a delete (skipped); a zero
//! remote sha is a new branch on the remote. Git runs the hook with no line at all when
//! it sends nothing (an up-to-date branch, every ref rejected); house's hook passes on
//! git's arguments, the remote's name and URL, so that is an empty push. With no such
//! arguments, stdin with no line is refused (`stdin_lines`): house was not fed the push.

use crate::adapter::{CannotCheck, Stage};
use crate::files::{self, Change, split_nul};
use crate::run::git;
use std::io::{IsTerminal, Read};
use std::path::Path;

/// The push lines: stdin, or with stdin a terminal (a run by hand) HEAD as a new
/// branch. Fails closed at the push stage (owner, 2026-12-05): no line, and not run by
/// git (`by_git`: git's arguments were passed on), means house was not fed the push and
/// nothing proves it. Run by git, no line is git sending nothing.
pub(crate) fn stdin_lines(root: &Path, stage: Stage, by_git: bool) -> Result<String, CannotCheck> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        let head = git(root, &["rev-parse", "HEAD"])?.stdout.trim().to_string();
        return Ok(format!("HEAD {head} HEAD {}\n", "0".repeat(head.len())));
    }
    let mut text = String::new();
    stdin
        .lock()
        .read_to_string(&mut text)
        .map_err(|e| CannotCheck {
            what: format!("push lines on stdin could not be read: {e}"),
            fix: "run house check --stage push from git's pre-push hook".into(),
        })?;
    if stage == Stage::Push && !by_git && text.trim().is_empty() {
        return Err(CannotCheck {
            what: "no refs: nothing proves this push".into(),
            fix: "run house check --stage push from git's pre-push hook, which feeds the \
                  refs on stdin, or by hand from a terminal"
                .into(),
        });
    }
    Ok(text)
}

/// The branch a new branch is compared with: `git merge-base <this> <local sha>`.
pub const NEW_BRANCH_BASE: &str = "origin/main";

/// One ref being pushed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PushLine {
    pub local_ref: String,
    pub local: String,
    pub remote_ref: String,
    /// `None` when the remote sha is zero: the remote has no such ref yet.
    pub remote: Option<String>,
}

/// The refs to check on git's pre-push stdin. Deletes are skipped; stdin of
/// only newlines (a push with nothing to send) is no lines.
pub fn parse_lines(text: &str) -> Result<Vec<PushLine>, CannotCheck> {
    let mut lines = Vec::new();
    if text.bytes().all(|b| b == b'\n') {
        return Ok(lines);
    }
    for line in text.lines() {
        let bad = || {
            CannotCheck {
            what: format!("not a push line: {line:?}"),
            fix: "run house check --stage push from git's pre-push hook, which gives the push lines on stdin".into(),
        }
        };
        let [local_ref, local, remote_ref, remote] = line.split(' ').collect::<Vec<_>>()[..] else {
            return Err(bad());
        };
        if !is_sha(local) || !is_sha(remote) {
            return Err(bad());
        }
        if is_zero(local) {
            continue;
        }
        lines.push(PushLine {
            local_ref: local_ref.into(),
            local: local.into(),
            remote_ref: remote_ref.into(),
            remote: (!is_zero(remote)).then(|| remote.to_string()),
        });
    }
    Ok(lines)
}

/// What merge refuses before anything runs, so it never passes with nothing judged:
/// no ref line, a delete line (a zero local sha), a shallow repository (the commit
/// walk would stop at its boundary without a word) and grafts (which rewrite parents).
pub fn merge_refusal(root: &Path, text: &str) -> Result<(), CannotCheck> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
    let refused = |what: String, fix: &str| {
        Err(CannotCheck {
            what,
            fix: fix.into(),
        })
    };
    let ref_fix = "feed the branch's line on stdin: refs/heads/<branch> <head sha> refs/heads/<branch> <base sha>";
    if lines.is_empty() {
        return refused(
            "no ref line on stdin, so no commit to judge".into(),
            ref_fix,
        );
    }
    if parse_lines(text)?.len() < lines.len() {
        return refused(
            "a ref line deletes a branch (its local sha is zero)".into(),
            ref_fix,
        );
    }
    let shallow = git(root, &["rev-parse", "--is-shallow-repository"])?;
    if shallow.stdout.trim() != "false" {
        return refused(
            "the repository is shallow: commits past its boundary would not be judged".into(),
            "fetch the whole history: actions/checkout with fetch-depth: 0, or git fetch --unshallow",
        );
    }
    let grafts = git(root, &["rev-parse", "--git-path", "info/grafts"])?;
    if root.join(grafts.stdout.trim()).exists() {
        return refused(
            "the repository has grafts (info/grafts), which change the commits' parents".into(),
            "remove .git/info/grafts, or check in a fresh clone",
        );
    }
    Ok(())
}

/// What a push sends: the files to check and the commits (`<base>..<local sha>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Push {
    /// The resolved commit all of the pushed refs point to, or none for an empty push.
    pub(crate) head: Option<String>,
    /// Relative to `root`, `/`-separated, sorted, no repeats; deletes and links dropped.
    pub files: Vec<String>,
    /// Every pushed path but deletes, links kept (`files::not_deleted`).
    pub changed: Vec<String>,
    /// The push changes some path: deletes, type changes, links and excluded paths
    /// count, so the test step runs though no file is left for the tools.
    pub touched: bool,
    /// The widest ref's range; `None` when nothing is pushed or the push is unbounded.
    pub range: Option<String>,
    /// A pushed ref has no base (a first push without origin/main): the push sends
    /// history no range bounds, the whole tree and all of HEAD's commits.
    pub unbounded: bool,
    /// Every commit the push sends, oldest first: HEAD's commits that no ref's base
    /// holds, all of them when the push is unbounded. What merge judges R17 on.
    pub commits: Vec<String>,
}

/// The files a push sends (`pushed(..).files`).
pub fn files_for_push(root: &Path, stdin_text: &str) -> Result<Vec<String>, CannotCheck> {
    Ok(pushed(root, stdin_text)?.files)
}

/// What the push lines send: per ref, `git diff --name-status --no-renames
/// <base>..<local sha>`, where base is the remote sha, or for a new branch the
/// merge-base with `origin/main` (no origin/main: the whole tree). The tools read
/// the checkout, so every pushed ref must be at HEAD and no pushed file may differ
/// from HEAD in the working tree: otherwise cannot-check, never a silent drop. An
/// unfetched remote sha or a failed merge-base is cannot-check, not another base.
pub fn pushed(root: &Path, stdin_text: &str) -> Result<Push, CannotCheck> {
    let lines = parse_lines(stdin_text)?;
    if lines.is_empty() {
        return Ok(Push {
            head: None,
            files: Vec::new(),
            changed: Vec::new(),
            touched: false,
            range: None,
            unbounded: false,
            commits: Vec::new(),
        });
    }
    let head = git(root, &["rev-parse", "HEAD"])?.stdout.trim().to_string();
    let mut changes = Vec::new();
    let mut range: Option<(usize, String)> = None;
    let mut unbounded = false;
    let mut bases = Vec::new();
    for line in &lines {
        at_head(root, line, &head)?;
        let Some(base) = base(root, line)? else {
            unbounded = true;
            let out = git(root, &["ls-tree", "-r", "--name-only", "-z", &line.local])?;
            changes.extend(
                split_nul(&out.stdout)
                    .into_iter()
                    .map(|path| Change { status: 'A', path }),
            );
            continue;
        };
        let this = format!("{base}..{}", line.local);
        bases.push(base);
        changes.extend(files::changes(root, &["diff", &this])?);
        let count = git(root, &["rev-list", "--count", &this])?;
        let count = count.stdout.trim().parse().unwrap_or(0);
        if range.as_ref().is_none_or(|(widest, _)| count > *widest) {
            range = Some((count, this));
        }
    }
    let mut files = files::for_tools(root, &changes);
    files.sort();
    files.dedup();
    let dirty = split_nul(&git(root, &["diff", "--name-only", "-z", "HEAD"])?.stdout);
    files::refuse_changed(
        &files,
        &dirty,
        "changed in the working tree since the pushed commit: the tools read the working tree",
        "commit or stash the change, then push again",
    )?;
    let commits = sent(root, &head, &bases, unbounded)?;
    Ok(Push {
        head: Some(head),
        commits,
        changed: files::not_deleted(&changes),
        touched: !changes.is_empty(),
        files,
        range: range.filter(|_| !unbounded).map(|(_, r)| r),
        unbounded,
    })
}

/// The commits `head` sends past every one of `bases`, oldest first; every commit of
/// `head` when the push is `unbounded`. Every pushed ref is at HEAD (`at_head`), so
/// this is the union of the refs' ranges.
fn sent(
    root: &Path,
    head: &str,
    bases: &[String],
    unbounded: bool,
) -> Result<Vec<String>, CannotCheck> {
    let mut args = vec!["rev-list", "--reverse", head];
    if !unbounded && !bases.is_empty() {
        args.push("--not");
        args.extend(bases.iter().map(String::as_str));
    }
    Ok(git(root, &args)?
        .stdout
        .lines()
        .map(str::to_string)
        .collect())
}

/// The pushed ref's commit is HEAD, or cannot-check.
fn at_head(root: &Path, line: &PushLine, head: &str) -> Result<(), CannotCheck> {
    let commit = git(root, &["rev-parse", &format!("{}^{{commit}}", line.local)])?;
    if commit.stdout.trim() == head {
        return Ok(());
    }
    Err(CannotCheck {
        what: format!(
            "{} is pushed at {}, not at the checked-out HEAD, and the tools read the checkout",
            line.local_ref,
            short(&line.local)
        ),
        fix: "push from the branch you have checked out".into(),
    })
}

/// The commit the ref is compared with; `None` for a new branch when there is no
/// origin/main (a first push).
fn base(root: &Path, line: &PushLine) -> Result<Option<String>, CannotCheck> {
    if let Some(sha) = &line.remote {
        if !is_commit(root, sha) {
            return Err(CannotCheck {
                what: format!(
                    "the remote {} is at {}, which this clone has not fetched",
                    line.remote_ref,
                    short(sha)
                ),
                fix: "git fetch, then push again".into(),
            });
        }
        return Ok(Some(sha.clone()));
    }
    if !is_commit(root, NEW_BRANCH_BASE) {
        return Ok(None);
    }
    let out =
        git(root, &["merge-base", NEW_BRANCH_BASE, &line.local]).map_err(|_| CannotCheck {
            what: format!(
                "git merge-base {NEW_BRANCH_BASE} {} found no common commit",
                short(&line.local)
            ),
            fix: format!(
                "git fetch, then push a branch that shares history with {NEW_BRANCH_BASE}"
            ),
        })?;
    Ok(Some(out.stdout.trim().to_string()))
}

fn is_commit(root: &Path, rev: &str) -> bool {
    git(root, &["cat-file", "-e", &format!("{rev}^{{commit}}")]).is_ok()
}

fn short(sha: &str) -> &str {
    sha.get(..12).unwrap_or(sha)
}

fn is_sha(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// git's zero id: what a missing ref is written as on a push line.
fn is_zero(s: &str) -> bool {
    s.bytes().all(|b| b == b'0')
}
