use super::{
    CODE, MESSAGE, check_cli_with_env, common, git_text, installed, ref_line, repo, stage_copy,
    write,
};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn script(root: &Path, path: &str, code: &str) {
    write(root, path, code);
    std::fs::set_permissions(root.join(path), std::fs::Permissions::from_mode(0o755)).unwrap();
}

pub(super) fn assert_clean_push_ran_jscpd(root: &Path, refs: &str) {
    let log = common::fresh("jscpd-push-clean-log");
    let (status, reply) = check_cli_with_env(
        root,
        &["--stage", "push"],
        refs,
        &common::fresh("jscpd-push-clean-tmp"),
        &[("HOUSE_LOG_DIR", log.to_str().unwrap())],
    );
    assert_eq!(status, 0, "{reply}");
    let path = std::fs::read_dir(log)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let line = std::fs::read_to_string(path).unwrap();
    let record: serde_json::Value = serde_json::from_str(&line).unwrap();
    let tool = &record["tools"][0];
    assert_eq!(tool["name"], "jscpd", "{record}");
    assert_eq!(tool["skipped"], false, "{tool}");
    assert_eq!(tool["exit"], 0, "{tool}");
}

#[test]
fn an_intent_to_add_path_has_no_code_in_the_index_scan() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-intent-to-add", "src/a.ts", CODE);
    write(&root, "src/future.ts", CODE);
    common::git(&root, &["add", "-N", "src/future.ts"]);
    let scratch = common::fresh("jscpd-intent-tmp");
    let stage = ["--stage", "commit", "--json"];
    let (status, reply) = super::check_cli(&root, &stage, "", &scratch);
    assert_eq!(status, 0, "{reply}");

    stage_copy(&root, "src/c.ts", CODE);
    let (status, reply) = super::check_cli(&root, &stage, "", &scratch);
    assert_eq!(status, 1, "{reply}");
    let report: serde_json::Value = serde_json::from_str(&reply).unwrap();
    let findings = report["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{reply}");
    let finding = &findings[0];
    assert_eq!(finding["rule"], "R5");
    assert_eq!(finding["place"]["file"], "src/c.ts");
    assert_eq!(finding["line"], 1);
    assert_eq!(finding["measure"]["value"], 10.0);
    assert_eq!(
        finding["what"],
        "10 duplicated lines (1–10), also at src/a.ts:1–10"
    );
}

#[test]
fn a_repository_jscpd_cannot_hide_a_copy_or_supply_a_missing_tool() {
    if !installed() {
        return;
    }
    let path = std::env::var("PATH").unwrap();
    for tracked in [false, true] {
        let root = repo("jscpd-path-only", "src/a.ts", CODE);
        let stub = "node_modules/.bin/jscpd";
        script(
            &root,
            stub,
            "#!/bin/sh\nprintf ran > jscpd-stub-ran\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = --output ]; then\n    mkdir -p \"$2\"\n    printf '%s\\n' '{\"duplicates\":[]}' > \"$2/jscpd-report.json\"\n    exit 0\n  fi\n  shift\ndone\nexit 2\n",
        );
        if tracked {
            common::git(&root, &["add", "-f", stub]);
            common::git(&root, &["commit", "-qm", MESSAGE]);
        }
        let base = git_text(&root, &["rev-parse", "HEAD"]);
        stage_copy(&root, "src/c.ts", CODE);
        let scratch = common::fresh("jscpd-path-tmp");
        for stage in ["commit", "merge"] {
            let mut args = vec!["--stage", stage];
            let mut refs = String::new();
            if stage == "merge" {
                common::git(&root, &["commit", "-qm", MESSAGE]);
                refs = ref_line(&git_text(&root, &["rev-parse", "HEAD"]), &base);
                args.extend(["--config-from", &base]);
            }
            let (found, found_reply) =
                check_cli_with_env(&root, &args, &refs, &scratch, &[("PATH", &path)]);
            let (missing, missing_reply) =
                check_cli_with_env(&root, &args, &refs, &scratch, &[("PATH", "/usr/bin:/bin")]);
            assert_eq!(
                (found, missing),
                (1, 2),
                "tracked={tracked} {stage}:\n{found_reply}\n{missing_reply}"
            );
            assert!(
                found_reply
                    .contains("R5 src/c.ts:1: 10 duplicated lines (1–10), also at src/a.ts:1–10"),
                "{found_reply}"
            );
            assert!(
                missing_reply.contains("jscpd is not installed. fix: brew install jscpd"),
                "{missing_reply}"
            );
            assert!(!root.join("jscpd-stub-ran").exists(), "the repo's stub ran");
        }
    }
}

#[test]
fn a_missing_report_quotes_the_first_stderr_line() {
    let root = repo("jscpd-no-report", "src/a.ts", CODE);
    stage_copy(&root, "src/c.ts", CODE);
    let bin = common::fresh("jscpd-fails-before-report");
    script(
        &bin,
        "jscpd",
        "#!/bin/sh\nprintf '%s\\n' 'jscpd startup failed' 'internal detail' >&2\nexit 1\n",
    );
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let (status, reply) = check_cli_with_env(
        &root,
        &["--stage", "commit"],
        "",
        &common::fresh("jscpd-report-tmp"),
        &[("PATH", &path)],
    );
    assert_eq!(status, 2, "{reply}");
    assert!(reply.contains("jscpd startup failed"), "{reply}");
    assert!(!reply.contains("internal detail"), "{reply}");
}

#[test]
fn the_run_record_counts_preparation_in_jscpds_seconds() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-prepare-time", "src/a.ts", CODE);
    stage_copy(&root, "src/c.ts", CODE);
    let bin = common::fresh("jscpd-slow-git");
    script(
        &bin,
        "git",
        "#!/bin/sh\nif [ \"$1\" = ls-files ] && [ \"$2\" = --stage ]; then sleep 1; fi\nexec /usr/bin/git \"$@\"\n",
    );
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let log = common::fresh("jscpd-timed-log");
    let (status, reply) = check_cli_with_env(
        &root,
        &["--stage", "commit"],
        "",
        &common::fresh("jscpd-timed-tmp"),
        &[("PATH", &path), ("HOUSE_LOG_DIR", log.to_str().unwrap())],
    );
    assert_eq!(status, 1, "{reply}");
    let entry = std::fs::read_dir(log).unwrap().next().unwrap().unwrap();
    let text = std::fs::read_to_string(entry.path()).unwrap();
    let record: serde_json::Value = serde_json::from_str(&text).unwrap();
    let tool = &record["tools"][0];
    assert_eq!(tool["name"], "jscpd");
    assert!(tool["seconds"].as_f64().unwrap() >= 1.0, "{tool}");
}

#[test]
fn a_leftover_scratch_folder_does_not_block_or_get_removed_by_the_next_run() {
    if installed() {
        run_with_occupied_scratch(false);
    }
}

#[test]
fn a_symlink_at_the_scratch_name_is_left_untouched() {
    if installed() {
        run_with_occupied_scratch(true);
    }
}

fn run_with_occupied_scratch(symlink: bool) {
    let root = repo("jscpd-leftover-scratch", "src/a.ts", CODE);
    stage_copy(&root, "src/c.ts", CODE);
    let scratch = common::fresh("occupied-scratch-tmp");
    let target = common::fresh("occupied-scratch-sentinel");
    write(&target, "sentinel", "previous run\n");
    // exec keeps the shell's PID, so the planted path is house's first candidate.
    let launch = r#"set -eu
occupied="$TMPDIR/house-jscpd-$$-0"
if [ "$1" = link ]; then ln -s "$2" "$occupied"; else mv "$2" "$occupied"; fi
shift 2
exec "$@"
"#;
    let out = std::process::Command::new("/bin/sh")
        .args([
            "-c",
            launch,
            "plant-scratch",
            if symlink { "link" } else { "dir" },
        ])
        .arg(&target)
        .args([env!("CARGO_BIN_EXE_house"), "check", "--stage", "commit"])
        .current_dir(&root)
        .env("TMPDIR", &scratch)
        .env("HOUSE_LOG_DIR", common::fresh("occupied-scratch-log"))
        .output()
        .unwrap();
    let reply = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{reply}");
    assert!(
        reply.contains("R5 src/c.ts:1: 10 duplicated lines (1–10), also at src/a.ts:1–10"),
        "{reply}"
    );
    let mut rest = std::fs::read_dir(scratch).unwrap();
    let occupied = rest
        .next()
        .expect("the planted path still exists")
        .unwrap()
        .path();
    assert!(rest.next().is_none(), "only the planted path should remain");
    assert_eq!(occupied.is_symlink(), symlink);
    if symlink {
        assert_eq!(std::fs::read_link(&occupied).unwrap(), target);
    }
    assert_eq!(
        std::fs::read_to_string(occupied.join("sentinel")).unwrap(),
        "previous run\n"
    );
    assert_eq!(std::fs::read_dir(occupied).unwrap().count(), 1);
}

#[test]
fn r3_and_jscpd_use_the_configured_scripts_directory() {
    if !installed() {
        return;
    }
    let root = repo("jscpd-scripts-dir", "src/a.ts", CODE);
    stage_copy(&root, "src/c.ts", CODE);
    write(
        &root,
        ".house.toml",
        "[tools]\ncommit = [\"r3\", \"jscpd\"]\n",
    );
    let scripts = common::fresh("configured-scripts-dir");
    write(
        &scripts,
        "r3_count.py",
        "print('{\"file\":\"src/c.ts\",\"kind\":\"file\",\"lines\":401,\"limit\":400}')\n",
    );
    write(&scripts, "jscpd.json", "{\"ignore\":[\"**\"]}\n");
    let directory = format!("{}/", scripts.display());
    let (status, reply) = check_cli_with_env(
        &root,
        &["--stage", "commit"],
        "",
        &common::fresh("configured-scripts-tmp"),
        &[("HOUSE_SCRIPTS_DIR", &directory)],
    );
    assert_eq!(status, 1, "{reply}");
    assert!(reply.contains("R3 src/c.ts: file has 401 lines"), "{reply}");
    assert!(
        !reply.lines().any(|line| line.starts_with("R5 ")),
        "{reply}"
    );
}
