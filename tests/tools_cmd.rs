//! `house tools`: the tools this repo needs, by the files it holds and `.house.toml`,
//! each said installed or missing with its install line, and one line that installs
//! every missing Homebrew one. It installs nothing itself. Exit 0 when nothing is
//! missing, 1 when something is.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A repo with `files` committed.
fn repo(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = common::repo(name);
    for (path, text) in files {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    common::git(&root, &["add", "-A"]);
    common::git(&root, &["commit", "-q", "--no-verify", "-m", "start"]);
    root
}

/// The PATH: a folder holding git (house needs it) and a stand-in for each of
/// `programs`, then `/bin`. Not `/usr/bin`, whose `swift` and `python3` would count as
/// installed tools.
fn path_with(programs: &[&str]) -> String {
    let bin = common::fresh("tools-cmd-bin");
    std::os::unix::fs::symlink("/usr/bin/git", bin.join("git")).unwrap();
    for program in programs {
        let file = bin.join(program);
        std::fs::write(&file, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    format!("{}:/bin", bin.display())
}

/// `house tools` in `root` with `path` as PATH: (exit, stdout lines).
fn tools(root: &Path, path: &str) -> (i32, Vec<String>) {
    let out = Command::new(env!("CARGO_BIN_EXE_house"))
        .arg("tools")
        .current_dir(root)
        .env("PATH", path)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (
        out.status.code().unwrap_or(-1),
        text.lines().map(str::to_string).collect(),
    )
}

#[test]
fn a_typescript_repo_needs_its_tools_and_not_pythons() {
    let root = repo("tools-ts", &[("src/a.ts", "export const a = 1;\n")]);
    let (exit, lines) = tools(&root, &path_with(&["prettier"]));
    assert!(
        lines.contains(&"house tools: prettier: installed".to_string()),
        "{lines:#?}"
    );
    assert!(
        lines.contains(&"house tools: eslint: missing. fix: brew install eslint".to_string()),
        "{lines:#?}"
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("house tools: ruff:")),
        "{lines:#?}"
    );
    assert_eq!(exit, 1, "{lines:#?}");
}

/// A repo whose `.house.toml` names `tools` for every stage.
fn configured(name: &str, tools: &[&str], files: &[(&str, &str)]) -> PathBuf {
    let list: Vec<String> = tools.iter().map(|t| format!("\"{t}\"")).collect();
    let config = format!("[tools]\ncommit = [{}]\n", list.join(", "));
    let mut all = vec![(".house.toml", config.as_str())];
    all.extend_from_slice(files);
    repo(name, &all)
}

#[test]
fn with_every_needed_tool_installed_it_exits_0_and_offers_no_install() {
    let root = configured("tools-all", &["eslint", "tsc"], &[("a.ts", "export {};\n")]);
    let (exit, lines) = tools(&root, &path_with(&["eslint", "tsc"]));
    assert_eq!(
        lines,
        [
            "house tools: eslint: installed",
            "house tools: tsc: installed"
        ],
    );
    assert_eq!(exit, 0);
}

#[test]
fn a_named_tool_with_no_file_is_not_needed_and_the_missing_share_one_brew_line() {
    let root = configured(
        "tools-some",
        &["ruff", "eslint", "tsc", "shellcheck"],
        &[("a.ts", "export {};\n")],
    );
    let (exit, lines) = tools(&root, &path_with(&[]));
    assert_eq!(
        lines,
        [
            "house tools: eslint: missing. fix: brew install eslint",
            "house tools: tsc: missing. fix: brew install typescript",
            "house tools: not needed here (no file for them): ruff, shellcheck",
            "house tools: to install the missing ones: brew install eslint typescript",
        ],
    );
    assert_eq!(exit, 1);
}

#[test]
fn in_a_node_package_the_repos_own_copy_counts_and_npm_installs_the_rest() {
    let root = configured(
        "tools-npm",
        &["eslint", "tsc", "gitleaks"],
        &[("package.json", "{}\n"), ("a.ts", "export {};\n")],
    );
    let bin = root.join("node_modules/.bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("eslint"), "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(bin.join("eslint"), std::fs::Permissions::from_mode(0o755)).unwrap();
    // tsc on PATH is not the repo's: a Node package runs only its own copy.
    let (exit, lines) = tools(&root, &path_with(&["tsc"]));
    assert_eq!(
        lines,
        [
            "house tools: eslint: installed",
            "house tools: tsc: missing. fix: npm install (add typescript to devDependencies)",
            "house tools: gitleaks: missing. fix: brew install gitleaks",
            "house tools: to install the missing ones: brew install gitleaks",
        ],
    );
    assert_eq!(exit, 1);
}

#[test]
fn outside_a_repo_it_cannot_tell_and_exits_2() {
    let dir = common::fresh("tools-no-repo");
    let (exit, lines) = tools(&dir, &path_with(&[]));
    assert_eq!(exit, 2, "{lines:#?}");
    assert!(lines[0].starts_with("house tools: cannot: "), "{lines:#?}");
}

#[test]
fn an_unknown_tool_in_house_toml_is_refused_as_a_check_refuses_it() {
    let root = configured("tools-unknown", &["eslnt"], &[("a.ts", "export {};\n")]);
    let (exit, lines) = tools(&root, &path_with(&[]));
    assert_eq!(exit, 2, "{lines:#?}");
    assert!(
        lines[0].starts_with("house tools: cannot: .house.toml names an unknown tool eslnt."),
        "{lines:#?}"
    );
}

#[test]
fn a_fix_that_is_not_one_formula_stays_on_its_own_line() {
    let root = configured(
        "tools-xcode",
        &["swiftlint", "swift-format"],
        &[("A.swift", "let a = 1\n")],
    );
    let (exit, lines) = tools(&root, &path_with(&[]));
    assert_eq!(
        lines,
        [
            "house tools: swiftlint: missing. fix: brew install swiftlint",
            "house tools: swift-format: missing. fix: brew install xcode (xcode-select --install)",
            "house tools: to install the missing ones: brew install swiftlint",
        ],
    );
    assert_eq!(exit, 1);
}

#[test]
fn a_tracked_link_or_a_deleted_file_needs_no_tool_as_check_all_skips_them() {
    let root = configured(
        "tools-gone",
        &["ruff", "shellcheck"],
        &[("a.sh", "echo hi\n")],
    );
    std::os::unix::fs::symlink("elsewhere.py", root.join("link.py")).unwrap();
    common::git(&root, &["add", "-A"]);
    common::git(&root, &["commit", "-q", "--no-verify", "-m", "link"]);
    std::fs::remove_file(root.join("a.sh")).unwrap();
    let (exit, lines) = tools(&root, &path_with(&[]));
    assert_eq!(
        lines,
        ["house tools: not needed here (no file for them): ruff, shellcheck"],
    );
    assert_eq!(exit, 0);
}

#[test]
fn after_init_in_a_repo_with_only_a_tsconfig_its_tools_are_needed() {
    let root = configured(
        "tools-tsconfig",
        &["prettier", "eslint", "tsc"],
        &[("tsconfig.json", "{}\n")],
    );
    let (exit, lines) = tools(&root, &path_with(&[]));
    assert_eq!(
        lines,
        [
            "house tools: prettier: missing. fix: brew install prettier",
            "house tools: eslint: missing. fix: brew install eslint",
            "house tools: tsc: missing. fix: brew install typescript",
            "house tools: to install the missing ones: brew install prettier eslint typescript",
        ],
    );
    assert_eq!(exit, 1);
}

#[test]
fn an_empty_path_entry_is_the_repo_folder_as_the_system_reads_it() {
    let root = configured(
        "tools-empty-entry",
        &["shellcheck"],
        &[("a.sh", "echo hi\n")],
    );
    std::fs::write(root.join("shellcheck"), "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(
        root.join("shellcheck"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let (exit, lines) = tools(&root, &format!(":{}", path_with(&[])));
    assert_eq!(lines, ["house tools: shellcheck: installed"]);
    assert_eq!(exit, 0);
}
