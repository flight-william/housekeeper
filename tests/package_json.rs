//! A `package.json` change needs the owner's approval line only when it changes what
//! decides the checks: Prettier's settings (`prettier`), or which copy of a tool house
//! runs (`eslint`, `prettier`, `typescript`, `typescript-eslint` as anything but a
//! registry version, or an override naming one). A version bump, a new dependency, a
//! script: no line, so a dependency update merges without the owner. Decided from the
//! file's text alone, the same way every time. A file added, removed or not readable as
//! JSON is judged as a change to the checks.

mod common;

use house::approval::{check_package_json, package_json_guarded};

/// A message every R17 check passes.
const GOOD: &str = "app: add the file\n\nWhy: w.\nProof: p.\nUndo: u.\n";

const BASE: &str = r#"{
  "name": "app",
  "scripts": { "test": "vitest" },
  "dependencies": { "react": "^19.0.0" },
  "devDependencies": { "eslint": "^9.1.0", "prettier": "3.3.0", "typescript": "~5.6.0" },
  "prettier": { "semi": false }
}"#;

fn edit(from: &str, to: &str) -> String {
    assert!(BASE.contains(from), "{from}");
    BASE.replace(from, to)
}

fn guarded(new: &str) -> Vec<String> {
    package_json_guarded(Some(BASE), Some(new))
}

#[test]
fn version_bumps_new_dependencies_and_scripts_are_free() {
    for new in [
        edit(r#""^19.0.0""#, r#""^19.1.0""#),
        edit(r#""^9.1.0""#, r#""^9.2.0""#),
        edit(r#""3.3.0""#, r#""3.4.1""#),
        edit(r#""~5.6.0""#, r#"">=5.7.0 <6""#),
        edit(
            r#""react": "^19.0.0""#,
            r#""react": "^19.0.0", "zod": "^3.0.0""#,
        ),
        edit(r#""vitest""#, r#""vitest run""#),
        edit(
            r#""typescript": "~5.6.0""#,
            r#""typescript": "~5.6.0", "typescript-eslint": "^8.0.0""#,
        ),
    ] {
        assert!(guarded(&new).is_empty(), "{new}");
    }
}

#[test]
fn prettier_settings_and_tool_sources_are_guarded() {
    for (new, part) in [
        (edit(r#""semi": false"#, r#""semi": true"#), "prettier"),
        (
            edit(r#""^9.1.0""#, r#""npm:noop-eslint@1""#),
            "devDependencies.eslint",
        ),
        (
            edit(r#""3.3.0""#, r#""github:someone/prettier""#),
            "devDependencies.prettier",
        ),
        (
            edit(r#""~5.6.0""#, r#""file:../ts""#),
            "devDependencies.typescript",
        ),
        (
            edit(r#""~5.6.0""#, r#""https://example.com/ts.tgz""#),
            "devDependencies.typescript",
        ),
        (
            edit(
                r#""prettier": { "semi": false }"#,
                r#""prettier": { "semi": false }, "overrides": { "eslint": "npm:noop@1" }"#,
            ),
            "overrides.eslint",
        ),
        (
            edit(
                r#""prettier": { "semi": false }"#,
                r#""prettier": { "semi": false }, "pnpm": { "overrides": { "typescript-eslint>typescript": "link:../ts" } }"#,
            ),
            "pnpm.overrides.typescript-eslint>typescript",
        ),
        (
            edit(
                r#""prettier": { "semi": false }"#,
                r#""prettier": { "semi": false }, "resolutions": { "**/prettier": "1.0.0" }"#,
            ),
            "resolutions.**/prettier",
        ),
    ] {
        assert_eq!(guarded(&new), [part], "{new}");
    }
}

#[test]
fn a_package_json_added_removed_or_unreadable_is_guarded() {
    assert!(!package_json_guarded(None, Some(BASE)).is_empty());
    assert!(!package_json_guarded(Some(BASE), None).is_empty());
    assert!(!package_json_guarded(Some(BASE), Some("{ not json")).is_empty());
    assert!(!package_json_guarded(Some(BASE), Some("[1, 2]")).is_empty());
    assert!(package_json_guarded(Some(BASE), Some(BASE)).is_empty());
}

#[test]
fn a_guarded_change_needs_the_line_and_the_line_clears_it() {
    let new = edit(r#""semi": false"#, r#""semi": true"#);
    let f = check_package_json("web/package.json", Some(BASE), Some(&new), "m").unwrap();
    assert_eq!(f.rule, "R9");
    assert_eq!(
        f.what,
        "package.json changed what decides the checks (prettier) without the owner's approval line"
    );
    let ok = "m\n\nOwner-approved: 2026-12-05 \"go on package.json\"\n";
    assert!(check_package_json("web/package.json", Some(BASE), Some(&new), ok).is_none());
    let bump = edit(r#""^19.0.0""#, r#""^19.1.0""#);
    assert!(check_package_json("package.json", Some(BASE), Some(&bump), "m").is_none());
}

/// `house commit-msg` on staged changes: the same rule before the commit is made.
#[test]
fn at_commit_msg_a_bump_passes_and_a_settings_change_is_refused() {
    use std::process::Command;
    let dir = common::repo("pkg-commit-msg");
    std::fs::write(
        dir.join(".house.toml"),
        "[tools]\ncommit = []\npush = []\n[commit]\nmodels = [\"claude-opus-5-5\"]\n",
    )
    .unwrap();
    std::fs::write(dir.join("package.json"), BASE).unwrap();
    common::git(&dir, &["add", "-A"]);
    common::git(&dir, &["commit", "-q", "-m", "fixture"]);
    let run = |text: &str| {
        std::fs::write(dir.join("package.json"), text).unwrap();
        common::git(&dir, &["add", "package.json"]);
        std::fs::write(dir.join("MSG"), GOOD).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_house"))
            .args(["commit-msg", "MSG"])
            .current_dir(&dir)
            .env("HOUSE_LOG_DIR", dir.join("log"))
            .env_remove("CLAUDECODE")
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let bump = run(&edit(r#""3.3.0""#, r#""3.4.0""#));
    assert!(!bump.contains("package.json"), "{bump}");
    let loosened = run(&edit(r#""semi": false"#, r#""semi": true"#));
    assert!(
        loosened
            .contains("R9 package.json: package.json changed what decides the checks (prettier)"),
        "{loosened}"
    );
}
