//! `house doctor` (owner, 2026-12-05, Phase 0): each hook house expects is installed and
//! calls house; where `.house.toml` asks to block, it blocks, shown by a planted failing
//! commit in a throwaway repo stopped by the repo's own pre-commit hook; and the tools
//! the repo needs are installed (`house tools`). Exit 0 healthy, 1 something to fix,
//! 2 cannot tell.

mod common;

use std::os::unix::fs::PermissionsExt;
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
    doctor_in(repo, None)
}

/// As `doctor`, with `CLAUDECODE` set to `agent` when given (a Claude Code session).
fn doctor_in(repo: &Path, agent: Option<&str>) -> (i32, Vec<String>) {
    let bin = Path::new(env!("CARGO_BIN_EXE_house")).parent().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_house"));
    cmd.arg("doctor")
        .current_dir(repo)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("HOUSE_LOG_DIR", common::fresh("doctor-log"))
        .env_remove("CLAUDECODE");
    if let Some(value) = agent {
        cmd.env("CLAUDECODE", value);
    }
    let out = cmd.output().unwrap();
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
            "house doctor: pre-commit: calls house",
            "house doctor: commit-msg: calls house",
            "house doctor: pre-push: calls house",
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
    // Proven by running, not read from the text: a report-only hook lets each planted
    // fault through.
    assert!(
        lines[0].starts_with("house doctor: pre-commit: did not stop a planted failing commit."),
        "{lines:#?}"
    );
    assert!(
        lines[1].starts_with("house doctor: commit-msg: did not stop a planted bad message."),
        "{lines:#?}"
    );
    assert!(
        lines[2].starts_with("house doctor: pre-push: did not stop a planted failing push."),
        "{lines:#?}"
    );
    assert_eq!(exit, 1);
}

const BLOCK: &str = "[tools]\ncommit = []\npush = []\n\n[hooks]\nblock = true\n";

#[test]
fn blocking_hooks_from_init_are_proven_to_stop_each_planted_fault() {
    let repo = initialised("doctor-proven", BLOCK);
    let (exit, lines) = doctor(&repo);
    assert_eq!(
        lines,
        [
            "house doctor: pre-commit: calls house, blocking: stopped a planted failing commit",
            "house doctor: commit-msg: calls house, blocking: stopped a planted bad message",
            "house doctor: pre-push: calls house, blocking: stopped a planted failing push, \
             let one that sends nothing through",
            "house doctor: tools: none needed",
        ],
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

#[test]
fn a_pre_push_without_gits_arguments_is_to_fix() {
    let repo = initialised("doctor-no-args", NO_TOOLS);
    std::fs::write(
        repo.join(".git/hooks/pre-push"),
        "#!/bin/sh\nhouse check --stage push || true\nexit 0\n",
    )
    .unwrap();
    let (exit, lines) = doctor(&repo);
    assert_eq!(
        lines[2],
        "house doctor: pre-push: calls house without the arguments git gives it. fix: make \
         its line: house check --stage push -- \"$@\" || true",
    );
    assert_eq!(exit, 1);
}

#[test]
fn a_blocking_pre_push_that_stops_an_up_to_date_push_is_caught() {
    let repo = initialised("doctor-uptodate", BLOCK);
    // Calls house with git's arguments (so it reads as wired), then refuses whenever
    // stdin is empty, as an up-to-date push gives it.
    std::fs::write(
        repo.join(".git/hooks/pre-push"),
        "#!/bin/sh\n: house check --stage push -- \"$@\"\nlines=$(cat)\n\
         [ -n \"$lines\" ] || exit 1\nprintf '%s\\n' \"$lines\" | exec house check --stage push -- \"$@\"\n",
    )
    .unwrap();
    let (exit, lines) = doctor(&repo);
    assert!(
        lines[2].starts_with("house doctor: pre-push: stopped a push that sends nothing"),
        "{lines:#?}"
    );
    assert_eq!(exit, 1);
}

#[test]
fn a_wrapper_that_hands_off_to_a_chained_hook_calling_house_is_wired() {
    let repo = initialised("doctor-chained", NO_TOOLS);
    let hooks = repo.join(".git/hooks");
    std::fs::rename(hooks.join("pre-push"), hooks.join("pre-push.chained")).unwrap();
    std::fs::write(
        hooks.join("pre-push"),
        "#!/bin/sh\n# a guard, then the repo's own hook\nexec \"$(dirname \"$0\")/pre-push.chained\" \"$@\"\n",
    )
    .unwrap();
    std::fs::set_permissions(
        hooks.join("pre-push"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let (exit, lines) = doctor(&repo);
    assert_eq!(
        lines[2], "house doctor: pre-push: calls house",
        "{lines:#?}"
    );
    assert_eq!(exit, 0, "{lines:#?}");
}

#[test]
fn a_commented_out_house_line_does_not_count() {
    let repo = initialised("doctor-comment", NO_TOOLS);
    std::fs::write(
        repo.join(".git/hooks/commit-msg"),
        "#!/bin/sh\n# house commit-msg \"$1\" || true\nexit 0\n",
    )
    .unwrap();
    let (exit, lines) = doctor(&repo);
    assert!(
        lines[1].starts_with("house doctor: commit-msg: does not call house."),
        "{lines:#?}"
    );
    assert_eq!(exit, 1);
}

/// Agents run doctor here: inside a Claude Code session the planted commits are still
/// doctor's own, not the agent's, so the proof holds.
#[test]
fn blocking_hooks_are_proven_from_inside_an_agent_session_too() {
    let repo = initialised("doctor-agent", BLOCK);
    let (exit, lines) = doctor_in(&repo, Some("1"));
    assert!(
        lines[..3]
            .iter()
            .all(|l| l.contains("calls house, blocking: stopped")),
        "{lines:#?}"
    );
    assert_eq!(exit, 0, "{lines:#?}");
}

/// The proof runs the three hooks house wires, never the repo's others: a post-commit
/// that writes outside the throwaway repo does not run.
#[test]
fn the_repos_other_hooks_do_not_run_in_the_proof() {
    let repo = initialised("doctor-others", BLOCK);
    let marker = common::fresh("doctor-marker").join("ran");
    let hook = repo.join(".git/hooks/post-commit");
    std::fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", marker.display())).unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (exit, lines) = doctor(&repo);
    assert_eq!(exit, 0, "{lines:#?}");
    assert!(!marker.exists(), "the repo's post-commit ran in the proof");
}
