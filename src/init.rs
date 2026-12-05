//! `house init`: a report-only pre-commit hook (only when none exists), a starter
//! `.house.toml` naming the tools the repo's files need, and the tool settings that
//! fit the code it finds (`settings`).

use crate::adapter::{Adapter, CannotCheck, Context, JS_EXTENSIONS, Stage};
use crate::config;
use crate::files::{languages, repo_root, tracked};
use crate::run::git;
use std::path::{Path, PathBuf};

mod settings;

/// The files only the owner may change: the approval check's list itself
/// (one definition), written into CODEOWNERS.
pub use crate::approval::PROTECTED;

pub const CODEOWNERS_PATH: &str = ".github/CODEOWNERS";

/// One hook: its file name and the house command it runs.
pub struct Hook {
    pub name: &'static str,
    pub command: &'static str,
}

pub const HOOKS: &[Hook] = &[
    Hook {
        name: "pre-commit",
        command: "house check --stage commit",
    },
    Hook {
        name: "commit-msg",
        command: "house commit-msg \"$1\"",
    },
    Hook {
        name: "pre-push",
        // git's arguments, the remote's name and URL: house then knows git ran it,
        // and a push that sends nothing (no ref line) passes.
        command: "house check --stage push -- \"$@\"",
    },
];

/// The line that runs house in `hook`: report-only (`|| true`) unless `block`.
pub fn hook_line(hook: &Hook, block: bool) -> String {
    if block {
        hook.command.to_string()
    } else {
        format!("{} || true", hook.command)
    }
}

/// The v0 pre-commit script, kept as it was.
pub const HOOK: &str = "#!/bin/sh\n\
# house v0, report-only: never blocks a commit\n\
house check --stage commit || true\n\
exit 0\n";

/// The hook's script. Blocking: house's exit is the hook's, so a finding (1) or a
/// cannot-check (2) stops git, and so does a missing house (127).
pub fn hook_script(hook: &Hook, block: bool) -> String {
    if block {
        return format!(
            "#!/bin/sh\n# house, blocking ([hooks] block = true): a failing check stops git\nexec {}\n",
            hook.command
        );
    }
    if hook.name == "pre-commit" {
        return HOOK.to_string();
    }
    format!(
        "#!/bin/sh\n# house v1, report-only: never blocks\n{}\nexit 0\n",
        hook_line(hook, false)
    )
}

/// Set up the repo around `cwd`; returns the lines to print.
pub fn init(cwd: &Path, all: Vec<Box<dyn Adapter>>) -> Result<Vec<String>, CannotCheck> {
    init_with_owner(cwd, all, None)
}

/// As `init`, with `owner` (a GitHub user, `@name`) for CODEOWNERS.
pub fn init_with_owner(
    cwd: &Path,
    all: Vec<Box<dyn Adapter>>,
    owner: Option<&str>,
) -> Result<Vec<String>, CannotCheck> {
    let root = repo_root(cwd)?;
    let mut said = hooks(&root)?;
    said.extend(starter_config(&root, all)?);
    said.extend(settings::swift_format(&root)?);
    said.extend(settings::swiftlint(&root)?);
    said.push(codeowners(&root, owner)?);
    Ok(said)
}

/// The folder git runs hooks from, `core.hooksPath` included, absolute. One place for
/// `house init`, which writes there, and `house doctor`, which checks there.
pub(crate) fn hooks_dir(root: &Path) -> Result<PathBuf, CannotCheck> {
    let out = git(root, &["rev-parse", "--git-path", "hooks"])?;
    let dir = PathBuf::from(out.stdout.trim());
    Ok(if dir.is_relative() {
        root.join(dir)
    } else {
        dir
    })
}

fn hooks(root: &Path) -> Result<Vec<String>, CannotCheck> {
    let dir = hooks_dir(root)?;
    let block = config::load(root)?.hooks.block;
    HOOKS.iter().map(|h| hook(&dir, h, block)).collect()
}

fn hook(dir: &Path, hook: &Hook, block: bool) -> Result<String, CannotCheck> {
    let path = dir.join(hook.name);
    if path.exists() {
        return Ok(format!(
            "house init: {} already exists; add this line to it: {}",
            path.display(),
            hook_line(hook, block)
        ));
    }
    std::fs::create_dir_all(dir).map_err(|e| io_cannot(dir, e))?;
    std::fs::write(&path, hook_script(hook, block)).map_err(|e| io_cannot(&path, e))?;
    make_executable(&path)?;
    let kind = if block { "blocking" } else { "report-only" };
    Ok(format!("house init: wrote {} ({kind})", path.display()))
}

/// `@name` form; a bare name gets the `@`.
fn owner_handle(owner: &str) -> String {
    format!("@{}", owner.trim_start_matches('@'))
}

fn codeowners_lines(protected: &[String], owner: &str) -> Vec<String> {
    protected
        .iter()
        .map(|p| {
            let pat = if p.starts_with("**/") {
                p.to_string()
            } else {
                format!("/{p}")
            };
            format!("{pat} {owner}")
        })
        .collect()
}

fn codeowners(root: &Path, owner: Option<&str>) -> Result<String, CannotCheck> {
    let path = root.join(CODEOWNERS_PATH);
    let handle = owner.map_or_else(|| "@<github user>".to_string(), owner_handle);
    let lines = codeowners_lines(&crate::approval::protected(root)?, &handle);
    if path.exists() || owner.is_none() {
        let why = if path.exists() {
            format!("{CODEOWNERS_PATH} already exists; left as it is")
        } else {
            format!("no --owner given, {CODEOWNERS_PATH} not written")
        };
        return Ok(format!(
            "house init: {why}; add these lines to it:\n{}",
            lines.join("\n")
        ));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| io_cannot(dir, e))?;
    }
    let text = format!(
        "# house: the files only the owner may change\n{}\n",
        lines.join("\n")
    );
    std::fs::write(&path, text).map_err(|e| io_cannot(&path, e))?;
    Ok(format!("house init: wrote {CODEOWNERS_PATH} for {handle}"))
}

/// The ESLint rules that hold a JavaScript or TypeScript function and file to house's
/// R3 limits (60 and 400 lines, as scripts/r3_count.py counts the other languages).
pub const ESLINT_R3_RULES: &str =
    r#"rules: { "max-lines-per-function": ["error", 60], "max-lines": ["error", 400] }"#;

/// In a JavaScript or TypeScript repo, the starter's note on R3 (its comment lines in
/// `.house.toml`) and the line init prints: house counts no JS/TS function, ESLint does
/// when the repo's config asks it to.
fn eslint_size_note(node: bool) -> Option<(String, String)> {
    node.then(|| {
        let comment = format!(
            "\n# TypeScript and JavaScript: R3 function length is ESLint's, set in eslint.config at\n\
             # the house limits: {ESLINT_R3_RULES}\n\
             # r3 owns file length and drops ESLint's max-lines when it runs; max-lines keeps\n\
             # the limit in editors.\n"
        );
        let said = format!(
            "house init: R3 function length in TypeScript and JavaScript is ESLint's; add to eslint.config: {ESLINT_R3_RULES}"
        );
        (comment, said)
    })
}

fn starter_config(root: &Path, all: Vec<Box<dyn Adapter>>) -> Result<Vec<String>, CannotCheck> {
    let path = root.join(config::FILE);
    if path.exists() {
        return Ok(vec![format!(
            "house init: {} already exists; left as it is",
            config::FILE
        )]);
    }
    let files = tracked(root)?;
    let ctx = Context {
        root: root.to_path_buf(),
        stage: Stage::Commit,
        languages: languages(root, &files),
        files,
        push_range: None,
    };
    let node = node_repo(&ctx);
    let names = starter_tools(&ctx, &all);
    let test_paths = if names.contains(&"jscpd") {
        "\n# To leave test paths out of R5, uncomment and adapt this example.\n\
         # [paths]\n\
         # tests = [\"tests/\"]\n"
    } else {
        ""
    };
    let names = names
        .iter()
        .map(|name| format!("\"{name}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let note = eslint_size_note(node);
    let text = format!(
        "# house: the tools each stage runs, by adapter name.\n\
         # Without a list, every tool runs and skips itself when no file concerns it.\n\
         [tools]\n\
         commit = [{names}]\n{}{test_paths}",
        note.as_ref().map_or("", |(comment, _)| comment.as_str())
    );
    std::fs::write(&path, text).map_err(|e| io_cannot(&path, e))?;
    let wrote = format!("house init: wrote {} with tools [{names}]", config::FILE);
    Ok([wrote]
        .into_iter()
        .chain(note.map(|(_, said)| said))
        .collect())
}

/// A JavaScript or TypeScript repo: a tsconfig.json (so its tools are listed before
/// its first code file is) or a JS/TS file. Not a package.json alone: a Python or
/// Rust repo may hold one for a tool it runs.
fn node_repo(ctx: &Context) -> bool {
    ctx.files.iter().any(|f| {
        Path::new(f).file_name() == Some("tsconfig.json".as_ref())
            || JS_EXTENSIONS.iter().any(|ext| f.ends_with(ext))
    })
}

/// Whether the repo has files for `adapter`: its own input, or, in a JavaScript or
/// TypeScript repo, one of the tools such a repo needs before its first code file.
/// One rule for `house init`'s starter list and `house tools`.
pub fn has_files_for(adapter: &dyn Adapter, ctx: &Context) -> bool {
    let node_tool = matches!(
        adapter.name(),
        "prettier" | "eslint" | "tsc" | "semgrep" | "r3"
    );
    (node_tool && node_repo(ctx)) || adapter.has_starter_input(ctx)
}

fn starter_tools(ctx: &Context, all: &[Box<dyn Adapter>]) -> Vec<&'static str> {
    // A repo that formats with SwiftFormat names it instead of swift format: two
    // formatters must not meet on one file.
    let swiftformat = settings::uses_swiftformat(&ctx.root);
    let starter = |a: &dyn Adapter| match a.name() {
        "swiftformat" => swiftformat,
        "swift-format" => !swiftformat,
        _ => a.runs_by_default(),
    };
    all.iter()
        .filter(|a| starter(a.as_ref()) && has_files_for(a.as_ref(), ctx))
        .map(|a| a.name())
        .collect()
}

fn make_executable(path: &Path) -> Result<(), CannotCheck> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| io_cannot(path, e))
}

fn io_cannot(path: &Path, e: std::io::Error) -> CannotCheck {
    CannotCheck {
        what: format!("{} cannot be written: {e}", path.display()),
        fix: "check the folder's permissions".into(),
    }
}
