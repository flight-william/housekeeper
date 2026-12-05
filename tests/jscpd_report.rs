//! JSON recorded with jscpd 5.4.3 at house's 50-token and 8-line limits.

use house::adapter::{CannotCheck, Output};
use house::adapters::jscpd::parse_report;
use house::finding::{Finding, Place};
use std::collections::BTreeMap;

const PLANTED: &str = include_str!("fixtures/jscpd/planted.json");
const CLEAN: &str = include_str!("fixtures/jscpd/clean.json");
const COPY: &str = "src/c d: warning: Found.ts";
const ORIGINAL: &str = "src/original.ts";

fn names() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("src/a.ts".into(), ORIGINAL.into()),
        (COPY.into(), COPY.into()),
    ])
}

fn judged(exit: i32, json: &str) -> Result<Vec<Finding>, CannotCheck> {
    parse_report(
        Ok(json),
        &names(),
        &[COPY.into(), ORIGINAL.into()],
        &output(exit),
    )
}

fn output(exit: i32) -> Output {
    Output {
        exit,
        stdout: String::new(),
        stderr: String::new(),
    }
}

#[test]
fn recorded_json_preserves_a_filename_containing_the_xcode_separator() {
    let findings = judged(1, PLANTED).unwrap();
    assert_eq!(findings.len(), 2);
    for (finding, (file, peer)) in findings.iter().zip([(COPY, ORIGINAL), (ORIGINAL, COPY)]) {
        assert_eq!(finding.place, Place::File(file.into()));
        assert_eq!(finding.line, Some(1));
        assert_eq!(finding.measure.as_ref().unwrap().value, 10.0);
        assert_eq!(
            finding.what,
            format!("10 duplicated lines (1–10), also at {peer}:1–10")
        );
    }
}

#[test]
fn a_truncated_report_is_cannot_check_even_if_the_tool_exits_zero() {
    let error = judged(0, &PLANTED[..PLANTED.len() / 2]).unwrap_err();
    assert!(
        error.what.contains("JSON report could not be read"),
        "{error:?}"
    );
}

#[test]
fn a_report_naming_an_unknown_input_is_cannot_check() {
    let names = BTreeMap::from([(COPY.into(), COPY.into())]);
    let error = parse_report(Ok(PLANTED), &names, &[COPY.into()], &output(1)).unwrap_err();
    assert!(
        error.what.contains("unknown input \"src/a.ts\""),
        "{error:?}"
    );
}

#[test]
fn the_report_uses_jscpds_exit_rules() {
    assert_eq!(judged(0, CLEAN), Ok(vec![]));
    for (exit, why) in [
        (-1, "stopped by a signal"),
        (42, "not one of its result codes"),
        (1, "reported nothing"),
    ] {
        let error = judged(exit, CLEAN).unwrap_err();
        assert!(error.what.contains(why), "exit {exit}: {error:?}");
    }
}

#[test]
fn a_successful_exit_can_carry_findings() {
    assert_eq!(judged(0, PLANTED), judged(1, PLANTED));
    assert_eq!(judged(0, PLANTED).unwrap().len(), 2);
}

#[test]
fn being_stopped_by_a_signal_invalidates_even_a_full_report() {
    let error = judged(-1, PLANTED).unwrap_err();
    assert!(error.what.contains("stopped by a signal"), "{error:?}");
}

fn range_preview(starts: &[u32]) -> String {
    let duplicates: Vec<_> = starts
        .iter()
        .map(|&start| {
            serde_json::json!({
                "firstFile": {"name": "src/a.ts", "start": start, "end": start + 15},
                "secondFile": {"name": COPY, "start": 1, "end": 16},
            })
        })
        .collect();
    let report = serde_json::json!({ "duplicates": duplicates }).to_string();
    let findings = parse_report(Ok(&report), &names(), &[ORIGINAL.into()], &output(1)).unwrap();
    findings.into_iter().next().unwrap().what
}

#[test]
fn omitted_ranges_are_listed_inside_the_range_preview() {
    assert_eq!(
        range_preview(&[3, 22, 41, 60, 79]),
        "80 duplicated lines (3–18, 22–37, 41–56, +2 more ranges), also at src/c d: warning: Found.ts:1–16"
    );
}

#[test]
fn one_omitted_range_is_singular() {
    assert_eq!(
        range_preview(&[3, 22, 41, 60]),
        "64 duplicated lines (3–18, 22–37, 41–56, +1 more range), also at src/c d: warning: Found.ts:1–16"
    );
}

#[test]
fn the_peer_preview_counts_omitted_locations_even_in_one_file() {
    let duplicates: Vec<_> = [3, 22, 41, 60, 79]
        .into_iter()
        .map(|start| {
            serde_json::json!({
                "firstFile": {"name": "src/a.ts", "start": 1, "end": 16},
                "secondFile": {"name": COPY, "start": start, "end": start + 15},
            })
        })
        .collect();
    let report = serde_json::json!({ "duplicates": duplicates }).to_string();
    let findings = parse_report(Ok(&report), &names(), &[ORIGINAL.into()], &output(1)).unwrap();
    assert_eq!(
        findings[0].what,
        format!(
            "16 duplicated lines (1–16), also at {COPY}:3–18, {COPY}:22–37, {COPY}:41–56, +2 more locations"
        )
    );
}
