use super::{common, house};
use serde_json::Value;
use std::path::{Path, PathBuf};

const CODE: &str = include_str!("../fixtures/jscpd/copy.ts");
const SECOND: &str = r#"export function explainAddress(postal: string, region: string) {
  const numbered = postal.trim().toUpperCase();
  const regional = region.toLowerCase().replaceAll(" ", "_");
  const chars = [...regional];
  const remaining = chars.filter((char) => char !== "_");
  const rank = remaining.length + numbered.length;
  const sequence = [numbered, regional, rank];
  const label = sequence.join(" :: ");
  return label.substring(0, Math.min(50, label.length));
}
"#;
const PATHS: [&str; 5] = ["p/b.ts", "p/c.ts", "p/d.ts", "p/e.ts", "p/f.ts"];
const LIST: &str = ".house-excuses.toml";

fn installed() -> bool {
    let found = std::process::Command::new("jscpd")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !found {
        eprintln!("note: jscpd is not installed; skipping the run on a repo");
    }
    found
}

fn write_list(root: &Path, entries: &[(&str, Option<u32>)]) {
    let entries: String = entries.iter().map(|(file, lines)| {
        let value = lines.map_or_else(String::new, |value| format!("value = {value}\n"));
        format!("[[excuse]]\nrule = \"R5\"\nfile = \"{file}\"\n{value}deadline = \"2999-12-31\"\nreason = \"existing clone\"\n")
    }).collect();
    std::fs::write(root.join(LIST), entries).unwrap();
}

fn fixture(files: &[(&str, &str)], value: Option<u32>) -> (PathBuf, PathBuf) {
    let entries: Vec<_> = files.iter().map(|&(path, _)| (path, value)).collect();
    repo_with_excuses(files, &entries)
}

fn repo_with_excuses(
    files: &[(&str, &str)],
    entries: &[(&str, Option<u32>)],
) -> (PathBuf, PathBuf) {
    let root = common::repo("ex-jscpd-fixture");
    let log = common::fresh("ex-jscpd-log");
    std::fs::create_dir(root.join("p")).unwrap();
    std::fs::write(
        root.join(".house.toml"),
        "[tools]\ncommit = [\"jscpd\"]\npush = [\"jscpd\"]\n",
    )
    .unwrap();
    for &(path, content) in files {
        std::fs::write(root.join(path), content).unwrap();
    }
    write_list(&root, entries);
    common::git(&root, &["add", "-A"]);
    common::git(
        &root,
        &["commit", "-qm", "adopt excuses for existing copies"],
    );
    (root, log)
}

fn check(root: &Path, log: &Path, stage: &[&str]) -> (i32, Value) {
    let args = [&["check", "--json"][..], stage].concat();
    let (status, reply) = house(root, log, &args, &[]);
    (
        status,
        serde_json::from_str(&reply).unwrap_or_else(|error| panic!("{error}: {reply}")),
    )
}

fn assert_excused(root: &Path, log: &Path, stage: &[&str], count: usize) {
    let (status, reply) = check(root, log, stage);
    assert_eq!(status, 0, "{reply}");
    assert_eq!(reply["excused"], count, "{reply}");
}

fn assert_only_removed_member_stale(
    root: &Path,
    log: &Path,
    entries: &[(&str, Option<u32>)],
    removed: &str,
) {
    assert_excused(root, log, &["--stage", "commit"], 0);
    common::git(root, &["commit", "-qm", "remove one clone member"]);
    let (status, reply) = check(root, log, &["--all"]);
    assert_eq!(status, 1, "{removed}: {reply}");
    let survivors: Vec<_> = entries
        .iter()
        .copied()
        .filter(|(path, _)| *path != removed)
        .collect();
    assert_eq!(reply["excused"], survivors.len(), "{removed}: {reply}");
    let findings = reply["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{removed}: {reply}");
    assert_eq!(
        findings[0]["tool_rule"], "house excuse-stale",
        "{removed}: {reply}"
    );
    assert_eq!(
        findings[0]["what"],
        format!("stale excuse: R5 {removed} matches no finding"),
        "{removed}: {reply}"
    );
    write_list(root, &survivors);
    assert_excused(root, log, &["--all"], survivors.len());
}

fn fix_copy(root: &Path, file: &str) {
    std::fs::write(root.join(file), "export const unrelated = 42;\n").unwrap();
    common::git(root, &["add", file]);
}

fn after_member_removal(stage_removal: impl Fn(&Path, &str)) {
    for paths in [&PATHS[..3], &PATHS[..]] {
        let sources: Vec<_> = paths.iter().map(|&file| (file, CODE)).collect();
        let entries: Vec<_> = paths.iter().map(|&file| (file, Some(10))).collect();
        for removed in paths {
            let (root, log) = repo_with_excuses(&sources, &entries);
            assert_excused(&root, &log, &["--all"], paths.len());
            stage_removal(&root, removed);
            assert_only_removed_member_stale(&root, &log, &entries, removed);
        }
    }
}

#[test]
fn deleting_any_member_of_an_excused_group_only_retires_its_excuses() {
    if installed() {
        after_member_removal(|root, file| common::git(root, &["rm", "--", file]));
    }
}

#[test]
fn fixing_any_member_of_an_excused_group_only_retires_its_excuses() {
    if installed() {
        after_member_removal(fix_copy);
    }
}

#[test]
fn differently_bounded_helper_copies_remain_excused_after_removing_any_peer() {
    if !installed() {
        return;
    }
    let fixtures: Value =
        serde_json::from_str(include_str!("../fixtures/jscpd/removals.json")).unwrap();
    let case = fixtures["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "reviewer-region-abc")
        .unwrap();
    let paths = [("p/a.ts", 15), ("p/b.ts", 17), ("p/c.ts", 15)];
    let entries = paths.map(|(path, value)| (path, Some(value)));
    let sources = paths.map(|(path, _)| {
        let index = case["members"][&path[2..]].as_u64().unwrap() as usize;
        (path, fixtures["sources"][index].as_str().unwrap())
    });
    for &(removed, _) in &entries {
        for delete in [true, false] {
            let (root, log) = repo_with_excuses(&sources, &entries);
            assert_excused(&root, &log, &["--all"], 3);
            if delete {
                common::git(&root, &["rm", "--", removed]);
            } else {
                fix_copy(&root, removed);
            }
            assert_only_removed_member_stale(&root, &log, &entries, removed);
        }
    }
}

#[test]
fn a_new_member_is_reported_and_a_staged_peer_keeps_its_excuse() {
    use std::os::unix::fs::PermissionsExt;

    if !installed() {
        return;
    }
    let files = [("p/b.ts", CODE), ("p/c.ts", CODE), ("p/d.ts", CODE)];
    let (root, log) = fixture(&files, Some(10));
    assert_excused(&root, &log, &["--all"], 3);
    std::fs::write(root.join("p/e.ts"), CODE).unwrap();
    common::git(&root, &["add", "p/e.ts"]);

    let expected = [(
        "p/e.ts",
        10,
        "10 duplicated lines (1–10), also at p/b.ts:1–10",
    )];
    let commit = ["--stage", "commit"];
    let (status, reply) = check(&root, &log, &commit);
    assert_eq!(status, 1, "{reply}");
    assert_eq!(reply["excused"], 0, "{reply}");
    assert_findings(&reply, &expected);

    std::fs::set_permissions(root.join("p/b.ts"), std::fs::Permissions::from_mode(0o755)).unwrap();
    common::git(&root, &["add", "p/b.ts"]);
    let (status, reply) = check(&root, &log, &commit);
    assert_eq!(status, 1, "{reply}");
    assert_eq!(reply["excused"], 1, "{reply}");
    assert_findings(&reply, &expected);
}

#[test]
fn a_new_copy_can_increase_the_total_of_an_excused_file_in_the_stage() {
    use std::os::unix::fs::PermissionsExt;

    if !installed() {
        return;
    }
    let longer = format!("{CODE}{SECOND}");
    let (root, log) = fixture(&[("p/a.ts", &longer), ("p/b.ts", CODE)], Some(10));
    assert_excused(&root, &log, &["--all"], 2);
    std::fs::write(root.join("p/c.ts"), longer).unwrap();
    common::git(&root, &["add", "p/c.ts"]);
    let joining = (
        "p/c.ts",
        20,
        "20 duplicated lines (1–20), also at p/a.ts:1–20",
    );
    let commit = ["--stage", "commit"];
    let (status, only_new) = check(&root, &log, &commit);
    assert_eq!(status, 1, "{only_new}");
    assert_eq!(only_new["excused"], 0, "{only_new}");

    std::fs::set_permissions(root.join("p/a.ts"), std::fs::Permissions::from_mode(0o755)).unwrap();
    common::git(&root, &["add", "p/a.ts"]);
    let (status, reply) = check(&root, &log, &commit);
    assert_eq!(status, 1, "{reply}");
    assert_eq!(reply["excused"], 0, "{reply}");
    assert_findings(&only_new, &[joining]);
    assert_findings(
        &reply,
        &[
            (
                "p/a.ts",
                20,
                "20 duplicated lines (1–20), also at p/b.ts:1–10, p/c.ts:1–20",
            ),
            joining,
        ],
    );
}

fn assert_findings(reply: &Value, expected: &[(&str, u32, &str)]) {
    let findings = reply["findings"].as_array().unwrap();
    assert_eq!(findings.len(), expected.len(), "{reply}");
    for (finding, &(path, lines, what)) in findings.iter().zip(expected) {
        assert_eq!(finding["rule"], "R5", "{finding}");
        assert_eq!(finding["place"]["file"], path, "{finding}");
        assert_eq!(finding["line"], 1, "{finding}");
        assert_eq!(
            finding["measure"],
            serde_json::json!({
                "value": f64::from(lines), "unit": "lines", "limit": 8.0
            }),
            "{finding}"
        );
        assert_eq!(finding["what"], what, "{finding}");
    }
}

#[test]
fn an_excused_files_duplicated_lines_cannot_grow_past_its_recorded_total() {
    if !installed() {
        return;
    }
    let longer = format!("{CODE}{SECOND}");
    // The second function already lives in b.ts, so only a.ts needs to be staged.
    let (root, log) = fixture(&[("p/a.ts", CODE), ("p/b.ts", &longer)], Some(10));
    assert_excused(&root, &log, &["--all"], 2);
    std::fs::write(root.join("p/a.ts"), &longer).unwrap();
    common::git(&root, &["add", "p/a.ts"]);

    let (status, reply) = check(&root, &log, &["--stage", "commit"]);
    assert_eq!(status, 1, "{reply}");
    assert_eq!(reply["excused"], 0, "{reply}");
    assert_findings(
        &reply,
        &[(
            "p/a.ts",
            20,
            "20 duplicated lines (1–20), also at p/b.ts:1–20",
        )],
    );
}

#[test]
fn a_second_disjoint_clone_increases_the_excused_files_total() {
    if !installed() {
        return;
    }
    let (root, log) = repo_with_excuses(
        &[("p/a.ts", CODE), ("p/b.ts", CODE), ("p/c.ts", SECOND)],
        &[("p/a.ts", Some(10)), ("p/b.ts", Some(10))],
    );
    assert_excused(&root, &log, &["--all"], 2);
    let longer = format!("{CODE}export const unrelatedGap = true;\n{SECOND}");
    std::fs::write(root.join("p/a.ts"), longer).unwrap();
    common::git(&root, &["add", "p/a.ts"]);

    let (status, reply) = check(&root, &log, &["--stage", "commit"]);
    assert_eq!(status, 1, "{reply}");
    assert_eq!(reply["excused"], 0, "{reply}");
    assert_findings(
        &reply,
        &[(
            "p/a.ts",
            20,
            "20 duplicated lines (1–10, 12–21), also at p/b.ts:1–10, p/c.ts:1–10",
        )],
    );
}

#[test]
fn a_clone_shrinking_below_its_recorded_line_count_stays_excused() {
    if !installed() {
        return;
    }
    let longer = format!("{CODE}{SECOND}");
    let (root, log) = fixture(&[("p/a.ts", &longer), ("p/b.ts", &longer)], Some(20));
    assert_excused(&root, &log, &["--all"], 2);
    std::fs::write(root.join("p/a.ts"), CODE).unwrap();
    common::git(&root, &["add", "p/a.ts"]);
    assert_excused(&root, &log, &["--stage", "commit"], 1);
    assert_excused(&root, &log, &["--all"], 2);
}

#[test]
fn an_excuse_without_a_value_keeps_the_existing_unbounded_behavior() {
    if !installed() {
        return;
    }
    let longer = format!("{CODE}{SECOND}");
    let (root, log) = fixture(&[("p/a.ts", CODE), ("p/b.ts", &longer)], None);
    assert_excused(&root, &log, &["--all"], 2);
    std::fs::write(root.join("p/a.ts"), &longer).unwrap();
    common::git(&root, &["add", "p/a.ts"]);
    assert_excused(&root, &log, &["--stage", "commit"], 1);
}

#[test]
fn both_sides_of_an_existing_clone_can_be_excused_but_a_new_copy_cannot() {
    if !installed() {
        return;
    }
    let (repo, log) = fixture(&[("p/a.ts", CODE), ("p/b.ts", CODE)], Some(10));
    let write = |file: &str, text: &str| std::fs::write(repo.join(file), text).unwrap();

    let (status, reply) = house(&repo, &log, &["check", "--all"], &[]);
    assert_eq!(status, 0, "{reply}");
    assert!(reply.contains("nothing to fix, 2 excused"), "{reply}");

    let commit = || house(&repo, &log, &["check", "--stage", "commit"], &[]);
    for file in ["p/b.ts", "p/a.ts"] {
        write(file, &format!("{CODE}// Keep the cloned function.\n"));
        common::git(&repo, &["add", file]);
        let (status, reply) = commit();
        assert_eq!(status, 0, "{file}: {reply}");
        assert!(
            reply.contains("nothing to fix, 1 excused"),
            "{file}: {reply}"
        );
        common::git(&repo, &["commit", "-qm", "keep existing clone"]);
    }

    write("p/c.ts", CODE);
    common::git(&repo, &["add", "p/c.ts"]);
    let (status, reply) = check(&repo, &log, &["--stage", "commit"]);
    assert_eq!(status, 1, "{reply}");
    assert_findings(
        &reply,
        &[(
            "p/c.ts",
            10,
            "10 duplicated lines (1–10), also at p/a.ts:1–10",
        )],
    );
}
