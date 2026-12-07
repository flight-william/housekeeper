//! What the push stage is fed (owner, 2026-12-05, Phase 0): no ref line from a hook
//! house was never wired to is refused; git's own arguments mark a push git sent
//! nothing for, which passes.

mod common;

use common::{git, repo};
use std::path::Path;
use std::process::Command;

const ZERO: &str = "0000000000000000000000000000000000000000";

fn commit(dir: &Path, files: &[(&str, &str)], message: &str) -> String {
    for (path, text) in files {
        std::fs::write(dir.join(path), text).unwrap();
    }
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
    let out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn line(local: &str, remote: &str) -> String {
    format!("refs/heads/feature {local} refs/heads/feature {remote}\n")
}

fn house_push(dir: &Path, stdin: &str) -> (i32, String) {
    house_push_args(dir, &[], stdin)
}

/// Owner, 2026-12-05 ("approve the plan order", Phase 0): a push with no ref lines on
/// stdin, and stdin not a terminal, is refused, never passed: before, it ran no test
/// and exited 0, so a hook fed nothing let every push through unchecked. A push that
/// only deletes a branch still has its line and still passes.
#[test]
fn a_push_with_no_ref_lines_is_refused_not_passed() {
    let dir = repo("push-no-refs");
    let local = commit(&dir, &[(".house.toml", "[tools]\npush = []\n")], "config");
    for empty in ["", "\n", "  \n\n"] {
        let (code, text) = house_push(&dir, empty);
        assert_eq!(code, 2, "{empty:?}: {text}");
        assert!(text.contains("no refs: nothing proves this push"), "{text}");
    }
    let (code, text) = house_push(&dir, &line(ZERO, &local));
    assert_eq!(code, 0, "a delete-only push: {text}");
}

/// Git's pre-push arguments, the remote's name and URL, mark a push run by git: with
/// no ref line it is git sending nothing (an up-to-date branch), and passes. Anything
/// else on the command line is a usage error.
#[test]
fn git_arguments_make_an_empty_push_one_git_sent_nothing_for() {
    use house::cli::{Cmd, parse};
    let args = |a: &[&str]| parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    // After `--` only, so a remote named like an option stays a remote.
    let push = ["check", "--stage", "push"];
    assert_eq!(
        args(&[&push[..], &["--", "origin", "git@example.com:a/b.git"]].concat()),
        Ok(Cmd::GitPush {
            json: false,
            config_from: None
        })
    );
    assert_eq!(
        args(&[&push[..], &["--json", "--", "-x", "url"]].concat()),
        Ok(Cmd::GitPush {
            json: true,
            config_from: None
        })
    );
    for bad in [
        &["check", "--stage", "push", "origin", "url"][..],
        &["check", "--stage", "push", "--", "origin"],
        &["check", "--stage", "push", "--", "origin", "url", "more"],
        &["check", "--stage", "commit", "--", "origin", "url"],
        &["check", "--stage", "merge", "--", "origin", "url"],
        &["check", "--all", "--", "origin", "url"],
    ] {
        assert!(args(bad).is_err(), "{bad:?}");
    }
    let dir = repo("push-git-args");
    commit(&dir, &[(".house.toml", "[tools]\npush = []\n")], "config");
    let (code, text) = house_push_args(&dir, &["--", "origin", "/tmp/remote"], "");
    assert_eq!(code, 0, "{text}");
}

fn house_push_args(dir: &Path, extra: &[&str], stdin: &str) -> (i32, String) {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_house"))
        .args(["check", "--stage", "push"])
        .args(extra)
        .current_dir(dir)
        .env("HOUSE_LOG_DIR", common::fresh("push-args-log"))
        .env_remove("CLAUDECODE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}
