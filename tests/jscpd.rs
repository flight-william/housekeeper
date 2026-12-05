//! R5 through the stage check, with jscpd 5.4.3 when installed.

mod common;
#[path = "jscpd/markers.rs"]
mod markers;
#[path = "jscpd/removals.rs"]
mod removals;
#[path = "jscpd/scan.rs"]
mod scan;
#[path = "jscpd/stages.rs"]
mod stages;

use house::adapter::{Adapter, Context, Language, Stage};
use house::adapters::jscpd::Jscpd;
use house::finding::{Finding, Place};
use house::{adapters, cli};
use std::path::Path;
use std::process::Command;

const CODE: &str = include_str!("fixtures/jscpd/copy.ts");

fn installed() -> bool {
    let found = Command::new("jscpd")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !found {
        eprintln!("note: jscpd is not installed; skipping the run on a repo");
    }
    found
}

fn write(root: &Path, name: &str, content: &str) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn assert_ten_line_copy(finding: &Finding, path: &str, line: u32, peer: &str) {
    assert_eq!(finding.rule, "R5");
    assert_eq!(finding.place, Place::File(path.into()));
    assert_eq!(finding.line, Some(line));
    assert_eq!(finding.measure.as_ref().unwrap().value, 10.0);
    assert_eq!(
        finding.what,
        format!("10 duplicated lines ({line}–{}), also at {peer}", line + 9)
    );
}

#[test]
fn a_staged_copy_of_an_untouched_file_is_one_r5_finding() {
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-stage");
    write(&root, ".house.toml", "[tools]\ncommit = [\"jscpd\"]\n");
    write(&root, "src/a.ts", CODE);
    common::git(&root, &["add", "-A"]);
    common::git(&root, &["commit", "-qm", "original"]);
    write(&root, "src/c d: warning: Found.ts", CODE);
    common::git(&root, &["add", "-A"]);

    let report = cli::check(&root, Stage::Commit, adapters::all());
    let found = report.findings();
    assert_eq!(found.len(), 1, "{}", report.text());
    let finding = found[0];
    assert_ten_line_copy(finding, "src/c d: warning: Found.ts", 1, "src/a.ts:1–10");
    assert_eq!(
        finding.fix,
        "keep one definition and use it from both places"
    );
    assert_eq!(finding.tool_rule, "jscpd");
    assert_eq!(report.exit(), 1, "{}", report.text());
}

#[test]
fn a_clone_between_two_staged_files_is_reported_at_both_paths() {
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-both");
    write(&root, ".house.toml", "[tools]\ncommit = [\"jscpd\"]\n");
    write(&root, "src/b.ts", CODE);
    write(&root, "src/a.ts", CODE);
    common::git(&root, &["add", "-A"]);

    let report = cli::check(&root, Stage::Commit, adapters::all());
    let found = report.findings();
    assert_eq!(found.len(), 2, "{}", report.text());
    assert_ten_line_copy(found[0], "src/a.ts", 1, "src/b.ts:1–10");
    assert_ten_line_copy(found[1], "src/b.ts", 1, "src/a.ts:1–10");
}

#[test]
fn a_clone_outside_the_stage_is_reported_only_by_all() {
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-outside");
    write(&root, ".house.toml", "[tools]\ncommit = [\"jscpd\"]\n");
    write(&root, "src/a.ts", CODE);
    write(&root, "src/b.ts", CODE);
    common::git(&root, &["add", "-A"]);
    common::git(&root, &["commit", "-qm", "old clones"]);
    write(&root, "src/new.ts", "export const unique = 42;\n");
    common::git(&root, &["add", "-A"]);

    let report = cli::check(&root, Stage::Commit, adapters::all());
    assert_eq!(report.exit(), 0, "{}", report.text());
    let report = cli::check_all(&root, adapters::all());
    assert_eq!(report.exit(), 1, "{}", report.text());
    let found = report.findings();
    assert_eq!(found.len(), 2, "{}", report.text());
    assert_ten_line_copy(found[0], "src/a.ts", 1, "src/b.ts:1–10");
    assert_ten_line_copy(found[1], "src/b.ts", 1, "src/a.ts:1–10");
}

#[test]
fn only_code_in_the_repo_selects_jscpd_in_the_starter() {
    let mut ctx = Context {
        root: "/repo".into(),
        stage: Stage::Commit,
        files: vec!["README.md".into(), "package.json".into(), "bin/tool".into()],
        push_range: None,
        languages: Default::default(),
    };
    let adapter = Jscpd::default();
    assert!(
        !adapter.has_starter_input(&ctx),
        "there is no code to check"
    );
    for (file, language) in [
        ("bin/tool", Language::Node),
        ("bin/tool", Language::Python),
        ("bin/tool", Language::Shell),
    ] {
        ctx.languages.insert(file.into(), language);
        assert!(adapter.has_starter_input(&ctx), "{language:?} first line");
    }
    ctx.languages.clear();
    ctx.files.push("src/stub.pyi".into());
    assert!(adapter.has_starter_input(&ctx));
}

#[test]
fn jscpd_only_has_a_command_after_preparing_its_scan() {
    let ctx = Context {
        root: "/repo".into(),
        stage: Stage::Commit,
        files: vec!["a.ts".into()],
        push_range: None,
        languages: Default::default(),
    };
    assert!(
        Jscpd::default().command(&ctx).is_none(),
        "a scan is required before building a command"
    );
}

#[test]
fn the_repos_jscpd_config_cannot_hide_a_clone() {
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-config");
    write(&root, ".house.toml", "[tools]\ncommit = [\"jscpd\"]\n");
    write(&root, ".jscpd.json", "{\"ignore\":[\"**\"]}\n");
    write(&root, "a.ts", CODE);
    write(&root, "b.ts", CODE);
    common::git(&root, &["add", "-A"]);

    let report = cli::check(&root, Stage::Commit, adapters::all());
    let found = report.findings();
    assert_eq!(found.len(), 2, "{}", report.text());
    assert_ten_line_copy(found[0], "a.ts", 1, "b.ts:1–10");
    assert_ten_line_copy(found[1], "b.ts", 1, "a.ts:1–10");
    assert_eq!(report.exit(), 1, "{}", report.text());
}

#[test]
fn a_missing_jscpd_cannot_check_even_in_a_node_repo() {
    let root = common::repo("jscpd-missing");
    write(&root, ".house.toml", "[tools]\ncommit = [\"jscpd\"]\n");
    write(&root, "package.json", "{}\n");
    write(&root, "a.ts", CODE);
    common::git(&root, &["add", "-A"]);

    let output = Command::new(env!("CARGO_BIN_EXE_house"))
        .args(["check", "--stage", "commit"])
        .current_dir(&root)
        .env("PATH", "/usr/bin:/bin")
        .env("HOUSE_LOG_DIR", common::fresh("jscpd-missing-log"))
        .output()
        .unwrap();
    let reply = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(2), "{reply}");
    assert!(
        reply.contains("jscpd is not installed. fix: brew install jscpd"),
        "{reply}"
    );
}

#[test]
fn an_excluded_third_copy_does_not_hide_the_pair_outside() {
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-excluded");
    write(
        &root,
        ".house.toml",
        "[tools]\ncommit = [\"jscpd\"]\n[paths]\nexclude = [\"tests/fixtures/\"]\n",
    );
    write(&root, "tests/fixtures/a.ts", CODE);
    common::git(&root, &["add", "-A"]);
    common::git(&root, &["commit", "-qm", "excluded original"]);
    write(&root, "z/b.ts", CODE);
    write(&root, "z/c.ts", CODE);
    common::git(&root, &["add", "-A"]);

    let report = cli::check(&root, Stage::Commit, adapters::all());
    let found = report.findings();
    assert_eq!(found.len(), 2, "{}", report.text());
    assert_ten_line_copy(found[0], "z/b.ts", 1, "z/c.ts:1–10");
    assert_ten_line_copy(found[1], "z/c.ts", 1, "z/b.ts:1–10");
}

#[test]
fn a_node_script_named_by_its_first_line_is_compared_with_javascript() {
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-shebang");
    write(&root, ".house.toml", "[tools]\ncommit = [\"jscpd\"]\n");
    let body = CODE.replace(": number", "");
    write(&root, "src/original.js", &body);
    common::git(&root, &["add", "-A"]);
    common::git(&root, &["commit", "-qm", "original"]);
    write(
        &root,
        "bin/copy",
        &format!("#!/usr/bin/env -S node\n{body}"),
    );
    common::git(&root, &["add", "-A"]);

    let report = cli::check(&root, Stage::Commit, adapters::all());
    let found = report.findings();
    assert_eq!(found.len(), 1, "{}", report.text());
    assert_ten_line_copy(found[0], "bin/copy", 2, "src/original.js:1–10");
}

#[test]
fn a_test_copy_does_not_hide_the_production_pair() {
    if !installed() {
        return;
    }
    for test_file in ["tests/a.ts", "specs/a.test.ts"] {
        let root = common::repo("jscpd-test-copy");
        write(
            &root,
            ".house.toml",
            "[tools]\ncommit = [\"jscpd\"]\n[paths]\ntests = [\"tests/\", \"**/*.test.ts\"]\n",
        );
        for file in [test_file, "z/b.ts", "z/c.ts"] {
            write(&root, file, CODE);
        }
        common::git(&root, &["add", "-A"]);

        let report = cli::check(&root, Stage::Commit, adapters::all());
        assert_eq!(report.exit(), 1, "{test_file}: {}", report.text());
        let found = report.findings();
        assert_eq!(found.len(), 2, "{test_file}: {}", report.text());
        assert_ten_line_copy(found[0], "z/b.ts", 1, "z/c.ts:1–10");
        assert_ten_line_copy(found[1], "z/c.ts", 1, "z/b.ts:1–10");
    }
}

#[test]
fn a_staged_test_copy_is_ignored_with_either_kind_of_original() {
    if !installed() {
        return;
    }
    for original in ["src/original.ts", "tests/original.ts"] {
        let root = common::repo("jscpd-ignored-test");
        write(
            &root,
            ".house.toml",
            "[tools]\ncommit = [\"jscpd\"]\n[paths]\ntests = [\"tests/\"]\n",
        );
        write(&root, original, CODE);
        common::git(&root, &["add", "-A"]);
        common::git(&root, &["commit", "-qm", "original"]);
        write(&root, "tests/copy.ts", CODE);
        write(&root, "src/new.ts", "export const unique = 42;\n");
        common::git(&root, &["add", "-A"]);

        let report = cli::check(&root, Stage::Commit, adapters::all());
        assert_eq!(report.exit(), 0, "{original}: {}", report.text());
        assert_eq!(
            report.tools[0].exit,
            Some(0),
            "jscpd ran on production code"
        );
    }
}

#[test]
fn r3_still_checks_a_test_file() {
    let root = common::repo("jscpd-r3-tests");
    write(
        &root,
        ".house.toml",
        "[tools]\ncommit = [\"jscpd\", \"r3\"]\n[paths]\ntests = [\"tests/\"]\n",
    );
    write(&root, "tests/long.ts", &"// line\n".repeat(401));
    common::git(&root, &["add", "-A"]);

    let report = cli::check(&root, Stage::Commit, adapters::all());
    let found = report.findings();
    assert_eq!(found.len(), 1, "{}", report.text());
    assert_eq!(found[0].rule, "R3");
    assert_eq!(found[0].place, Place::File("tests/long.ts".into()));
    assert_eq!(report.exit(), 1, "{}", report.text());
}

#[test]
fn jscpd_skips_a_stage_whose_only_code_is_test_code() {
    let root = common::repo("jscpd-test-only");
    write(
        &root,
        ".house.toml",
        "[tools]\ncommit = [\"jscpd\"]\n[paths]\ntests = [\"tests/\"]\n",
    );
    write(&root, "tests/copy.ts", CODE);
    common::git(&root, &["add", "-A"]);

    let report = cli::check(&root, Stage::Commit, adapters::all());
    assert!(report.tools[0].skipped, "{:?}", report.tools[0]);
    assert_eq!(report.tools[0].exit, None);
    assert_eq!(report.exit(), 0, "{}", report.text());
}

#[test]
fn removing_the_test_path_setting_checks_those_files_again() {
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-test-paths-removed");
    let config = "[tools]\ncommit = [\"jscpd\"]\n[paths]\nexclude = []\n";
    write(
        &root,
        ".house.toml",
        &format!("{config}tests = [\"tests/\"]\n"),
    );
    write(&root, "tests/a.ts", CODE);
    write(&root, "tests/b.ts", CODE);
    common::git(&root, &["add", "-A"]);
    let report = cli::check(&root, Stage::Commit, adapters::all());
    assert_eq!(report.exit(), 0, "{}", report.text());

    write(&root, ".house.toml", config);
    common::git(&root, &["add", ".house.toml"]);
    let report = cli::check(&root, Stage::Commit, adapters::all());
    assert_eq!(report.exit(), 1, "{}", report.text());
    assert_eq!(report.findings()[0].rule, "R5");
    assert_eq!(report.findings()[0].place, Place::File("tests/a.ts".into()));
}
