//! Blocking hooks, opt-in (owner, 2026-12-05, Phase 0): with `[hooks] block = true` in
//! `.house.toml`, `house init` writes hooks whose failing check stops the commit or the
//! push. Without it they stay report-only, as before. Real `git commit` and `git push`
//! runs, each refusal beside a control that passes, so only the hook under test can
//! have stopped git.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

/// A message every commit-msg rule passes: a refusal is never the message's.
const GOOD: &str = "docs: a file\n\nWhy: a test.\nProof: a test.\nUndo: a test.\n";

/// No tools; `extra` adds tables (tests, hooks).
fn config(extra: &str) -> String {
    format!("[tools]\ncommit = []\npush = []\n{extra}")
}

const BLOCK: &str = "\n[hooks]\nblock = true\n";

/// A repo with `.house.toml` holding `config`, committed without hooks, then the hooks
/// from `house init`.
fn initialised(name: &str, config: &str) -> PathBuf {
    let repo = common::repo(name);
    let hooks = repo.join(".git/hooks");
    if hooks.exists() {
        std::fs::remove_dir_all(&hooks).unwrap();
    }
    set_config(&repo, config);
    house::init::init_with_owner(&repo, house::adapters::all(), None).unwrap();
    repo
}

/// Commit `config` as `.house.toml` with hooks skipped: a protected file, and the
/// tests here are about the next commit.
fn set_config(repo: &Path, config: &str) {
    std::fs::write(repo.join(".house.toml"), config).unwrap();
    common::git(repo, &["add", ".house.toml"]);
    common::git(repo, &["commit", "-q", "--no-verify", "-m", "config"]);
}

/// git with `args` in `repo`, the built house first on PATH: whether it succeeded.
fn git_ok(repo: &Path, args: &[&str]) -> bool {
    let bin = Path::new(env!("CARGO_BIN_EXE_house")).parent().unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    Command::new("git")
        .args(args)
        .current_dir(repo)
        .env("PATH", path)
        .env("HOUSE_LOG_DIR", common::fresh("hooks-block-log"))
        .env_remove("CLAUDECODE")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

/// Commit a new file `name` with the good message: whether git committed.
fn commits(repo: &Path, name: &str) -> bool {
    std::fs::write(repo.join(name), "a\n").unwrap();
    common::git(repo, &["add", name]);
    git_ok(repo, &["commit", "-q", "-m", GOOD])
}

/// A bare repo as `origin` of `repo`.
fn with_remote(repo: &Path) -> PathBuf {
    let bare = common::fresh("hooks-block-remote");
    common::git(&bare, &["init", "-q", "--bare"]);
    common::git(repo, &["remote", "add", "origin", bare.to_str().unwrap()]);
    bare
}

fn remote_main(bare: &Path) -> String {
    let out = Command::new("git")
        .args(["rev-parse", "--verify", "-q", "refs/heads/main"])
        .current_dir(bare)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn with_block_on_a_failing_test_stops_the_commit_and_a_passing_one_does_not() {
    let repo = initialised("hooks-block-commit", &config(BLOCK));
    for name in ["pre-commit", "commit-msg", "pre-push"] {
        let text = std::fs::read_to_string(repo.join(".git/hooks").join(name)).unwrap();
        assert!(!text.contains("|| true"), "{name}: {text}");
    }
    assert!(commits(&repo, "a.txt"), "a good commit was stopped");
    set_config(
        &repo,
        &config(&format!("{BLOCK}\n[tests]\ncommit = [[\"false\"]]\n")),
    );
    assert!(!commits(&repo, "b.txt"), "the failing commit went through");
}

#[test]
fn without_block_a_failing_test_does_not_stop_the_commit() {
    let repo = initialised(
        "hooks-block-off",
        &config("\n[tests]\ncommit = [[\"false\"]]\n"),
    );
    assert!(
        commits(&repo, "a.txt"),
        "a report-only hook stopped the commit"
    );
}

/// Git runs pre-push with no ref line when nothing is sent (an up-to-date branch): the
/// hook passes git's arguments on, so house tells that from a push it was never fed.
#[test]
fn with_block_on_pushes_pass_until_a_test_fails_an_up_to_date_one_included() {
    let repo = initialised("hooks-block-push", &config(BLOCK));
    let bare = with_remote(&repo);
    let main = ["push", "-q", "origin", "HEAD:refs/heads/main"];
    assert!(git_ok(&repo, &main), "the first push was stopped");
    assert!(git_ok(&repo, &main), "an up-to-date push was stopped");
    let pushed = remote_main(&bare);
    set_config(
        &repo,
        &config(&format!("{BLOCK}\n[tests]\npush = [[\"false\"]]\n")),
    );
    assert!(!git_ok(&repo, &main), "the failing push went through");
    assert_eq!(remote_main(&bare), pushed, "the remote moved");
}

#[test]
fn with_block_on_an_existing_hook_is_told_the_blocking_line() {
    let repo = common::repo("hooks-block-existing");
    let hooks = repo.join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    std::fs::write(hooks.join("pre-push"), "#!/bin/sh\necho mine\n").unwrap();
    std::fs::write(repo.join(".house.toml"), "[hooks]\nblock = true\n").unwrap();
    let said = house::init::init_with_owner(&repo, house::adapters::all(), None).unwrap();
    assert!(
        said.iter()
            .any(|l| l.ends_with("add this line to it: house check --stage push -- \"$@\"")),
        "{said:#?}"
    );
}
