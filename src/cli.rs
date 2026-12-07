//! `house check --stage commit|push|merge [--json]`, `house check --all [--json]`,
//! `house commit-msg <file>`,
//! `house review [--from D] [--to D] [--repo R] [--json]`,
//! `house init [--owner @user]`, `house tools`, `house doctor`, `house --version`. Arguments are parsed by hand.
//! The cli is the only place that reads the clock: for the excuse list's "today",
//! and for the last day `house review` covers when `--to` is not given.

mod excuse;
mod merge;
mod message;
mod review;
mod stage;

pub use excuse::{excuse, excuse_all};
pub use message::{commit_facts, judge_message};
pub use stage::{check, check_all};

use crate::adapter::Stage;
use crate::excuses::Date;
use crate::reply::{Report, stage_name};
use crate::rules::Rules;
use crate::{adapters, files, init, record, run, runner};
use message::commit_msg;
use review::{parse_review, run_review};
use serde_json::Value;
use stage::{Mode, check_from};
use std::path::Path;
use std::time::SystemTime;

pub const USAGE: &str = "usage: house check --stage commit|push|merge [--json] | house check --stage push [--json] [-- <remote> <url>] | house check --stage push|merge --config-from <rev> [--json] | house check --all [--json] | house commit-msg <message file> | house review [--from YYYY-MM-DD] [--to YYYY-MM-DD] [--repo <path or name>] [--json] | house init [--owner @user] | house tools | house doctor | house --version";

#[derive(Debug, PartialEq, Eq)]
pub enum Cmd {
    /// `config_from`: the revision whose rules judge a push (`--config-from`).
    Check {
        stage: Stage,
        json: bool,
        config_from: Option<String>,
    },
    CheckAll {
        json: bool,
    },
    /// `check --stage push <remote> <url>`: run by git's pre-push hook, which passes
    /// the remote's name and URL on.
    GitPush {
        json: bool,
        config_from: Option<String>,
    },
    CommitMsg {
        file: String,
    },
    Init,
    Tools,
    Doctor,
    InitOwner {
        owner: String,
    },
    /// `to`: the last day; the cli takes today when it is `None`.
    Review {
        from: Option<Date>,
        to: Option<Date>,
        repo: Option<String>,
        json: bool,
    },
    Version,
}

pub fn parse(args: &[String]) -> Result<Cmd, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["--version"] | ["-V"] | ["version"] => Ok(Cmd::Version),
        ["init"] => Ok(Cmd::Init),
        ["tools"] => Ok(Cmd::Tools),
        ["doctor"] => Ok(Cmd::Doctor),
        ["init", "--owner", owner] if owner.starts_with('@') && owner.len() > 1 => {
            Ok(Cmd::InitOwner {
                owner: owner.to_string(),
            })
        }
        ["commit-msg", file] => Ok(Cmd::CommitMsg {
            file: file.to_string(),
        }),
        ["check", rest @ ..] => parse_check(rest),
        ["review", rest @ ..] => parse_review(rest),
        _ => Err(USAGE.into()),
    }
}

fn parse_check(rest: &[&str]) -> Result<Cmd, String> {
    let mut stage = None;
    let mut json = false;
    let mut all = false;
    let mut config_from = None;
    let mut given: Vec<&str> = Vec::new();
    let mut it = rest.iter();
    while let Some(arg) = it.next() {
        match *arg {
            "--json" => json = true,
            "--all" => all = true,
            // A revision, never an option git would read: `-x` is refused.
            "--config-from" => match it.next() {
                Some(rev) if !rev.is_empty() && !rev.starts_with('-') => {
                    config_from = Some(rev.to_string())
                }
                _ => return Err(USAGE.into()),
            },
            "--stage" => {
                stage = Some(match it.next() {
                    Some(&"commit") => Stage::Commit,
                    Some(&"push") => Stage::Push,
                    Some(&"merge") => Stage::Merge,
                    _ => return Err(USAGE.into()),
                })
            }
            // git's pre-push arguments, the remote's name and URL, after `--` only:
            // a remote named like an option stays a remote.
            "--" => {
                given.extend(it.by_ref().copied());
                if given.len() != 2 {
                    return Err(USAGE.into());
                }
            }
            _ => return Err(USAGE.into()),
        }
    }
    match (given.len(), stage) {
        (0, _) => {}
        (2, Some(Stage::Push)) if !all => return Ok(Cmd::GitPush { json, config_from }),
        _ => return Err(USAGE.into()),
    }
    match (stage, all, &config_from) {
        (None, true, None) => Ok(Cmd::CheckAll { json }),
        (Some(Stage::Commit), false, Some(_)) => Err(USAGE.into()),
        (Some(stage), false, _) => Ok(Cmd::Check {
            stage,
            json,
            config_from,
        }),
        _ => Err(USAGE.into()),
    }
}

/// Run house with `args` (without the program name) in `cwd`; returns the exit code.
pub fn main(args: &[String], cwd: &Path) -> i32 {
    match parse(args) {
        Err(usage) => {
            eprintln!("{usage}");
            2
        }
        Ok(Cmd::Version) => {
            println!("house {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Ok(Cmd::Init) => run_init(cwd, None),
        Ok(Cmd::Tools) => run_tools(cwd),
        Ok(Cmd::Doctor) => run_doctor(cwd),
        Ok(Cmd::InitOwner { owner }) => run_init(cwd, Some(&owner)),
        Ok(Cmd::CommitMsg { file }) => commit_msg(cwd, &file),
        Ok(Cmd::Check {
            stage,
            json,
            config_from,
        }) => check_and_record(cwd, Mode::Stage(stage), json, config_from.as_deref()),
        Ok(Cmd::CheckAll { json }) => check_and_record(cwd, Mode::All, json, None),
        Ok(Cmd::GitPush { json, config_from }) => {
            check_and_record(cwd, Mode::GitPush, json, config_from.as_deref())
        }
        Ok(Cmd::Review {
            from,
            to,
            repo,
            json,
        }) => run_review(cwd, from, to, repo.as_deref(), json),
    }
}

/// `house tools`: 0 when every needed tool is installed, 1 when one is missing, 2 when
/// the repo or its `.house.toml` cannot be read.
fn run_tools(cwd: &Path) -> i32 {
    let path = std::env::var("PATH").ok();
    match crate::tools::report(cwd, path.as_deref()) {
        Ok(report) => {
            crate::tools::lines(&report)
                .iter()
                .for_each(|l| println!("{l}"));
            i32::from(report.needed.iter().any(|n| n.missing.is_some()))
        }
        Err(c) => {
            println!("house tools: cannot: {}. fix: {}", c.what, c.fix);
            2
        }
    }
}

/// `house doctor`: 0 when house is wired as `.house.toml` asks, 1 when something needs
/// fixing, 2 when the repo or its `.house.toml` cannot be read.
fn run_doctor(cwd: &Path) -> i32 {
    let path = std::env::var("PATH").ok();
    match crate::doctor::checkup(cwd, path.as_deref()) {
        Ok(up) => {
            up.lines.iter().for_each(|l| println!("{l}"));
            i32::from(up.to_fix)
        }
        Err(c) => {
            println!("house doctor: cannot: {}. fix: {}", c.what, c.fix);
            2
        }
    }
}

fn run_init(cwd: &Path, owner: Option<&str>) -> i32 {
    match init::init_with_owner(cwd, adapters::all(), owner) {
        Ok(lines) => {
            lines.iter().for_each(|l| println!("{l}"));
            0
        }
        Err(c) => {
            println!("house init: cannot: {}. fix: {}", c.what, c.fix);
            2
        }
    }
}

/// Check by the working tree's rules, or with `config_from` by that revision's.
fn check_and_record(cwd: &Path, mode: Mode, json: bool, config_from: Option<&str>) -> i32 {
    let env = |key: &str| std::env::var(key).ok();
    if let Some(line) = runner::refusal(&env) {
        println!("{line}");
        return 2;
    }
    if mode == Mode::Stage(Stage::Merge)
        && config_from.is_none()
        && let Some(line) = runner::merge_without_base(&env)
    {
        println!("{line}");
        return 2;
    }
    let start = SystemTime::now();
    let label = match mode {
        Mode::Stage(stage) => stage_name(stage),
        Mode::GitPush => stage_name(Stage::Push),
        Mode::All => "all",
    };
    let Some(root) = root_or_say(cwd, label) else {
        return 2;
    };
    let rules = match config_from {
        Some(rev) => Rules::at(&root, rev),
        None => Rules::working_tree(&root),
    };
    let checked = check_from(&root, mode, &rules, adapters::all());
    let mut report = checked.report;
    let base = checked.base.as_deref();
    let excused = excuse::apply_list(&mut report, &root, today(), base, &rules, mode == Mode::All);
    if json {
        let mut value = report.json();
        if let Some(m) = value.as_object_mut() {
            m.insert("stage".into(), label.into());
            m.insert("excused".into(), excused.total.into());
        }
        println!("{value}");
    } else {
        print!("{}", report.text_as(label, excused.total));
    }
    let tests = serde_json::to_value(&checked.failed_tests).unwrap_or_default();
    write_record(
        &root,
        start,
        &report,
        label,
        &excused,
        &[("test_output", tests)],
    );
    report.exit()
}

/// Today in UTC, from the system clock.
fn today() -> Date {
    let now = record::rfc3339(SystemTime::now());
    Date::parse(&now[..10]).expect("rfc3339 starts with a real date")
}

pub(crate) fn root_or_say(cwd: &Path, label: &str) -> Option<std::path::PathBuf> {
    match files::repo_root(cwd) {
        Ok(root) => Some(root),
        Err(c) => {
            println!("house {label}: cannot check: {}. fix: {}", c.what, c.fix);
            None
        }
    }
}

/// Append the run's record line, its stage shown as `label`, with the excused counts
/// and the `extra` fields (a check's failed test commands and their output's tails).
pub(crate) fn write_record(
    root: &Path,
    start: SystemTime,
    report: &Report,
    label: &str,
    excused: &record::Excused,
    extra: &[(&str, Value)],
) {
    let info = record::RunInfo {
        start,
        root,
        head: run::git(root, &["rev-parse", "--verify", "-q", "HEAD"])
            .ok()
            .map(|o| o.stdout.trim().to_string())
            .filter(|h| !h.is_empty()),
        identity: crate::files::identity(root),
        user: std::env::var("USER").unwrap_or_default(),
    };
    let mut line = record::line(&info, report);
    record::add_excused(&mut line, excused);
    if let Value::Object(m) = &mut line {
        m.insert("stage".into(), label.into());
        for (key, value) in extra {
            m.insert((*key).into(), value.clone());
        }
    }
    match record::log_dir() {
        Some(dir) => {
            if let Err(e) = record::append(&dir, start, &line) {
                eprintln!("house: record not written to {}: {e}", dir.display());
            }
        }
        None => eprintln!("house: record not written: neither HOUSE_LOG_DIR nor HOME is set"),
    }
}
