//! `house doctor`: is house wired into this repo as `.house.toml` asks? Each hook
//! `house init` writes (`init::HOOKS`) is installed, executable and calls house. Where
//! `[hooks] block = true`, each is proven to block by real runs (`proof`), never judged
//! by its text. Then the tools the repo needs are installed (`tools::report`). It
//! changes nothing in the repo.

mod proof;

use crate::adapter::CannotCheck;
use crate::files::repo_root;
use crate::init::{HOOKS, Hook, hook_line, hooks_dir};
use crate::{config, tools};
use std::path::Path;

/// The lines to print and whether anything needs fixing.
pub struct Checkup {
    pub lines: Vec<String>,
    pub to_fix: bool,
}

/// Look at the repo around `cwd`, finding programs in the folders of `path` (PATH).
pub fn checkup(cwd: &Path, path: Option<&str>) -> Result<Checkup, CannotCheck> {
    let root = repo_root(cwd)?;
    let block = config::load(&root)?.hooks.block;
    let dir = hooks_dir(&root)?;
    let found: Vec<(String, bool)> = HOOKS.iter().map(|h| wired(&dir, h, block)).collect();
    // Proven only when every hook is in place: a missing one would fail the controls.
    let said = if block && found.iter().all(|(_, ok)| *ok) {
        proof::run(&root, &dir, path)
    } else {
        found
    };
    let mut up = Checkup {
        lines: Vec::new(),
        to_fix: false,
    };
    for (hook, (line, ok)) in HOOKS.iter().zip(said) {
        up.lines
            .push(format!("house doctor: {}: {line}", hook.name));
        up.to_fix |= !ok;
    }
    tool_lines(&root, path, &mut up)?;
    Ok(up)
}

fn tool_lines(root: &Path, path: Option<&str>, up: &mut Checkup) -> Result<(), CannotCheck> {
    let report = tools::report(root, path)?;
    if report.needed.is_empty() {
        up.lines.push("house doctor: tools: none needed".into());
    } else if report.needed.iter().all(|n| n.missing.is_none()) {
        up.lines.push(format!(
            "house doctor: tools: all {} needed installed",
            report.needed.len()
        ));
    } else {
        up.to_fix = true;
        for need in &report.needed {
            if let Some(fix) = &need.missing {
                up.lines.push(format!(
                    "house doctor: tools: {} missing. fix: {fix}",
                    need.name
                ));
            }
        }
    }
    Ok(())
}

/// The house command without git's arguments: `house check --stage push`.
fn bare(hook: &Hook) -> &'static str {
    let before = |text: &'static str, mark: &str| text.split(mark).next().unwrap_or(text);
    before(before(hook.command, " -- "), " \"$")
}

/// The hook's code lines, comments dropped, with those of `<hook>.chained` when the hook
/// hands off to it (claude-config's push guard runs the repo's own hook from there).
fn code_lines(dir: &Path, hook: &Hook) -> Option<Vec<String>> {
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
    let mut text = read(hook.name)?;
    let chained = format!("{}.chained", hook.name);
    if text.contains(&chained)
        && let Some(more) = read(&chained)
    {
        text.push('\n');
        text.push_str(&more);
    }
    let code = |l: &&str| !l.trim_start().starts_with('#');
    Some(text.lines().filter(code).map(str::to_string).collect())
}

/// Whether the hook is installed, executable and calls house with git's arguments.
/// Whether it blocks is `proof`'s to say, by running it.
fn wired(dir: &Path, hook: &Hook, block: bool) -> (String, bool) {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(hook.name);
    let Some(lines) = code_lines(dir, hook) else {
        return ("missing. fix: run house init".into(), false);
    };
    let executable = std::fs::metadata(&path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0);
    if !executable {
        return (
            format!("not executable. fix: chmod +x {}", path.display()),
            false,
        );
    }
    let line = hook_line(hook, block);
    if !lines.iter().any(|l| l.contains(bare(hook))) {
        return (
            format!("does not call house. fix: add this line to it: {line}"),
            false,
        );
    }
    if !lines.iter().any(|l| l.contains(hook.command)) {
        return (
            format!("calls house without the arguments git gives it. fix: make its line: {line}"),
            false,
        );
    }
    ("calls house".into(), true)
}
