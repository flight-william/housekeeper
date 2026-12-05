//! `house tools`: the tools this repo needs and whether each is installed. A tool is
//! needed when a stage would run it (`.house.toml`'s `[tools]`, else the defaults) and
//! the repo holds files it checks, so a TypeScript repo is never asked for ruff. Each
//! missing tool gets the same install line a check would print. It installs nothing:
//! the owner runs the line.

use crate::adapter::{Adapter, CannotCheck, Context, Stage};
use crate::config;
use crate::files::{languages, repo_root, tracked, whole_repo};
use std::path::Path;

/// One needed tool: its name, and its install line when it is missing.
pub struct Need {
    pub name: String,
    pub missing: Option<String>,
}

/// What `house tools` found: the needed tools in run order, and the stages' tools the
/// repo has no file for.
pub struct Report {
    pub needed: Vec<Need>,
    pub not_needed: Vec<String>,
}

/// Look at the repo around `cwd`, finding programs in the folders of `path` (PATH).
pub fn report(cwd: &Path, path: Option<&str>) -> Result<Report, CannotCheck> {
    let root = repo_root(cwd)?;
    let config = config::load(&root)?;
    let files = whole_repo(&root, tracked(&root)?, &config.paths.exclude);
    let ctx = Context {
        root: root.clone(),
        stage: Stage::Commit,
        languages: languages(&root, &files),
        files,
        push_range: None,
    };
    let mut needed = Vec::new();
    let mut not_needed = Vec::new();
    for adapter in staged_tools(&config)? {
        if !crate::init::has_files_for(adapter.as_ref(), &ctx) {
            not_needed.push(adapter.name().to_string());
            continue;
        }
        let program = adapter
            .command(&ctx)
            .map_or_else(|| adapter.program().to_string(), |c| c.program);
        let missing = (!installed(&root, &program, path)).then(|| adapter.install(&ctx));
        needed.push(Need {
            name: adapter.name().to_string(),
            missing,
        });
    }
    Ok(Report { needed, not_needed })
}

/// The tools any stage runs, each once, in the order the commit stage then the push
/// stage names them, chosen as `house check` chooses them (`config::select`). A name
/// no tool has is refused, as a check refuses it.
fn staged_tools(config: &config::Config) -> Result<Vec<Box<dyn Adapter>>, CannotCheck> {
    let mut out: Vec<Box<dyn Adapter>> = Vec::new();
    for stage in [Stage::Commit, Stage::Push] {
        let (chosen, unknown) = config::select(config, stage, crate::adapters::all());
        if let Some(c) = unknown.into_iter().next() {
            return Err(c);
        }
        for adapter in chosen {
            if !out.iter().any(|o| o.name() == adapter.name()) {
                out.push(adapter);
            }
        }
    }
    Ok(out)
}

/// Whether `program` would start: a path (the repo's `node_modules/.bin` copy) is a
/// file, a bare name is an executable file in a folder of `path`.
fn installed(root: &Path, program: &str, path: Option<&str>) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let executable = |p: &Path| {
        std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return executable(&root.join(program));
    }
    // An empty entry is read as the repo root: it agrees with a check run from the root,
    // as the hooks run it, not with one run from a subfolder. An unset PATH finds nothing.
    path.is_some_and(|path| {
        path.split(':')
            .map(|dir| if dir.is_empty() { root } else { Path::new(dir) })
            .any(|dir| executable(&dir.join(program)))
    })
}

/// The lines to print: one per needed tool, the tools not needed, and one line that
/// installs every missing Homebrew tool.
pub fn lines(report: &Report) -> Vec<String> {
    let mut out: Vec<String> = report
        .needed
        .iter()
        .map(|n| match &n.missing {
            None => format!("house tools: {}: installed", n.name),
            Some(fix) => format!("house tools: {}: missing. fix: {fix}", n.name),
        })
        .collect();
    if !report.not_needed.is_empty() {
        out.push(format!(
            "house tools: not needed here (no file for them): {}",
            report.not_needed.join(", ")
        ));
    }
    let mut formulas: Vec<&str> = Vec::new();
    for fix in report.needed.iter().filter_map(|n| n.missing.as_deref()) {
        // One formula name only: swift-format's fix, `brew install xcode
        // (xcode-select --install)`, is not one and stays on its own line.
        if let Some(formula) = fix.strip_prefix("brew install ")
            && !formula.contains(char::is_whitespace)
            && !formulas.contains(&formula)
        {
            formulas.push(formula);
        }
    }
    if !formulas.is_empty() {
        out.push(format!(
            "house tools: to install the missing ones: brew install {}",
            formulas.join(" ")
        ));
    }
    out
}
