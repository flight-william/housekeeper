//! `house check --stage` and `--all`: the files through the chosen adapters, then
//! the test step. At merge, the commit-msg checks over the range too (`merge`).

use crate::adapter::{Adapter, CannotCheck, Command, Context, FileSource, Stage};
use crate::finding::{Finding, Place};
use crate::reply::{Report, ToolRun};
use crate::rules::Rules;
use crate::tests_step::{self, FailedOutput, TestRun};
use crate::{approval, config, files, lints, run};
use std::path::Path;
use std::time::{Duration, Instant};

/// Run the stage's adapters, then its test commands, in `root` and collect the report.
pub fn check(root: &Path, stage: Stage, all: Vec<Box<dyn Adapter>>) -> Report {
    let rules = Rules::working_tree(root);
    check_from(root, Mode::Stage(stage), &rules, all).report
}

/// `house check --all`: the push stage's adapters and tests on every tracked file.
pub fn check_all(root: &Path, all: Vec<Box<dyn Adapter>>) -> Report {
    check_from(root, Mode::All, &Rules::working_tree(root), all).report
}

/// What a check runs on: a stage's files, or every tracked file (`--all`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Stage(Stage),
    /// The push stage run by git's pre-push hook, which passed on git's arguments: no
    /// ref line is git sending nothing (`files::for_stage_fed`).
    GitPush,
    All,
}

impl Mode {
    /// The stage whose tools and tests run: `--all` takes push's.
    fn stage(self) -> Stage {
        match self {
            Mode::Stage(stage) => stage,
            Mode::GitPush | Mode::All => Stage::Push,
        }
    }

    fn file_source(self, head: Option<&str>) -> FileSource<'_> {
        match self {
            Self::All => FileSource::WorkingTree,
            Self::Stage(Stage::Commit) => FileSource::Index,
            // Without a pushed head there are no stage files and no scan runs.
            Self::Stage(Stage::Push | Stage::Merge) | Self::GitPush => {
                head.map_or(FileSource::WorkingTree, FileSource::Commit)
            }
        }
    }
}

/// What a check gives the cli beyond the report.
pub(super) struct Checked {
    pub report: Report,
    /// The commit the excuse list is compared with: HEAD at commit and at `--all`, the
    /// push range's base at push, HEAD when nothing is pushed, and `None` (no prior
    /// list) on an unbounded push, a first push without origin/main.
    pub base: Option<String>,
    /// The test commands that failed, with their output's tails, for the record.
    pub failed_tests: Vec<FailedOutput>,
}

/// Run by `rules`' `.house.toml`: its tools, excluded paths and test commands.
pub(super) fn check_from(
    root: &Path,
    mode: Mode,
    rules: &Rules,
    all: Vec<Box<dyn Adapter>>,
) -> Checked {
    let stage = mode.stage();
    let start = Instant::now();
    let mut checked = Checked {
        report: Report {
            stage,
            seconds: 0.0,
            tools: Vec::new(),
        },
        base: Some("HEAD".to_string()),
        failed_tests: Vec::new(),
    };
    let tools = &mut checked.report.tools;
    let default_paths = config::Paths::default();
    let (chosen, paths, tests, config_cannot) = match &rules.config {
        Ok(cfg) => {
            let tests = (
                config::tests_for(cfg, stage).to_vec(),
                config::test_limit(cfg),
            );
            let (chosen, unknown) = config::select(cfg, stage, all);
            (chosen, &cfg.paths, tests, unknown)
        }
        Err(c) => (
            all,
            &default_paths,
            (Vec::new(), config::TEST_LIMIT),
            vec![c.clone()],
        ),
    };
    for c in config_cannot {
        tools.push(cannot_run("house", c));
    }
    let exclude = &paths.exclude;
    let scope = match mode {
        Mode::Stage(stage) => files::for_stage_excluding(root, stage, exclude),
        Mode::GitPush => files::for_stage_fed(root, Stage::Push, exclude, true),
        Mode::All => every_file(root, exclude),
    };
    match scope {
        Ok(scope) => {
            if let Some((from, _)) = scope.push_range.as_deref().and_then(|r| r.split_once("..")) {
                checked.base = Some(from.to_string());
            }
            if scope.unbounded {
                checked.base = None;
            }
            let scope_changed = scope.changed;
            let tests_due = scope.run_tests;
            // Before any tool or test runs: they run the pull request's own code.
            if let (Stage::Merge, Ok(cfg)) = (stage, &rules.config) {
                tools.push(super::merge::judge_range(root, &scope.commits, cfg));
            }
            let ctx = Context {
                root: root.to_path_buf(),
                stage,
                languages: files::languages(root, &scope.files),
                files: scope.files,
                push_range: scope.push_range,
            };
            let source = mode.file_source(scope.push_head.as_deref());
            let names: Vec<&str> = chosen.iter().map(|a| a.name()).collect();
            for adapter in &chosen {
                let mut tool = run_one(adapter.as_ref(), &ctx, paths, source);
                let owned_elsewhere = |f: &Finding| {
                    adapter
                        .yields_to()
                        .iter()
                        .any(|(rule, owner)| f.tool_rule == *rule && names.contains(owner))
                };
                tool.findings
                    .retain(|f| !on_excluded(f, exclude) && !owned_elsewhere(f));
                tools.push(tool);
            }
            tools.extend(lints::run(&ctx));
            tools.extend(settings_case(&ctx.root, &scope_changed, rules));
            for test in run_tests(&ctx, &tests.0, tests.1, tests_due) {
                tools.push(test.tool);
                checked.failed_tests.extend(test.failed);
            }
        }
        Err(c) => tools.push(cannot_run("git", c)),
    }
    checked.report.seconds = start.elapsed().as_secs_f64();
    checked
}

/// The wrong-case settings names among `changed`, against the built-in protected
/// list and the rules' `[protected] extra`; `None` when there are none.
fn settings_case(root: &Path, changed: &[String], rules: &Rules) -> Option<ToolRun> {
    let mut protected: Vec<String> = approval::PROTECTED.iter().map(|g| g.to_string()).collect();
    if let Ok(config) = &rules.config {
        protected.extend(config.protected.extra.iter().cloned());
    }
    let findings = approval::wrong_case_in(root, changed, &protected);
    (!findings.is_empty()).then(|| ToolRun {
        name: "settings-case".into(),
        seconds: 0.0,
        exit: None,
        skipped: false,
        findings,
        cannot: None,
        unread: Vec::new(),
    })
}

/// Every tracked file still in the working copy, links and `exclude` dropped: what
/// `--all` hands the tools, with no push range (gitleaks then reads all history).
/// Every tracked path, links and all, is what the policy checks judge.
fn every_file(root: &Path, exclude: &[String]) -> Result<files::Scope, CannotCheck> {
    let changed = files::tracked(root)?;
    let files = files::whole_repo(root, changed.clone(), exclude);
    Ok(files::Scope {
        run_tests: !files.is_empty(),
        files,
        changed,
        push_range: None,
        push_head: None,
        unbounded: false,
        commits: Vec::new(),
    })
}

/// The test step after the adapters: skipped unless `due` (`Scope::run_tests`): at push
/// when the push changes any path, at commit and `--all` when there is a file to check.
/// Each command may run for `limit` (`[tests] timeout_seconds`).
fn run_tests(ctx: &Context, tests: &[Vec<String>], limit: Duration, due: bool) -> Vec<TestRun> {
    if tests.is_empty() {
        Vec::new()
    } else if !due {
        vec![tests_step::skipped()]
    } else {
        tests_step::run(&ctx.root, tests, limit)
    }
}

/// A finding on a path `[paths] exclude` names. A tool that reads more than the
/// files it is handed (gitleaks reads the git history) reports one, and it is dropped.
fn on_excluded(f: &Finding, exclude: &[String]) -> bool {
    let Place::File(file) = &f.place else {
        return false;
    };
    files::without_excluded(vec![file.clone()], exclude).is_empty()
}

/// Two findings are one when rule, place, line and tool rule match.
fn same_place(a: &Finding, b: &Finding) -> bool {
    (&a.rule, &a.place, a.line, &a.tool_rule) == (&b.rule, &b.place, b.line, &b.tool_rule)
}

/// Run every command the adapter gives (one per nested workspace for some), parse
/// each output with the same adapter: findings concatenate, a finding an earlier
/// command already gave (`same_place`) is dropped, the first cannot-check wins,
/// seconds include preparation, the exit is the first non-zero one. Findings of one command are
/// all kept: two undefined names on one line share rule, place, line and tool rule.
/// When every command ran, the adapter's `joined` findings over all the outputs follow.
/// Last, however the commands ended, the adapter's `finished` cleans up after them.
fn run_one(
    adapter: &dyn Adapter,
    ctx: &Context,
    paths: &config::Paths,
    source: FileSource<'_>,
) -> ToolRun {
    let mut tool = ToolRun {
        name: adapter.name().to_string(),
        seconds: 0.0,
        exit: None,
        skipped: false,
        findings: Vec::new(),
        cannot: None,
        unread: Vec::new(),
    };
    let prepare_start = Instant::now();
    let ready = adapter.prepare(ctx, paths, source);
    tool.seconds = prepare_start.elapsed().as_secs_f64();
    match ready {
        Ok(true) => {}
        Ok(false) => {
            tool.skipped = true;
            return tool;
        }
        Err(c) => {
            adapter.finished(ctx);
            tool.cannot = Some(c);
            return tool;
        }
    }
    let commands = adapter.commands(ctx);
    if commands.is_empty() {
        tool.skipped = true;
        return tool;
    }
    run_commands(adapter, ctx, &commands, &mut tool);
    adapter.finished(ctx);
    tool
}

fn run_commands(adapter: &dyn Adapter, ctx: &Context, commands: &[Command], tool: &mut ToolRun) {
    let env = adapter.env(ctx);
    let mut outs = Vec::new();
    for cmd in commands {
        let ran = run::run_install(cmd, &ctx.root, &adapter.install(ctx), run::HANG_GUARD, &env);
        tool.seconds += ran.seconds;
        let parsed = ran.result.and_then(|out| {
            if tool.exit.is_none_or(|e| e == 0) {
                tool.exit = Some(out.exit);
            }
            for file in adapter.unread(ctx, &out) {
                if !tool.unread.contains(&file) {
                    tool.unread.push(file);
                }
            }
            let parsed = adapter.parse(ctx, &out);
            outs.push(out);
            parsed
        });
        match parsed {
            Ok(findings) => {
                let earlier = tool.findings.len();
                for f in findings {
                    if !tool.findings[..earlier].iter().any(|e| same_place(e, &f)) {
                        tool.findings.push(f);
                    }
                }
            }
            Err(c) => {
                tool.cannot.get_or_insert(c);
            }
        }
    }
    if tool.cannot.is_none() {
        for f in adapter.joined(ctx, &outs) {
            if !tool.findings.iter().any(|e| same_place(e, &f)) {
                tool.findings.push(f);
            }
        }
    }
}

pub(super) fn cannot_run(name: &str, c: CannotCheck) -> ToolRun {
    ToolRun {
        name: name.into(),
        seconds: 0.0,
        exit: None,
        skipped: false,
        findings: Vec::new(),
        cannot: Some(c),
        unread: Vec::new(),
    }
}
