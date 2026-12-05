//! `house doctor` (owner, 2026-12-05, Phase 0): each hook house expects is installed and
//! calls house; where `.house.toml` asks to block, it blocks, shown by a planted failing
//! commit in a throwaway repo stopped by the repo's own pre-commit hook; and the tools
//! the repo needs are installed (`house tools`). Exit 0 healthy, 1 something to fix,
//! 2 cannot tell.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

/// No tools to need, so the PATH below decides nothing about them.
const NO_TOOLS: &str = "[tools]\ncommit = []\npush = []\n";

/// A repo holding `config` as `.house.toml`, its hooks from `house init`.
fn initialised(name: &str, config: &str) -> PathBuf {
    let repo = common::repo(name);
    let hooks = repo.join(".git/hooks");
    if hooks.exists() {
        std::fs::remove_dir_all(&hooks).unwrap();
    }
    std::fs::write(repo.join(".house.toml"), config).unwrap();
    house::init::init_with_owner(&repo, house::adapters::all(), None).unwrap();
    repo
}

/// `house doctor` in `repo`, the built house first on PATH: (exit, stdout lines).
fn doctor(repo: &Path) -> (i32, Vec<String>) {
    let bin = Path::new(env!("CARGO_BIN_EXE_house")).parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_house"))
        .arg("doctor")
        .current_dir(repo)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("HOUSE_LOG_DIR", common::fresh("doctor-log"))
        .env_remove("CLAUDECODE")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (
        out.status.code().unwrap_or(-1),
        text.lines().map(str::to_string).collect(),
    )
}

#[test]
fn after_init_the_report_only_hooks_and_no_tools_are_healthy() {
    let repo = initialised("doctor-fresh", NO_TOOLS);
    let (exit, lines) = doctor(&repo);
    assert_eq!(
        lines,
        [
            "house doctor: pre-commit: calls house, report-only",
            "house doctor: commit-msg: calls house, report-only",
            "house doctor: pre-push: calls house, report-only",
            "house doctor: tools: none needed",
        ],
    );
    assert_eq!(exit, 0);
}

#[test]
fn a_missing_hook_is_to_fix_with_house_init() {
    let repo = initialised("doctor-missing", NO_TOOLS);
    std::fs::remove_file(repo.join(".git/hooks/pre-push")).unwrap();
    let (exit, lines) = doctor(&repo);
    assert!(
        lines.contains(&"house doctor: pre-push: missing. fix: run house init".to_string()),
        "{lines:#?}"
    );
    assert_eq!(exit, 1);
}

#[test]
fn report_only_hooks_where_the_repo_asks_to_block_are_to_fix() {
    let repo = initialised("doctor-asks-block", NO_TOOLS);
    std::fs::write(
        repo.join(".house.toml"),
        format!("{NO_TOOLS}\n[hooks]\nblock = true\n"),
    )
    .unwrap();
    let (exit, lines) = doctor(&repo);
    assert!(
        lines[0]
            .starts_with("house doctor: pre-commit: report-only, but .house.toml asks to block."),
        "{lines:#?}"
    );
    assert_eq!(exit, 1);
}

const BLOCK: &str = "[tools]\ncommit = []\npush = []\n\n[hooks]\nblock = true\n";

#[test]
fn a_blocking_pre_commit_is_shown_to_stop_a_planted_failing_commit() {
    let repo = initialised("doctor-proven", BLOCK);
    let (exit, lines) = doctor(&repo);
    assert_eq!(
        lines[0],
        "house doctor: pre-commit: calls house, blocking; stopped a planted failing commit",
        "{lines:#?}"
    );
    assert_eq!(exit, 0, "{lines:#?}");
}

#[test]
fn a_pre_commit_that_only_looks_blocking_is_caught_by_the_planted_commit() {
    let repo = initialised("doctor-looks", BLOCK);
    // The house line is there and nothing exits 0 after it, but `true` ends the
    // script, so git sees 0 and commits.
    std::fs::write(
        repo.join(".git/hooks/pre-commit"),
        "#!/bin/sh\nhouse check --stage commit\ntrue\n",
    )
    .unwrap();
    let (exit, lines) = doctor(&repo);
    assert!(
        lines[0].starts_with("house doctor: pre-commit: did not stop a planted failing commit."),
        "{lines:#?}"
    );
    assert_eq!(exit, 1);
}

#[test]
fn a_needed_tool_not_installed_is_to_fix_with_its_install_line() {
    let repo = initialised(
        "doctor-tool",
        "[tools]\ncommit = [\"shellcheck\"]\npush = []\n",
    );
    std::fs::write(repo.join("a.sh"), "echo hi\n").unwrap();
    common::git(&repo, &["add", "a.sh"]);
    let (exit, lines) = doctor(&repo);
    assert_eq!(
        lines.last().unwrap(),
        "house doctor: tools: shellcheck missing. fix: brew install shellcheck",
        "{lines:#?}"
    );
    assert_eq!(exit, 1);
}
