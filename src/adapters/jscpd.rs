//! R5 duplication, read from jscpd 5.4.3's JSON reporter. A filename can
//! contain the separators in its text reporter, so only JSON can name it exactly.

use super::{Exits, script_path};
use crate::adapter::{Adapter, CannotCheck, Command, Context, FileSource, Output};
use crate::config::Paths;
use crate::files::{code_extension, without_excluded};
use crate::finding::Finding;
use crate::run::first_line;
use scan::Scan;
use std::cell::RefCell;
use std::collections::BTreeMap;

mod markers;
mod objects;
mod report;
mod scan;

const NAME: &str = "jscpd";
const MIN_TOKENS: u32 = 50;
const MIN_LINES: u32 = 8;
const EXITS: Exits = Exits {
    ran: &[0],
    found: &[1],
};

#[derive(Default)]
pub struct Jscpd {
    scan: RefCell<Option<Scan>>,
}

impl Adapter for Jscpd {
    fn name(&self) -> &'static str {
        NAME
    }

    fn program(&self) -> &'static str {
        NAME
    }

    fn brew_formula(&self) -> &'static str {
        NAME
    }

    fn has_starter_input(&self, ctx: &Context) -> bool {
        has_code(ctx, &ctx.files)
    }

    fn command(&self, _ctx: &Context) -> Option<Command> {
        let scan = self.scan.borrow();
        let scratch = scan.as_ref()?.scratch();
        Some(Command {
            program: self.program().into(),
            args: vec![
                "--config".into(),
                script_path("jscpd.json"),
                "--min-tokens".into(),
                MIN_TOKENS.to_string(),
                "--min-lines".into(),
                MIN_LINES.to_string(),
                // Match the full range of file sizes in bytes so jscpd cannot skip a large file.
                "--max-size".into(),
                u64::MAX.to_string(),
                "--reporters".into(),
                "json".into(),
                "--output".into(),
                scratch.join("report").to_string_lossy().into_owned(),
                "--exit-code".into(),
                "1".into(),
                "--no-colors".into(),
                "--no-gitignore".into(),
                "--".into(),
                scratch.join("input").to_string_lossy().into_owned(),
            ],
        })
    }

    fn prepare(
        &self,
        ctx: &Context,
        paths: &Paths,
        source: FileSource<'_>,
    ) -> Result<bool, CannotCheck> {
        let exclude = [paths.exclude.as_slice(), paths.tests.as_slice()].concat();
        let stage_files = without_excluded(ctx.files.clone(), &exclude);
        if stage_files.is_empty()
            || (matches!(source, FileSource::WorkingTree) && !has_code(ctx, &stage_files))
        {
            return Ok(false);
        }
        let scan = Scan::new(ctx, &exclude, &stage_files, source)?;
        let ready = scan.is_some();
        self.scan.replace(scan);
        Ok(ready)
    }

    fn parse(&self, ctx: &Context, out: &Output) -> Result<Vec<Finding>, CannotCheck> {
        let scan = self.scan.borrow();
        let scan = scan
            .as_ref()
            .ok_or_else(|| unreadable("no prepared scan"))?;
        let json = scan.read_report().map_err(|error| {
            if out.stderr.trim().is_empty() {
                unreadable(error)
            } else {
                unreadable(format_args!(
                    "{error} (jscpd reported {})",
                    first_line(&out.stderr)
                ))
            }
        });
        parse_report(
            json.as_deref().map_err(Clone::clone),
            scan.names(),
            &ctx.files,
            out,
        )
    }

    fn finished(&self, _ctx: &Context) {
        self.scan.take();
    }
}

/// Judge jscpd's exit and interpret its report for the files in the stage.
pub fn parse_report(
    report: Result<&str, CannotCheck>,
    names: &BTreeMap<String, String>,
    files: &[String],
    out: &Output,
) -> Result<Vec<Finding>, CannotCheck> {
    EXITS.check(NAME, out, true)?;
    let report: report::Report = serde_json::from_str(report?).map_err(unreadable)?;
    // An exit with only old copies is still a valid run with copies.
    EXITS.check(NAME, out, !report.duplicates.is_empty())?;
    report.findings(names, files)
}

fn has_code(ctx: &Context, files: &[String]) -> bool {
    files
        .iter()
        .any(|f| code_extension(f).is_some() || ctx.languages.contains_key(f))
}

fn unreadable(error: impl std::fmt::Display) -> CannotCheck {
    CannotCheck {
        what: format!("jscpd's JSON report could not be read: {error}"),
        fix: "run jscpd by hand in the repo to see why".into(),
    }
}
