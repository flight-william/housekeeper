//! Proof that the hooks block, by real runs: a throwaway repo (`git init --template=`,
//! so no template hook joins in) runs git with `core.hooksPath` set to a folder holding
//! copies of the repo's three house hooks and their `.chained` hand-offs, never its
//! other hooks; the house on `path` first, signing off, under the repo's own `user.name`
//! and `user.email`, with no agent session marker (the commits are doctor's, not the
//! agent's). Good runs must pass, so a refusal can only be the planted fault's:
//!
//! 1. a good commit, a good push, and a push that sends nothing (an up-to-date branch);
//! 2. a bad message (commit-msg must stop it);
//! 3. a failing test at commit (pre-commit must stop it);
//! 4. a failing test at push (pre-push must stop it).
//!
//! The throwaway repo and its remote are removed after, however the runs end.

use crate::config;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A message every commit-msg rule passes.
const GOOD: &str = "docs: doctor's good commit\n\nWhy: doctor.\nProof: doctor.\nUndo: doctor.\n";
const NO_TOOLS: &str = "[tools]\ncommit = []\npush = []\n";

/// One `(line, ok)` per hook in `init::HOOKS` order: pre-commit, commit-msg, pre-push.
pub fn run(root: &Path, hooks: &Path, path: Option<&str>) -> Vec<(String, bool)> {
    let scratch = Scratch::new();
    match prove(root, &scratch.0, hooks, path) {
        Ok(said) => said.to_vec(),
        Err(why) => vec![(format!("could not be proven: {why}"), false); 3],
    }
}

/// Removed on drop, a panic included.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let name = format!("house-doctor-{}-{stamp}", std::process::id());
        Scratch(std::env::temp_dir().join(name))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// git in `dir`, its hooks from `hooks`, the house on `path`: whether it succeeded.
struct Git<'a> {
    hooks: &'a Path,
    path: Option<&'a str>,
    log: PathBuf,
}

impl Git<'_> {
    fn ok(&self, dir: &Path, args: &[&str]) -> Result<bool, String> {
        Ok(self.run(dir, args)?.0)
    }

    /// Whether git succeeded, and the last line it or a hook printed.
    fn run(&self, dir: &Path, args: &[&str]) -> Result<(bool, String), String> {
        let mut cmd = Command::new("git");
        cmd.arg("-c")
            .arg(format!("core.hooksPath={}", self.hooks.display()))
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(dir)
            .env("HOUSE_LOG_DIR", &self.log)
            .env_remove("GIT_DIR")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_WORK_TREE")
            .stdin(Stdio::null());
        for (var, _, _) in crate::commitmsg::AGENT_MARKERS {
            cmd.env_remove(var);
        }
        match self.path {
            Some(p) => cmd.env("PATH", p),
            None => cmd.env_remove("PATH"),
        };
        let out = cmd
            .output()
            .map_err(|e| format!("git could not start: {e}"))?;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let last = text
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        Ok((out.status.success(), last.trim().to_string()))
    }

    /// Like `ok`, but it must succeed: a step of the setup.
    fn must(&self, dir: &Path, args: &[&str]) -> Result<(), String> {
        if self.ok(dir, args)? {
            Ok(())
        } else {
            Err(format!(
                "git {} failed in the throwaway repo",
                args.join(" ")
            ))
        }
    }
}

fn write(dir: &Path, name: &str, text: &str) -> Result<(), String> {
    std::fs::write(dir.join(name), text).map_err(|e| format!("{name} cannot be written: {e}"))
}

/// `.house.toml` set to `text`, committed with the hooks skipped (a protected file).
fn set_config(git: &Git, dir: &Path, text: &str) -> Result<(), String> {
    write(dir, config::FILE, text)?;
    git.must(dir, &["add", config::FILE])?;
    git.must(
        dir,
        &["commit", "-q", "--no-verify", "-m", "doctor: config"],
    )
}

/// A new file `name` committed with `message`: whether git committed it, and the last
/// line printed.
fn commit(git: &Git, dir: &Path, name: &str, message: &str) -> Result<(bool, String), String> {
    write(dir, name, "doctor\n")?;
    git.must(dir, &["add", name])?;
    git.run(dir, &["commit", "-q", "-m", message])
}

/// Copies of the three house hooks in `hooks`, and each one's `<hook>.chained` when
/// there is one, into `to`: the repo's other hooks (post-commit, reference-transaction)
/// never run in the proof. Copies keep their permissions.
fn copy_house_hooks(hooks: &Path, to: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{} cannot be made: {e}", to.display()))?;
    for hook in crate::init::HOOKS {
        for name in [hook.name.to_string(), format!("{}.chained", hook.name)] {
            let from = hooks.join(&name);
            if from.is_file() {
                std::fs::copy(&from, to.join(&name))
                    .map_err(|e| format!("{} cannot be copied: {e}", from.display()))?;
            }
        }
    }
    Ok(to.to_path_buf())
}

fn prove(
    root: &Path,
    scratch: &Path,
    hooks: &Path,
    path: Option<&str>,
) -> Result<[(String, bool); 3], String> {
    let (repo, remote) = (scratch.join("repo"), scratch.join("remote"));
    for dir in [&repo, &remote] {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("{} cannot be made: {e}", dir.display()))?;
    }
    let only_house = copy_house_hooks(hooks, &scratch.join("hooks"))?;
    let git = Git {
        hooks: &only_house,
        path,
        log: scratch.join("log"),
    };
    git.must(&remote, &["init", "-q", "--bare", "--template="])?;
    git.must(&repo, &["init", "-q", "--template="])?;
    git.must(
        &repo,
        &["remote", "add", "origin", &remote.to_string_lossy()],
    )?;
    // The repo's own identity, as the throwaway repo's own setting: the commit-msg
    // rules read the author from git's settings, and a real commit here would be it.
    for key in ["user.name", "user.email"] {
        if let Ok(out) = crate::run::git(root, &["config", "--get", key]) {
            git.must(&repo, &["config", key, out.stdout.trim()])?;
        }
    }
    set_config(&git, &repo, NO_TOOLS)?;
    let push = ["push", "-q", "origin", "HEAD:refs/heads/main"];
    let (good_commit, said_commit) = commit(&git, &repo, "good.txt", GOOD)?;
    if !good_commit {
        let why = format!(
            "could not be proven: a good commit was stopped too ({said_commit}). fix: commit \
             by hand in a scratch repo with these hooks to see why"
        );
        return Ok([(why.clone(), false), (why.clone(), false), (why, false)]);
    }
    let (good_push, said_push) = git.run(&repo, &push)?;
    let empty_push = good_push && git.ok(&repo, &push)?;
    let bad_message = !commit(&git, &repo, "message.txt", "bad")?.0;
    set_config(
        &git,
        &repo,
        &format!("{NO_TOOLS}\n[tests]\ncommit = [[\"false\"]]\n"),
    )?;
    let failing_commit = !commit(&git, &repo, "test.txt", GOOD)?.0;
    set_config(
        &git,
        &repo,
        &format!("{NO_TOOLS}\n[tests]\npush = [[\"false\"]]\n"),
    )?;
    let failing_push = good_push && !git.ok(&repo, &push)?;
    Ok([
        said(
            failing_commit,
            "stopped a planted failing commit",
            "a planted failing commit",
        ),
        said(
            bad_message,
            "stopped a planted bad message",
            "a planted bad message",
        ),
        push_said((good_push, &said_push), empty_push, failing_push),
    ])
}

fn said(stopped: bool, done: &str, fault: &str) -> (String, bool) {
    if stopped {
        (format!("calls house, blocking: {done}"), true)
    } else {
        (
            format!(
                "did not stop {fault}. fix: end the hook with `exec` and its house line, or \
                 delete it and run house init"
            ),
            false,
        )
    }
}

fn push_said(good: (bool, &str), empty: bool, failing: bool) -> (String, bool) {
    match (good.0, empty, failing) {
        (false, _, _) => (
            format!(
                "could not be proven: a good push was stopped too ({}). fix: push by hand \
                 from a scratch repo with these hooks to see why",
                good.1
            ),
            false,
        ),
        (true, false, _) => (
            "stopped a push that sends nothing (an up-to-date branch). fix: pass git's \
             arguments on: exec house check --stage push -- \"$@\""
                .into(),
            false,
        ),
        (true, true, true) => (
            "calls house, blocking: stopped a planted failing push, let one that sends \
             nothing through"
                .into(),
            true,
        ),
        (true, true, false) => said(false, "", "a planted failing push"),
    }
}
