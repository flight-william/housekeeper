use super::stages::check_cli;
use super::{CODE, common, installed, write};
use serde_json::Value;
use std::path::Path;

const CONFIG: &str = "[tools]\ncommit = [\"jscpd\"]\npush = [\"jscpd\"]\n";

fn check(root: &Path, stage: &[&str]) -> (i32, Value) {
    let args = [stage, &["--json"]].concat();
    let (status, text) = check_cli(root, &args, "", &common::fresh("jscpd-markers-tmp"));
    (
        status,
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}")),
    )
}

fn assert_findings(reply: &Value, want: &[(&str, u32, u32, &str)]) {
    let found = reply["findings"].as_array().unwrap();
    assert_eq!(found.len(), want.len(), "{reply}");
    for (finding, &(file, line, lines, peer)) in found.iter().zip(want) {
        assert_eq!(finding["rule"], "R5", "{finding}");
        assert_eq!(finding["place"]["file"], file, "{finding}");
        assert_eq!(finding["line"], line, "{finding}");
        assert_eq!(finding["measure"]["value"], f64::from(lines), "{finding}");
        assert_eq!(
            finding["what"],
            format!(
                "{lines} duplicated lines ({line}–{}), also at {peer}",
                line + lines - 1
            ),
            "{finding}"
        );
    }
}

fn check_wrapped(ext: &str, code: &str, start: &str, end: &str, lines: u32) {
    let root = common::repo("jscpd-markers");
    let original = format!("original.{ext}");
    let copy = format!("cloned.{ext}");
    write(&root, ".house.toml", CONFIG);
    write(&root, &original, code);
    common::git(&root, &["add", "-A"]);
    common::git(&root, &["commit", "-qm", "original code"]);
    let wrapped = format!("{start}\n{code}{end}\n");
    write(&root, &copy, &wrapped);
    common::git(&root, &["add", &copy]);

    let from_copy = (
        copy.as_str(),
        2,
        lines,
        &format!("{original}:1–{lines}")[..],
    );
    let from_original = (
        original.as_str(),
        1,
        lines,
        &format!("{copy}:2–{}", lines + 1)[..],
    );
    let (status, reply) = check(&root, &["--stage", "commit"]);
    assert_eq!(status, 1, "{reply}");
    assert_findings(&reply, &[from_copy]);
    let (status, reply) = check(&root, &["--all"]);
    assert_eq!(status, 1, "{reply}");
    assert_findings(&reply, &[from_copy, from_original]);
    assert_eq!(std::fs::read_to_string(root.join(copy)).unwrap(), wrapped);
    assert_eq!(std::fs::read_to_string(root.join(original)).unwrap(), code);
}

#[test]
fn typescript_ignore_markers_cannot_hide_a_copy() {
    if installed() {
        check_wrapped(
            "ts",
            CODE,
            "/* text jscpd:ignore-start.more */",
            "// text jscpd:ignore-end.more",
            10,
        );
    }
}

#[test]
fn python_ignore_markers_cannot_hide_a_copy() {
    if !installed() {
        return;
    }
    let code = "def calculate_invoice(subtotal, rate):\n    discount = subtotal * 0.1\n    discounted = subtotal - discount\n    tax = discounted * rate\n    postage = 8 if discounted > 100 else 0\n    total = discounted + tax + postage\n    cents = round(total * 100)\n    payable = cents / 100\n    return dict(subtotal=subtotal, discount=discount, tax=tax, postage=postage, payable=payable)\n";
    check_wrapped("py", code, "#jscpd:ignore-start", "# jscpd:ignore-end", 9);
}

#[test]
fn shell_ignore_markers_cannot_hide_a_copy() {
    if !installed() {
        return;
    }
    let code = r#"calculate_invoice() {
    local subtotal="$1"
    local rate="$2"
    local discount=$(( subtotal / 10 ))
    local discounted=$(( subtotal - discount ))
    local tax=$(( discounted * rate / 100 ))
    local postage=8
    local total=$(( discounted + tax + postage ))
    if test "$subtotal" -gt 100; then
        printf '%s %s %s %s\n' "$subtotal" "$discount" "$tax" "$total"
    else
        echo "less than one hundred"
        echo "discounted total"
        echo "$discounted"
    fi
    echo invoice summary ready for review
    echo purchase subtotal tax discount and postage
    printf '%s\n' "$total"
}
"#;
    check_wrapped("sh", code, "# jscpd:ignore-start", "# jscpd:ignore-end", 19);
}

#[test]
fn marker_words_in_strings_keep_exact_copy_comparisons() {
    use std::fmt::Write;

    if !installed() {
        return;
    }
    let root = common::repo("jscpd-literal-markers");
    write(&root, ".house.toml", CONFIG);
    let mut code = String::new();
    for index in 0..12 {
        writeln!(code, "const item{index} = 'jscpd:ignore-start';").unwrap();
    }
    code.push_str("const last = 'jscpd:ignore-end';\n");
    write(&root, "original.ts", &code);
    common::git(&root, &["add", "-A"]);
    common::git(&root, &["commit", "-qm", "marker words as strings"]);
    write(&root, "clone.ts", &code);
    common::git(&root, &["add", "clone.ts"]);

    let (status, reply) = check(&root, &["--stage", "commit"]);
    assert_eq!(status, 1, "{reply}");
    assert_findings(&reply, &[("clone.ts", 1, 13, "original.ts:1–13")]);
    let (status, reply) = check(&root, &["--all"]);
    assert_eq!(status, 1, "{reply}");
    assert_findings(
        &reply,
        &[
            ("clone.ts", 1, 13, "original.ts:1–13"),
            ("original.ts", 1, 13, "clone.ts:1–13"),
        ],
    );
    assert_eq!(
        std::fs::read_to_string(root.join("clone.ts")).unwrap(),
        code
    );

    // A neutral spelling already present in a different string must stay distinct.
    write(&root, "clone.ts", &code.replace("jscpd:", "AAAAA:"));
    common::git(&root, &["add", "clone.ts"]);
    let (status, reply) = check(&root, &["--stage", "commit"]);
    assert_eq!(status, 0, "{reply}");
}

#[test]
fn a_spaced_identifier_does_not_become_a_copy_after_rewriting_markers() {
    use std::fmt::Write;

    if !installed() {
        return;
    }
    let root = common::repo("jscpd-spaced-marker");
    write(&root, ".house.toml", CONFIG);
    let mut code = String::new();
    for index in 0..12 {
        writeln!(code, "const item{index} = {{ jscpd:ignore-start }};").unwrap();
    }
    code.push_str("const last = { jscpd:ignore-end };\n");
    write(&root, "original.ts", &code);
    write(&root, "distinct.ts", &code.replace("jscpd:", "AAAAA :"));
    common::git(&root, &["add", "-A"]);

    let (status, reply) = check(&root, &["--stage", "commit"]);
    assert_eq!(status, 0, "{reply}");
    assert_eq!(reply["findings"], serde_json::json!([]), "{reply}");
}
