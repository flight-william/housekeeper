//! Count each reported line only once per file. A broad span can split into
//! smaller spans when another file is removed, so span counts are not stable.

use super::{MIN_LINES, NAME, unreadable};
use crate::adapter::CannotCheck;
use crate::finding::{Finding, Measure, Place};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashSet};

const PREVIEW_LIMIT: usize = 3;

#[derive(Deserialize)]
pub(super) struct Report {
    pub(super) duplicates: Vec<Duplicate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Duplicate {
    first_file: Fragment,
    second_file: Fragment,
}

#[derive(Deserialize)]
struct Fragment {
    name: String,
    start: u32,
    end: u32,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct Span {
    start: u32,
    end: u32,
}

#[derive(Default)]
struct Duplication<'a> {
    spans: Vec<Span>,
    peers: BTreeSet<(&'a str, Span)>,
}

impl Report {
    pub(super) fn findings(
        &self,
        names: &BTreeMap<String, String>,
        files: &[String],
    ) -> Result<Vec<Finding>, CannotCheck> {
        let stage: HashSet<_> = files.iter().map(String::as_str).collect();
        let mut by_file: BTreeMap<&str, Duplication<'_>> = BTreeMap::new();
        for pair in &self.duplicates {
            let first = pair.first_file.resolve(names)?;
            let second = pair.second_file.resolve(names)?;
            for ((file, span), peer) in [(first, second), (second, first)] {
                if stage.contains(file) {
                    let copies = by_file.entry(file).or_default();
                    copies.spans.push(span);
                    copies.peers.insert(peer);
                }
            }
        }
        Ok(by_file
            .into_iter()
            .map(|(file, copies)| copies.finding(file))
            .collect())
    }
}

impl Fragment {
    fn resolve<'a>(
        &self,
        names: &'a BTreeMap<String, String>,
    ) -> Result<(&'a str, Span), CannotCheck> {
        let file = names
            .get(&self.name)
            .ok_or_else(|| unreadable(format_args!("unknown input {:?}", self.name)))?;
        let Fragment { start, end, .. } = *self;
        if start == 0 || end < start {
            return Err(unreadable(format_args!(
                "invalid line range {start}–{end} in {:?}",
                self.name
            )));
        }
        Ok((file, Span { start, end }))
    }
}

impl std::fmt::Display for Span {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}–{}", self.start, self.end)
    }
}

fn union(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_unstable();
    let mut covered: Vec<Span> = Vec::new();
    for span in spans {
        if let Some(last) = covered.last_mut()
            && span.start <= last.end.saturating_add(1)
        {
            last.end = last.end.max(span.end);
        } else {
            covered.push(span);
        }
    }
    covered
}

impl Duplication<'_> {
    fn finding(self, file: &str) -> Finding {
        let covered = union(self.spans);
        let lines: u32 = covered.iter().map(|span| span.end - span.start + 1).sum();
        let ranges = preview(covered.iter().map(ToString::to_string), |count| {
            let label = if count == 1 { "range" } else { "ranges" };
            format!(", +{count} more {label}")
        });
        let peers = preview(
            self.peers
                .iter()
                .map(|(path, span)| format!("{path}:{span}")),
            |count| {
                let label = if count == 1 { "location" } else { "locations" };
                format!(", +{count} more {label}")
            },
        );
        Finding {
            rule: "R5".into(),
            place: Place::File(file.into()),
            line: Some(covered[0].start),
            what: format!("{lines} duplicated lines ({ranges}), also at {peers}"),
            fix: "keep one definition and use it from both places".into(),
            tool_rule: NAME.into(),
            measure: Some(Measure {
                value: f64::from(lines),
                unit: "lines".into(),
                limit: f64::from(MIN_LINES),
            }),
        }
    }
}

fn preview(
    items: impl ExactSizeIterator<Item = String>,
    more: impl FnOnce(usize) -> String,
) -> String {
    let remaining = items.len().saturating_sub(PREVIEW_LIMIT);
    let mut text = items.take(PREVIEW_LIMIT).collect::<Vec<_>>().join(", ");
    if remaining != 0 {
        text.push_str(&more(remaining));
    }
    text
}
