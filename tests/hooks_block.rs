//! Blocking hooks, opt-in (owner, 2026-12-05, Phase 0): with `[hooks] block = true` in
//! `.house.toml`, `house init` writes hooks whose failing check stops the commit or the
//! push. Without it they stay report-only, as before.

mod common;

use std::path::Path;
use std::process::Command;

/// A repo with no hooks, holding `config` as `.house.toml`, after `house init`.
fn initialised(name: &str, config: &str) -> std::path::PathBuf {
    let repo = common::repo(name);
    let hooks = repo.join(".git/hooks");
    if hooks.exists() {
        std::fs::remove_dir_all(&hooks).unwrap();
    }
    std::fs::write(repo.join(".house.toml"), config).unwrap();
    house::init::init_with_owner(&repo, house::adapters::all(), None).unwrap();
    repo
}

/// `git commit` of a new file in `repo`, with the built house first on PATH: success.
fn commits(repo: &Path) -> bool {
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    common::git(repo, &["add", "-A"]);
    let bin = Path::new(env!("CARGO_BIN_EXE_house")).parent().unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    Command::new("git")
        .args([
            "commit",
            "-q",
            "-m",
            "docs: a file\n\nCo-Authored-By: Sam Example <sam@example.com>",
        ])
        .current_dir(repo)
        .env("PATH", path)
        .env("HOUSE_LOG_DIR", common::fresh("hooks-block-log"))
        .env_remove("CLAUDECODE")
        .status()
        .unwrap()
        .success()
}

/// No tools, and a test command that always fails: every commit has an R7 finding.
const FAILING: &str = "[tools]\ncommit = []\npush = []\n\n[tests]\ncommit = [[\"false\"]]\n";

#[test]
fn with_block_on_a_failing_check_stops_the_commit() {
    let repo = initialised(
        "hooks-block-on",
        &format!("{FAILING}\n[hooks]\nblock = true\n"),
    );
    for name in ["pre-commit", "commit-msg", "pre-push"] {
        let text = std::fs::read_to_string(repo.join(".git/hooks").join(name)).unwrap();
        assert!(!text.contains("|| true"), "{name}: {text}");
    }
    assert!(!commits(&repo), "the commit went through");
}

#[test]
fn without_block_the_same_commit_goes_through() {
    let repo = initialised("hooks-block-off", FAILING);
    assert!(commits(&repo), "a report-only hook stopped the commit");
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
            .any(|l| l.ends_with("add this line to it: house check --stage push")),
        "{said:#?}"
    );
}
