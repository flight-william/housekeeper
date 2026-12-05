//! The formatter owns a Swift file's layout. Apple's swift format and SwiftFormat each
//! write code that three default SwiftLint rules reject: a trailing comma in a
//! multi-line collection (`trailing_comma`), an opening brace on its own line after a
//! wrapped declaration (`opening_brace`), and closure parameters moved to the line
//! after the brace (`closure_parameter_position`). So `house init` writes a
//! `.swiftlint.yml` that turns those three off, where the repo has Swift files and no
//! `.swiftlint.yml`: a setting the repo can read and change, not a finding house drops
//! out of sight. An existing `.swiftlint.yml` is left alone, and the lines are printed.
//!
//! The fixtures are each formatter's own output (swift format 6 and SwiftFormat 0.64,
//! default settings) and pass that formatter's lint.

mod common;

use house::adapter::Stage;
use house::{cli, init};
use std::path::{Path, PathBuf};
use std::process::Command;

const APPLE: &str = include_str!("fixtures/swift_layout/swift_format.swift");
const NICK: &str = include_str!("fixtures/swift_layout/swiftformat.swift");

const LAYOUT: [&str; 3] = [
    "R2 swiftlint closure_parameter_position",
    "R2 swiftlint opening_brace",
    "R2 swiftlint trailing_comma",
];

/// A repo holding `files`, staged.
fn repo(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = common::repo(name);
    for (path, text) in files {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    common::git(&root, &["add", "-A"]);
    root
}

/// What `house init` printed; what it wrote is staged after it.
fn init(root: &Path) -> Vec<String> {
    let said = init::init(root, house::adapters::all()).unwrap();
    common::git(root, &["add", "-A"]);
    said
}

/// The house and tool rules `house check --stage commit` reports, with `[tools] commit`
/// naming `tools`, each once.
fn rules(root: &Path, tools: &str) -> Vec<String> {
    std::fs::write(
        root.join(".house.toml"),
        format!("[tools]\ncommit = [{tools}]\n"),
    )
    .unwrap();
    common::git(root, &["add", "-A"]);
    let report = cli::check(root, Stage::Commit, house::adapters::all());
    assert!(report.cannots().is_empty(), "{}", report.text());
    let mut rules: Vec<String> = report
        .findings()
        .iter()
        .map(|f| format!("{} {}", f.rule, f.tool_rule))
        .collect();
    rules.sort();
    rules.dedup();
    rules
}

#[test]
fn swiftlint_by_default_rejects_each_formatters_layout() {
    let apple = repo("swift-layout-default-apple", &[("Ledger.swift", APPLE)]);
    assert_eq!(rules(&apple, "\"swiftlint\""), LAYOUT);
    let nick = repo("swift-layout-default-nick", &[("Ledger.swift", NICK)]);
    assert_eq!(rules(&nick, "\"swiftlint\""), LAYOUT);
}

#[test]
fn after_init_swift_formats_output_passes_swiftlint() {
    let root = repo("swift-layout-init-apple", &[("Ledger.swift", APPLE)]);
    let said = init(&root);
    assert!(
        said.iter()
            .any(|l| l.starts_with("house init: wrote .swiftlint.yml")),
        "{said:?}"
    );
    let got = rules(&root, "\"swift-format\", \"swiftlint\"");
    assert!(got.is_empty(), "{got:?}");
}

fn swiftformat_installed() -> bool {
    let ok = Command::new("swiftformat")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        eprintln!("note: swiftformat is not installed; skipping the real SwiftFormat run");
    }
    ok
}

#[test]
fn after_init_swiftformats_output_passes_swiftlint() {
    // SwiftLint's half runs everywhere: SwiftFormat's output passes it after init.
    let root = repo(
        "swift-layout-init-nick",
        &[("Ledger.swift", NICK), (".swiftformat", "")],
    );
    init(&root);
    assert!(rules(&root, "\"swiftlint\"").is_empty());
    if swiftformat_installed() {
        let got = rules(&root, "\"swiftformat\", \"swiftlint\"");
        assert!(got.is_empty(), "{got:?}");
    }
}

#[test]
fn the_written_settings_turn_off_only_the_three_layout_rules() {
    let root = repo("swift-layout-text", &[("Ledger.swift", APPLE)]);
    init(&root);
    let text = std::fs::read_to_string(root.join(".swiftlint.yml")).unwrap();
    let off: Vec<&str> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- "))
        .collect();
    assert_eq!(
        off,
        [
            "trailing_comma",
            "opening_brace",
            "closure_parameter_position"
        ]
    );
    assert!(text.contains("disabled_rules:\n"), "{text}");
}

#[test]
fn an_existing_swiftlint_yml_is_left_and_the_lines_are_printed() {
    let mine = "line_length: 140\n";
    let root = repo(
        "swift-layout-existing",
        &[("Ledger.swift", APPLE), (".swiftlint.yml", mine)],
    );
    let said = init(&root);
    assert_eq!(
        std::fs::read_to_string(root.join(".swiftlint.yml")).unwrap(),
        mine
    );
    assert!(
        said.iter()
            .any(|l| l.contains(".swiftlint.yml already exists")
                && l.contains("trailing_comma, opening_brace, closure_parameter_position")),
        "{said:?}"
    );
    // A config with `only_rules` cannot also have `disabled_rules` (SwiftLint fails to
    // read it), so the advice names that case too.
    assert!(said.iter().any(|l| l.contains("only_rules")), "{said:?}");
}

/// A root `.swiftlint.yml` would pass its `disabled_rules` down into a folder's own
/// settings, overriding that folder's choice (`trailing_comma: mandatory_comma: true`):
/// with any `.swiftlint.yml` in the repo, none is written.
#[test]
fn a_nested_swiftlint_yml_is_left_and_no_root_one_is_written() {
    let mine = "trailing_comma:\n  mandatory_comma: true\n";
    let root = repo(
        "swift-layout-nested",
        &[("Sub/Ledger.swift", APPLE), ("Sub/.swiftlint.yml", mine)],
    );
    let said = init(&root);
    assert!(!root.join(".swiftlint.yml").exists());
    assert!(
        said.iter()
            .any(|l| l.contains("Sub/.swiftlint.yml already exists")),
        "{said:?}"
    );
}

#[test]
fn a_repo_without_swift_gets_no_swiftlint_yml() {
    let root = repo("swift-layout-none", &[("main.py", "x = 1\n")]);
    let said = init(&root);
    assert!(!root.join(".swiftlint.yml").exists());
    assert!(
        !said
            .iter()
            .any(|l| l.starts_with("house init: wrote .swiftlint.yml")
                || l.starts_with("house init: .swiftlint.yml")),
        "{said:?}"
    );
}
