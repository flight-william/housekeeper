//! The parts of a `package.json` that decide the checks, so a change to them needs the
//! owner's approval line, while the rest (versions, new dependencies, scripts) does not:
//! a dependency update merges without the owner, and a change that could turn a check
//! off still cannot. Decided from the file's text alone, the same way every time.
//!
//! - `prettier`: Prettier reads its settings from this key.
//! - The tools house runs from `node_modules/.bin` (`TOOL_PACKAGES`), in any dependency
//!   table: a registry version range is free; any other source (`npm:` alias, git, URL,
//!   `file:`, `link:`, `workspace:`) could put another program in the tool's place.
//! - Overrides that name one of those tools (`overrides`, `resolutions`,
//!   `pnpm.overrides`), which can do the same from outside the dependency tables.
//!
//! ESLint's `eslintConfig` key is not read: house runs ESLint's flat config only, which
//! never reads it. A file added, removed or not a JSON object is judged as a change to
//! the checks, so what cannot be read is never waved through.

use crate::adapters::node::TOOL_PACKAGES;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

const DEPENDENCIES: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

const OVERRIDES: [&[&str]; 3] = [&["overrides"], &["resolutions"], &["pnpm", "overrides"]];

/// The guarded parts that differ between `old` and `new` (`None`: no such file), named
/// as dotted keys; empty when the change leaves the checks as they were.
pub fn guarded(old: Option<&str>, new: Option<&str>) -> Vec<String> {
    if old == new {
        return Vec::new();
    }
    let (Some(old), Some(new)) = (old, new) else {
        return vec!["the file itself, added or removed".into()];
    };
    let (Some(old), Some(new)) = (object(old), object(new)) else {
        return vec!["a file that is not a JSON object".into()];
    };
    let mut parts = Vec::new();
    if old.get("prettier") != new.get("prettier") {
        parts.push("prettier".to_string());
    }
    for table in DEPENDENCIES {
        for tool in TOOL_PACKAGES {
            let (was, is) = (spec(&old, table, tool), spec(&new, table, tool));
            if was != is && [was, is].into_iter().flatten().any(|s| !registry(s)) {
                parts.push(format!("{table}.{tool}"));
            }
        }
    }
    for path in OVERRIDES {
        let (was, is) = (leaves(at(&old, path)), leaves(at(&new, path)));
        let mut keys: Vec<&String> = was.keys().chain(is.keys()).collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            if names_a_tool(key) && was.get(key) != is.get(key) {
                parts.push(format!("{}.{key}", path.join(".")));
            }
        }
    }
    parts
}

fn object(text: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str(text) {
        Ok(Value::Object(map)) => Some(map),
        _ => None,
    }
}

fn spec<'a>(root: &'a Map<String, Value>, table: &str, tool: &str) -> Option<&'a Value> {
    root.get(table)?.get(tool)
}

/// Whether a dependency's value is a registry version range (`^9.1.0`, `>=5 <6`,
/// `latest`), not another source: no `:`, `/`, `#` or `@`.
fn registry(spec: &Value) -> bool {
    spec.as_str().is_some_and(|s| {
        s.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(
                    c,
                    '.' | '^' | '~' | '<' | '>' | '=' | '|' | '*' | '-' | '+' | ' '
                )
        })
    })
}

fn at<'a>(root: &'a Map<String, Value>, path: &[&str]) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    rest.iter().try_fold(root.get(*first)?, |v, key| v.get(key))
}

/// Every leaf under `value`, keyed by its dotted path (npm overrides nest).
fn leaves(value: Option<&Value>) -> BTreeMap<String, Value> {
    fn walk(prefix: &str, value: &Value, out: &mut BTreeMap<String, Value>) {
        match value {
            Value::Object(map) => {
                for (k, v) in map {
                    let key = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}.{k}")
                    };
                    walk(&key, v, out);
                }
            }
            leaf => {
                out.insert(prefix.to_string(), leaf.clone());
            }
        }
    }
    let mut out = BTreeMap::new();
    if let Some(value) = value {
        walk("", value, &mut out);
    }
    out
}

/// Whether an override key names a tool: `eslint`, `eslint@<9`, `foo>eslint`,
/// `**/prettier`, `typescript-eslint>typescript`.
fn names_a_tool(key: &str) -> bool {
    key.split(['>', '/', '@', ' ', '.'])
        .any(|part| TOOL_PACKAGES.contains(&part))
}
