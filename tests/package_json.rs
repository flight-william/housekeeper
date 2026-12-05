//! A `package.json` change needs the owner's approval line only when it could change
//! which programs the checks run, or how: Prettier's settings (`prettier`); any
//! dependency or override from anywhere but the npm registry (a local folder or tarball,
//! git, a URL, an `npm:` alias, `link:`, `workspace:`), since a tool, its plugins or its
//! parser could then be another program; `name` and `workspaces`, which can make a folder
//! of the repo stand in for a package; pnpm's `patchedDependencies` and
//! `packageExtensions`. A registry version bump, a new registry dependency, a script: no
//! line, so a dependency update merges without the owner. Decided from the file's text
//! alone, the same way every time. A file added, removed or not readable as JSON is
//! judged as a change to the checks.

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
        edit(r#""^9.1.0""#, r#""latest""#),
        edit(
            r#""prettier": { "semi": false }"#,
            r#""prettier": { "semi": false }, "packageManager": "pnpm@9.15.0+sha512.abc123""#,
        ),
        edit(r#""^9.1.0""#, r#""1.0.0-beta.2+build.5 || >=2 <3""#),
        edit(
            r#""prettier": { "semi": false }"#,
            r#""prettier": { "semi": false }, "overrides": { "espree": "10.0.1" }"#,
        ),
        edit(
            r#""typescript": "~5.6.0""#,
            r#""typescript": "~5.6.0", "typescript-eslint": "^8.0.0""#,
        ),
    ] {
        assert!(guarded(&new).is_empty(), "{new}");
    }
}

#[test]
fn settings_sources_and_stand_ins_are_guarded() {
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
                r#""prettier": { "semi": false }, "resolutions": { "**/prettier": "file:./p" }"#,
            ),
            "resolutions.**/prettier",
        ),
        // npm reads a leading `.` as a folder and a tarball name as a file.
        (edit(r#""^9.1.0""#, r#"".evil""#), "devDependencies.eslint"),
        (
            edit(r#""^9.1.0""#, r#""evil.tgz""#),
            "devDependencies.eslint",
        ),
        (edit(r#""^9.1.0""#, r#""~/evil""#), "devDependencies.eslint"),
        // Not one of the tools, but what a config imports or a tool depends on.
        (
            edit(
                r#""react": "^19.0.0""#,
                r#""react": "^19.0.0", "@eslint/js": "file:./noop""#,
            ),
            "dependencies.@eslint/js",
        ),
        (
            edit(
                r#""prettier": { "semi": false }"#,
                r#""prettier": { "semi": false }, "overrides": { "espree": "file:./evil" }"#,
            ),
            "overrides.espree",
        ),
        // A literal dotted key must not hide the nested override of the same path.
        (
            edit(
                r#""prettier": { "semi": false }"#,
                r#""prettier": { "semi": false }, "overrides": { "eslint": { "espree": "file:./evil" }, "eslint.espree": "^1" }"#,
            ),
            "overrides.eslint.espree",
        ),
        (
            edit(
                r#""prettier": { "semi": false }"#,
                r#""prettier": { "semi": false }, "packageManager": "pnpm@https://example.com/p.tgz""#,
            ),
            "packageManager",
        ),
        // An alias moved to another package is a swap.
        (
            BASE.replace(r#""react": "^19.0.0""#, r#""react": "npm:preact@^10.0.0""#),
            "dependencies.react",
        ),
        (edit(r#""name": "app""#, r#""name": "eslint""#), "name"),
        (
            edit(
                r#""name": "app","#,
                r#""name": "app", "workspaces": ["tools/*"],"#,
            ),
            "workspaces",
        ),
        (
            edit(
                r#""prettier": { "semi": false }"#,
                r#""prettier": { "semi": false }, "pnpm": { "patchedDependencies": { "eslint@9.1.0": "p.patch" } }"#,
            ),
            "pnpm.patchedDependencies",
        ),
        (
            edit(
                r#""prettier": { "semi": false }"#,
                r#""prettier": { "semi": false }, "pnpm": { "packageExtensions": { "eslint": { "dependencies": { "x": "1" } } } }"#,
            ),
            "pnpm.packageExtensions",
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

/// Dependabot and Renovate bump an npm alias's range: free while it names the same package.
#[test]
fn bumping_an_alias_to_the_same_package_is_free() {
    let old = r#"{ "dependencies": { "string-width-cjs": "npm:string-width@^4.2.0" } }"#;
    let new = r#"{ "dependencies": { "string-width-cjs": "npm:string-width@^4.2.3" } }"#;
    assert!(package_json_guarded(Some(old), Some(new)).is_empty());
    let moved = r#"{ "dependencies": { "string-width-cjs": "npm:evil-width@^4.2.3" } }"#;
    assert_eq!(
        package_json_guarded(Some(old), Some(moved)),
        ["dependencies.string-width-cjs"]
    );
}
