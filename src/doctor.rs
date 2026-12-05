//! `house doctor`: is house wired into this repo as `.house.toml` asks? Each hook
//! `house init` writes (`init::HOOKS`) is installed, executable and calls house, and
//! blocks when `[hooks] block = true`; and the tools the repo needs are installed
//! (`tools::report`). It changes nothing in the repo.

use crate::adapter::CannotCheck;
use crate::files::repo_root;
use crate::init::{HOOKS, Hook, hook_line};
use crate::run::git;
use crate::{config, tools};
use std::path::{Path, PathBuf};

/// The lines to print and whether anything needs fixing.
pub struct Checkup {
    pub lines: Vec<String>,
    pub to_fix: bool,
}

/// Look at the repo around `cwd`, finding programs in the folders of `path` (PATH).
pub fn checkup(cwd: &Path, path: Option<&str>) -> Result<Checkup, CannotCheck> {
    let root = repo_root(cwd)?;
    let block = config::load(&root)?.hooks.block;
    let dir = hooks_dir(&root)?;
    let mut up = Checkup {
        lines: Vec::new(),
        to_fix: false,
    };
    for hook in HOOKS {
        let (said, ok) = judge_hook(&dir, hook, block, path);
        up.lines
            .push(format!("house doctor: {}: {said}", hook.name));
        up.to_fix |= !ok;
    }
    let report = tools::report(&root, path)?;
    if report.needed.is_empty() {
        up.lines.push("house doctor: tools: none needed".into());
    } else if report.needed.iter().all(|n| n.missing.is_none()) {
        up.lines.push(format!(
            "house doctor: tools: all {} needed installed",
            report.needed.len()
        ));
    } else {
        up.to_fix = true;
        for need in &report.needed {
            if let Some(fix) = &need.missing {
                up.lines.push(format!(
                    "house doctor: tools: {} missing. fix: {fix}",
                    need.name
                ));
            }
        }
    }
    Ok(up)
}

/// The folder git runs hooks from (`core.hooksPath` included).
fn hooks_dir(root: &Path) -> Result<PathBuf, CannotCheck> {
    let out = git(root, &["rev-parse", "--git-path", "hooks"])?;
    let dir = PathBuf::from(out.stdout.trim());
    Ok(if dir.is_relative() {
        root.join(dir)
    } else {
        dir
    })
}

/// What to say about one hook, and whether it is as `.house.toml` asks.
fn judge_hook(dir: &Path, hook: &Hook, block: bool, path_env: Option<&str>) -> (String, bool) {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(hook.name);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return ("missing. fix: run house init".into(), false);
    };
    let executable = std::fs::metadata(&path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0);
    if !executable {
        return (
            format!("not executable. fix: chmod +x {}", path.display()),
            false,
        );
    }
    if !text.contains(hook.command) {
        return (
            format!(
                "does not call house. fix: add this line to it: {}",
                hook_line(hook, block)
            ),
            false,
        );
    }
    match (block, blocks(&text, hook)) {
        (true, true) if hook.name == "pre-commit" => {
            match planted_commit_stopped(&path, path_env) {
                Ok(true) => (
                    "calls house, blocking; stopped a planted failing commit".into(),
                    true,
                ),
                Ok(false) => (
                    "did not stop a planted failing commit. fix: end it with the line \
                 `exec house check --stage commit`, or delete it and run house init"
                        .into(),
                    false,
                ),
                Err(c) => (
                    format!(
                        "calls house, blocking; a failing commit could not be planted: {}. fix: {}",
                        c.what, c.fix
                    ),
                    false,
                ),
            }
        }
        (_, true) => ("calls house, blocking".into(), true),
        (false, false) => ("calls house, report-only".into(), true),
        (true, false) => (
            format!(
                "report-only, but .house.toml asks to block. fix: make its house line `{}` \
                 with nothing after it that exits 0, or delete it and run house init",
                hook_line(hook, true)
            ),
            false,
        ),
    }
}

/// Whether the script hands house's exit to git: a line that is the command alone (or
/// `exec` it), with no `exit 0` after it.
fn blocks(text: &str, hook: &Hook) -> bool {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let call = lines.iter().rposition(|l| {
        *l == hook.command
            || l.strip_prefix("exec ")
                .is_some_and(|rest| rest == hook.command)
    });
    call.is_some_and(|at| !lines[at + 1..].contains(&"exit 0"))
}

/// Whether the pre-commit hook at `hook` stops a commit whose check fails: copied into
/// a throwaway repo whose only test is `false`, it must make `git commit` fail. Run
/// with `path_env` as PATH, so the hook finds the same house a commit here would.
/// The throwaway repo is removed after.
fn planted_commit_stopped(hook: &Path, path_env: Option<&str>) -> Result<bool, CannotCheck> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tmp = std::env::temp_dir().join(format!("house-doctor-{}-{stamp}", std::process::id()));
    let result = plant(&tmp, hook, path_env);
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

fn plant(tmp: &Path, hook: &Path, path_env: Option<&str>) -> Result<bool, CannotCheck> {
    use std::os::unix::fs::PermissionsExt;
    let cannot = |e: std::io::Error| CannotCheck {
        what: format!("{} cannot be written: {e}", tmp.display()),
        fix: "check the temp folder's permissions".into(),
    };
    std::fs::create_dir_all(tmp).map_err(cannot)?;
    git(tmp, &["init", "-q"])?;
    let failing = "[tools]\ncommit = []\npush = []\n\n[tests]\ncommit = [[\"false\"]]\n";
    std::fs::write(tmp.join(config::FILE), failing).map_err(cannot)?;
    let hooks = tmp.join(".git/hooks");
    std::fs::create_dir_all(&hooks).map_err(cannot)?;
    let copy = hooks.join("pre-commit");
    std::fs::copy(hook, &copy).map_err(cannot)?;
    std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o755)).map_err(cannot)?;
    git(tmp, &["add", "-A"])?;
    let mut commit = std::process::Command::new("git");
    commit
        .args([
            "-c",
            "user.name=house doctor",
            "-c",
            "user.email=doctor@example.invalid",
        ])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=.git/hooks",
        ])
        .args(["commit", "-q", "-m", "doctor: planted"])
        .current_dir(tmp)
        .env("HOUSE_LOG_DIR", tmp.join("log"))
        .env_remove("GIT_DIR")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_WORK_TREE")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    match path_env {
        Some(p) => commit.env("PATH", p),
        None => commit.env_remove("PATH"),
    };
    let status = commit.status().map_err(|e| CannotCheck {
        what: format!("git could not start: {e}"),
        fix: "check that git is installed".into(),
    })?;
    Ok(!status.success())
}
