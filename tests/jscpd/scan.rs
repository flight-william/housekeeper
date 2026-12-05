use super::stages::check_cli;
use super::{CODE, assert_ten_line_copy, installed, write};
use crate::common;
use house::adapter::Stage;
use house::finding::Place;
use house::{adapters, cli};

#[test]
fn a_clone_within_one_staged_file_is_one_finding_covering_both_ranges() {
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-same-file");
    write(&root, ".house.toml", "[tools]\ncommit = [\"jscpd\"]\n");
    write(&root, "p/a.ts", &format!("{CODE}\n{CODE}"));
    common::git(&root, &["add", "-A"]);

    let report = cli::check(&root, Stage::Commit, adapters::all());
    let found = report.findings();
    assert_eq!(found.len(), 1, "{}", report.text());
    let finding = found[0];
    assert_eq!(finding.place, Place::File("p/a.ts".into()));
    assert_eq!(finding.line, Some(1));
    assert_eq!(finding.measure.as_ref().unwrap().value, 20.0);
    assert_eq!(
        finding.what,
        "20 duplicated lines (1–10, 12–21), also at p/a.ts:1–10, p/a.ts:12–21"
    );
}

#[test]
fn unrelated_paths_leave_file_findings_in_order_and_removal_keeps_each_surviving_total() {
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-stable");
    write(&root, ".house.toml", "[tools]\npush = [\"jscpd\"]\n");
    // Put the copies across the 9-to-10 boundary in the tracked path order.
    for i in 0..8 {
        write(&root, &format!("n/{i}.ts"), &format!("const n{i} = {i};\n"));
    }
    for path in ["p/a.ts", "p/b.ts", "p/c.ts", "p/d.ts", "p/e.ts"] {
        write(&root, path, CODE);
    }
    common::git(&root, &["add", "-A"]);
    let scratch = common::fresh("jscpd-stable-scratch");
    let check = || {
        let (status, reply) = check_cli(&root, &["--all", "--json"], "", &scratch);
        assert_eq!(status, 1, "{reply}");
        let report: serde_json::Value = serde_json::from_str(&reply).unwrap();
        report["findings"].as_array().unwrap().clone()
    };
    let before = check();
    assert_eq!(before, check(), "two runs on the original files");

    write(&root, "!first.ts", "export const first = 1;\n");
    common::git(&root, &["add", "!first.ts"]);
    assert_eq!(before, check(), "adding an unrelated tracked path");
    common::git(&root, &["rm", "-f", "--", "!first.ts"]);
    assert_eq!(before, check(), "removing an unrelated tracked path");
    assert_file_copies(
        &before,
        &[
            (
                "p/a.ts",
                "p/b.ts:1–10, p/c.ts:1–10, p/d.ts:1–10, +1 more location",
            ),
            ("p/b.ts", "p/a.ts:1–10"),
            ("p/c.ts", "p/a.ts:1–10"),
            ("p/d.ts", "p/a.ts:1–10"),
            ("p/e.ts", "p/a.ts:1–10"),
        ],
    );

    common::git(&root, &["rm", "-f", "--", "p/a.ts"]);
    assert_file_copies(
        &check(),
        &[
            ("p/b.ts", "p/c.ts:1–10, p/d.ts:1–10, p/e.ts:1–10"),
            ("p/c.ts", "p/b.ts:1–10"),
            ("p/d.ts", "p/b.ts:1–10"),
            ("p/e.ts", "p/b.ts:1–10"),
        ],
    );
}

fn assert_file_copies(found: &[serde_json::Value], expected: &[(&str, &str)]) {
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for (finding, &(path, peers)) in found.iter().zip(expected) {
        assert_eq!(finding["place"]["file"], path);
        assert_eq!(finding["line"], 1);
        assert_eq!(finding["measure"]["value"], 10.0);
        assert_eq!(
            finding["what"],
            format!("10 duplicated lines (1–10), also at {peers}")
        );
    }
}

#[test]
fn a_copy_in_a_file_over_one_mebibyte_is_reported() {
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-large");
    write(&root, ".house.toml", "[tools]\ncommit = [\"jscpd\"]\n");
    write(&root, "p/a.ts", CODE);
    common::git(&root, &["add", "-A"]);
    common::git(&root, &["commit", "-qm", "original"]);

    let padding = "x".repeat(1024 * 1024 - CODE.len());
    write(&root, "p/b.ts", &format!("{CODE}// {padding}\n"));
    common::git(&root, &["add", "p/b.ts"]);

    let report = cli::check(&root, Stage::Commit, adapters::all());
    assert_eq!(report.exit(), 1, "{}", report.text());
    let found = report.findings();
    assert_eq!(found.len(), 1, "{}", report.text());
    assert_ten_line_copy(found[0], "p/b.ts", 1, "p/a.ts:1–10");
}

#[test]
fn each_file_counts_the_lines_covered_in_that_file() {
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-asymmetric-lines");
    write(&root, ".house.toml", "[tools]\npush = [\"jscpd\"]\n");
    write(&root, "a.ts", CODE);
    write(
        &root,
        "b.ts",
        &CODE.replace("  const tax", "\n\n  const tax"),
    );
    common::git(&root, &["add", "-A"]);

    let scratch = common::fresh("jscpd-asymmetric-scratch");
    let (status, reply) = check_cli(&root, &["--all", "--json"], "", &scratch);
    assert_eq!(status, 1, "{reply}");
    let report: serde_json::Value = serde_json::from_str(&reply).unwrap();
    let findings = report["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{reply}");
    for (finding, (path, peer, lines)) in findings.iter().zip([
        ("a.ts", "10 duplicated lines (1–10), also at b.ts:1–12", 10),
        ("b.ts", "12 duplicated lines (1–12), also at a.ts:1–10", 12),
    ]) {
        assert_eq!(finding["place"]["file"], path, "{finding}");
        assert_eq!(finding["line"], 1, "{finding}");
        assert_eq!(finding["what"], peer, "{finding}");
        assert_eq!(finding["measure"]["value"], f64::from(lines), "{finding}");
    }
}

#[test]
fn a_reported_side_under_eight_lines_is_still_a_finding() {
    // jscpd 5.4.3 counts lines on one side of the pair. If an upgrade breaks
    // this test, check the README's description of the threshold before updating it.
    if !installed() {
        return;
    }
    let root = common::repo("jscpd-below-line-threshold");
    write(&root, ".house.toml", "[tools]\npush = [\"jscpd\"]\n");
    write(
        &root,
        "a.ts",
        include_str!("../fixtures/jscpd/one-side-below-threshold-a.ts"),
    );
    write(
        &root,
        "b.ts",
        include_str!("../fixtures/jscpd/one-side-below-threshold-b.ts"),
    );
    common::git(&root, &["add", "-A"]);

    let report = cli::check_all(&root, adapters::all());
    assert_eq!(report.exit(), 1, "{}", report.text());
    let found = report.findings();
    assert_eq!(found.len(), 2, "{}", report.text());
    for (finding, (file, line, lines, what)) in found.iter().zip([
        (
            "a.ts",
            2,
            9.,
            "9 duplicated lines (2–10), also at b.ts:7–13",
        ),
        (
            "b.ts",
            7,
            7.,
            "7 duplicated lines (7–13), also at a.ts:2–10",
        ),
    ]) {
        assert_eq!(finding.place, Place::File(file.into()));
        assert_eq!(finding.line, Some(line));
        assert_eq!(finding.what, what);
        let measure = finding.measure.as_ref().unwrap();
        assert_eq!(measure.value, lines);
        assert_eq!(measure.unit, "lines");
        assert_eq!(measure.limit, 8.);
    }
}
