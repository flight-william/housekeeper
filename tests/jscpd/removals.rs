use super::stages::check_cli;
use super::{common, installed, write};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Deserialize)]
struct Fixtures {
    sources: Vec<String>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    members: BTreeMap<String, usize>,
    before: BTreeMap<String, u32>,
}

fn totals(root: &Path, scratch: &Path, name: &str) -> BTreeMap<String, u32> {
    let (status, text) = check_cli(root, &["--all", "--json"], "", scratch);
    let reply: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    let findings = reply["findings"].as_array().unwrap();
    assert_eq!(status, i32::from(!findings.is_empty()), "{name}: {reply}");
    let mut totals = BTreeMap::new();
    for finding in findings {
        assert_eq!(finding["rule"], "R5", "{name}: {finding}");
        let path = finding["place"]["file"].as_str().unwrap();
        let lines = finding["measure"]["value"].as_f64().unwrap() as u32;
        assert!(
            totals.insert(path.to_owned(), lines).is_none(),
            "{name}: duplicate finding for {path}: {reply}"
        );
    }
    totals
}

fn assert_after_removal(
    root: &Path,
    scratch: &Path,
    sources: &[String],
    case: &Case,
    gone: &[&str],
) {
    for path in gone {
        std::fs::remove_file(root.join(path)).unwrap();
    }
    let remaining = totals(root, scratch, &case.name);
    for (path, lines) in remaining {
        let before = case.before.get(&path).copied().unwrap_or_default();
        assert!(
            !gone.contains(&path.as_str()) && lines <= before,
            "{} minus {gone:?}: {path} changed from {before} to {lines}",
            case.name
        );
    }
    for path in gone {
        write(root, path, &sources[case.members[*path]]);
    }
}

#[test]
fn removing_copies_cannot_raise_duplicated_line_totals_in_the_probed_shapes() {
    if !installed() {
        return;
    }
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("../fixtures/jscpd/removals.json")).unwrap();
    let scratch = common::fresh("jscpd-removal-probes");
    for case in fixtures.cases {
        let root = common::repo("jscpd-removal-case");
        write(&root, ".house.toml", "[tools]\npush = [\"jscpd\"]\n");
        for (path, source) in &case.members {
            write(&root, path, &fixtures.sources[*source]);
        }
        common::git(&root, &["add", "-A"]);
        assert_eq!(
            totals(&root, &scratch, &case.name),
            case.before,
            "{}",
            case.name
        );
        let paths: Vec<_> = case.members.keys().map(String::as_str).collect();
        for (index, &path) in paths.iter().enumerate() {
            assert_after_removal(&root, &scratch, &fixtures.sources, &case, &[path]);
            if case.name == "reviewer-five-neighbours" {
                for &other in &paths[index + 1..] {
                    assert_after_removal(&root, &scratch, &fixtures.sources, &case, &[path, other]);
                }
            }
        }
    }
}
