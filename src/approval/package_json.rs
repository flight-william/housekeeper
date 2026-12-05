//! The parts of a `package.json` that could change which programs the checks run, or
//! how, so a change to them needs the owner's approval line; the rest (registry version
//! bumps, new registry dependencies, scripts) does not, so a dependency update merges
//! without the owner. Decided from the file's text alone, the same way every time.
//!
//! - `prettier`: Prettier reads its settings from this key.
//! - Any dependency or override whose source is not the npm registry: a local folder or
//!   tarball, git, a URL, an `npm:` alias, `link:`, `workspace:`. Not only the tools
//!   themselves: an ESLint config imports packages, ESLint loads a parser, and any of
//!   them from elsewhere could be another program.
//! - `name` and `workspaces`: a folder of the repo named like a package, in a workspace,
//!   stands in for it while every version range stays a registry one.
//! - pnpm's `patchedDependencies` and `packageExtensions`, which change installed code.
//!
//! ESLint's `eslintConfig` key is not read: house runs ESLint's flat config only. A file
//! added, removed or not a JSON object is judged as a change to the checks, so what
//! cannot be read is never waved through. What a registry version resolves to (the
//! lockfile, `.npmrc`) is not judged here.

use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Keys whose any change is guarded: settings, and what can make a folder a package.
const WHOLE: [&[&str]; 5] = [
    &["prettier"],
    &["name"],
    &["workspaces"],
    &["pnpm", "patchedDependencies"],
    &["pnpm", "packageExtensions"],
];

/// Tables of package sources: each leaf is a version range or another source.
const SOURCES: [&[&str]; 7] = [
    &["dependencies"],
    &["devDependencies"],
    &["optionalDependencies"],
    &["peerDependencies"],
    &["overrides"],
    &["resolutions"],
    &["pnpm", "overrides"],
];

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
    for path in WHOLE {
        if at(&old, path) != at(&new, path) {
            parts.push(path.join("."));
        }
    }
    for path in SOURCES {
        let (was, is) = (leaves(at(&old, path)), leaves(at(&new, path)));
        for (key, value) in &is {
            if was.get(key) != Some(value) && !registry(value) {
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

/// Whether a source is the npm registry: a version range (`^9.1.0`, `>=5 <6`,
/// `1.0.0-beta.2+b || 2`) or a dist-tag (`latest`). Read as npm reads a spec: a leading
/// `.` or `~/`, or a tarball name, is a local path; `:`, `/`, `#` and `@` mark git, URLs,
/// aliases and protocols. Anything else is not the registry.
fn registry(spec: &Value) -> bool {
    let Some(s) = spec.as_str() else {
        return false;
    };
    let lower = s.trim().to_ascii_lowercase();
    let local = lower.starts_with('.')
        || lower.starts_with("~/")
        || [".tgz", ".tar", ".tar.gz"]
            .iter()
            .any(|ext| lower.ends_with(ext));
    let plain = s.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(
                c,
                '.' | '^' | '~' | '<' | '>' | '=' | '|' | '*' | '-' | '+' | ' '
            )
    });
    plain && !local
}

fn at<'a>(root: &'a Map<String, Value>, path: &[&str]) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    rest.iter().try_fold(root.get(*first)?, |v, key| v.get(key))
}

/// Every leaf under `value`, keyed by its dotted path (npm overrides nest; a list's
/// items are keyed by their place).
fn leaves(value: Option<&Value>) -> BTreeMap<String, Value> {
    fn walk(prefix: &str, value: &Value, out: &mut BTreeMap<String, Value>) {
        let join = |k: &str| {
            if prefix.is_empty() {
                k.to_string()
            } else {
                format!("{prefix}.{k}")
            }
        };
        match value {
            Value::Object(map) => map.iter().for_each(|(k, v)| walk(&join(k), v, out)),
            Value::Array(items) => items
                .iter()
                .enumerate()
                .for_each(|(i, v)| walk(&join(&i.to_string()), v, out)),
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
