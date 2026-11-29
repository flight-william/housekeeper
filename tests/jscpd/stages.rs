use super::{CODE, assert_ten_line_copy, installed, write};
use crate::common;
use house::adapter::Stage;
use house::reply::Report;
use house::{adapters, cli};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[path = "runtime.rs"]
mod runtime;

const MESSAGE: &str = "app: change code\n\nWhy: exercise the check.\nProof: fixture.\nUndo: restore the previous tree.";

fn repo(name: &str, original: &str, content: &str) -> PathBuf {
    let root = common::repo(name);
    write(
        &root,
        ".house.toml",
        "[tools]\ncommit = [\"jscpd\"]\npush = [\"jscpd\"]\n",
    );
    write(&root, original, content);
    common::git(&root, &["add", "-A"]);
    common::git(&root, &["commit", "-qm", MESSAGE]);
    root
}

fn stage_copy(root: &Path, file: &str, code: &str) {
    write(root, file, code);
    common::git(root, &["add", file]);
}

fn check_commit(root: &Path) -> Report {
    cli::check(root, Stage::Commit, adapters::all())
}

fn git_text(root: &Path, args: &[&str]) -> String {
    house::run::git(root, args).unwrap().stdout.trim().into()
}

fn ref_line(local: &str, remote: &str) -> String {
    format!("refs/heads/feature {local} refs/heads/feature {remote}\n")
}

pub(super) fn check_cli(root: &Path, args: &[&str], input: &str, scratch: &Path) -> (i32, String) {
    check_cli_with_env(root, args, input, scratch, &[])
}

fn check_cli_with_env(
    root: &Path,
    args: &[&str],
    input: &str,
    scratch: &Path,
    env: &[(&str, &str)],
) -> (i32, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_house"))
        .args(["check"])
        .args(args)
        .current_dir(root)
        .env("GIT_DIR", "/nonexistent")
        .env("TMPDIR", scratch)
        .env("HOUSE_LOG_DIR", common::fresh("jscpd-stage-log"))
        .env_remove("CLAUDECODE")
        .env_remove("GITHUB_ACTIONS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .envs(env.iter().copied())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}

fn assert_copy(report: &Report, path: &str, peer: &str) {
    assert_eq!(report.exit(), 1, "{}", report.text());
    let found = report.findings();
    assert_eq!(found.len(), 1, "{}", report.text());
    assert_ten_line_copy(found[0], path, 1, peer);
}

#[test]
fn an_unstaged_deletion_cannot_hide_the_index_copy() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-index-deleted-original", "src/a.ts", CODE);
    stage_copy(&root, "src/c.ts", CODE);
    std::fs::remove_file(root.join("src/a.ts")).unwrap();
    assert_copy(&check_commit(&root), "src/c.ts", "src/a.ts:1–10");
}

#[test]
fn a_move_with_only_the_destination_staged_leaves_a_copy_in_the_index() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-index-partial-move", "src/b.ts", CODE);
    write(&root, "src/b.ts", "export const remaining = 1;\n");
    stage_copy(&root, "src/c.ts", CODE);
    assert_copy(&check_commit(&root), "src/c.ts", "src/b.ts:1–10");
}

#[test]
fn an_unstaged_edit_cannot_make_the_staged_code_a_copy() {
    if !installed() {
        return;
    }
    let root = repo(
        "jscpd-index-false-clone",
        "src/b.ts",
        "export const only = 1;\n",
    );
    stage_copy(&root, "src/c.ts", CODE);
    write(&root, "src/b.ts", CODE);
    let report = check_commit(&root);
    assert_eq!(report.exit(), 0, "{}", report.text());
    assert_eq!(report.tools[0].exit, Some(0), "{}", report.text());
}

#[test]
fn push_checks_the_copy_in_the_pushed_commit() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-push-clone", "src/a.ts", CODE);
    let base = git_text(&root, &["rev-parse", "HEAD"]);
    stage_copy(&root, "src/c.ts", CODE);
    common::git(&root, &["commit", "-qm", MESSAGE]);
    let head = git_text(&root, &["rev-parse", "HEAD"]);
    write(&root, "src/a.ts", "export const remaining = 1;\n");

    let (status, reply) = check_cli(
        &root,
        &["--stage", "push"],
        &ref_line(&head, &base),
        &common::fresh("jscpd-push-tmp"),
    );
    assert_eq!(status, 1, "{reply}");
    assert!(
        reply.contains("R5 src/c.ts:1: 10 duplicated lines (1–10), also at src/a.ts:1–10"),
        "{reply}"
    );
}

#[test]
fn an_unstaged_copy_cannot_make_a_push_fail() {
    if !installed() {
        return;
    }
    let root = repo(
        "jscpd-push-false-clone",
        "src/a.ts",
        "export const only = 1;\n",
    );
    let base = git_text(&root, &["rev-parse", "HEAD"]);
    stage_copy(&root, "src/c.ts", CODE);
    common::git(&root, &["commit", "-qm", MESSAGE]);
    let head = git_text(&root, &["rev-parse", "HEAD"]);
    write(&root, "src/a.ts", CODE);

    runtime::assert_clean_push_ran_jscpd(&root, &ref_line(&head, &base));
}

#[test]
fn merge_checks_the_pull_requests_committed_tree() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-merge-clone", "src/a.ts", CODE);
    let base = git_text(&root, &["rev-parse", "HEAD"]);
    stage_copy(&root, "src/c.ts", CODE);
    common::git(&root, &["commit", "-qm", MESSAGE]);
    let head = git_text(&root, &["rev-parse", "HEAD"]);
    std::fs::remove_file(root.join("src/a.ts")).unwrap();

    let (status, reply) = check_cli(
        &root,
        &["--stage", "merge", "--config-from", &base],
        &ref_line(&head, &base),
        &common::fresh("jscpd-merge-tmp"),
    );
    assert_eq!(status, 1, "{reply}");
    assert!(
        reply.contains("R5 src/c.ts:1: 10 duplicated lines (1–10), also at src/a.ts:1–10"),
        "{reply}"
    );
}

#[test]
fn a_push_with_multiple_refs_and_no_base_for_one_uses_the_same_pushed_tree() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-unbounded-push", "src/a.ts", CODE);
    let head = git_text(&root, &["rev-parse", "HEAD"]);
    stage_copy(&root, "src/not-pushed.ts", CODE);
    let zero = "0".repeat(head.len());
    let refs = format!(
        "{}refs/heads/new {head} refs/heads/new {zero}\n",
        ref_line(&head, &head)
    );
    runtime::assert_clean_push_ran_jscpd(&root, &refs);
}

fn check_copy_of_extensionless_original(index: &str, working: &str) -> Report {
    let code = CODE.replace(": number", "");
    let root = repo(
        "jscpd-original-shebang",
        "bin/original",
        &format!("#!/usr/bin/env {index}\n{code}"),
    );
    write(
        &root,
        "bin/original",
        &format!("#!/usr/bin/env {working}\n{code}"),
    );
    stage_copy(&root, "src/c.js", &code);
    check_commit(&root)
}

#[test]
fn an_extensionless_original_with_a_node_shebang_in_the_index_is_scanned() {
    if !installed() {
        return;
    }
    let report = check_copy_of_extensionless_original("node", "zsh");
    assert_copy(&report, "src/c.js", "bin/original:2–11");
}

#[test]
fn a_node_shebang_only_in_the_working_tree_does_not_select_the_original() {
    if !installed() {
        return;
    }
    let report = check_copy_of_extensionless_original("zsh", "node");
    assert_eq!(report.exit(), 0, "{}", report.text());
    assert_eq!(report.tools[0].exit, Some(0), "{}", report.text());
}

#[test]
fn an_original_deleted_in_the_index_cannot_match_a_staged_file() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-staged-deletion", "src/a.ts", CODE);
    common::git(&root, &["rm", "src/a.ts"]);
    write(&root, "src/a.ts", CODE);
    stage_copy(&root, "src/c.ts", CODE);
    let report = check_commit(&root);
    assert_eq!(report.exit(), 0, "{}", report.text());
    assert_eq!(report.tools[0].exit, Some(0), "{}", report.text());
}

#[test]
fn all_compares_working_contents_of_tracked_paths_only() {
    if !installed() {
        return;
    }
    let root = repo(
        "jscpd-all-working-tree",
        "src/a.ts",
        "export const only = 1;\n",
    );
    stage_copy(&root, "src/c.ts", CODE);
    write(&root, "src/a.ts", CODE);
    write(&root, "src/untracked.ts", CODE);

    let report = cli::check_all(&root, adapters::all());
    assert_eq!(report.exit(), 1, "{}", report.text());
    let found = report.findings();
    assert_eq!(found.len(), 2, "{}", report.text());
    assert_ten_line_copy(found[0], "src/a.ts", 1, "src/c.ts:1–10");
    assert_ten_line_copy(found[1], "src/c.ts", 1, "src/a.ts:1–10");
}

#[test]
fn the_scan_leaves_no_scratch_folder_after_a_run() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-cleanup", "src/a.ts", CODE);
    stage_copy(&root, "src/c.ts", CODE);
    let scratch = common::fresh("jscpd-empty-scratch");
    let (status, reply) = check_cli(&root, &["--stage", "commit"], "", &scratch);
    assert_eq!(status, 1, "{reply}");
    assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0, "{reply}");
}

#[test]
fn the_scan_leaves_no_scratch_folder_when_a_later_blob_is_missing() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-prepare-error-cleanup", "src/original.ts", CODE);
    stage_copy(&root, "src/a.ts", CODE);
    stage_copy(&root, "src/b.ts", &format!("{CODE}// different blob\n"));
    // Drop the second staged blob in this throwaway repo. Preparation writes a.ts first.
    let oid = git_text(&root, &["rev-parse", ":src/b.ts"]);
    std::fs::remove_file(root.join(".git/objects").join(&oid[..2]).join(&oid[2..])).unwrap();

    let scratch = common::fresh("jscpd-empty-scratch");
    let (status, reply) = check_cli(&root, &["--stage", "commit"], "", &scratch);
    assert_eq!(status, 2, "{reply}");
    assert!(
        reply.contains("scan could not be prepared: \"src/b.ts\""),
        "{reply}"
    );
    assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0, "{reply}");
}

#[test]
fn the_index_scan_ignores_symbolic_links_and_gitlinks() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-index-links", "src/a.ts", CODE);
    std::os::unix::fs::symlink(CODE, root.join("a-link.ts")).unwrap();
    common::git(&root, &["add", "a-link.ts"]);
    let head = git_text(&root, &["rev-parse", "HEAD"]);
    common::git(
        &root,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{head},a-submodule.ts"),
        ],
    );
    common::git(&root, &["commit", "-qm", MESSAGE]);
    stage_copy(&root, "src/c.ts", CODE);

    assert_copy(&check_commit(&root), "src/c.ts", "src/a.ts:1–10");
}
