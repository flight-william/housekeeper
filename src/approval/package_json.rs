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
//! - `packageManager` set to anything but a released version (Corepack takes a URL).
//!
//! An `npm:` alias bumped within the same package is free, as Dependabot does it.
//!
//! ESLint's `eslintConfig` key is not read: house runs ESLint's flat config only. A file
//! added, removed or not a JSON object is judged as a change to the checks, so what
//! cannot be read is never waved through. Not judged here: what a registry version
//! resolves to (the lockfile, `.npmrc`), and pnpm settings outside package.json
//! (`pnpm-workspace.yaml`, `.pnpmfile.cjs`).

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
            let before = was.get(key);
            if before != Some(value) && !registry(value) && !same_alias(before, value) {
                parts.push(format!("{}.{}", path.join("."), key.join(".")));
            }
        }
    }
    let manager = new.get("packageManager");
    if old.get("packageManager") != manager && !manager.is_none_or(release) {
        parts.push("packageManager".to_string());
    }
    parts
}

/// Whether `value` is an `npm:` alias to the same package `before` aliased, at a
/// registry range: Dependabot's bump of an alias, not a swap.
fn same_alias(before: Option<&Value>, value: &Value) -> bool {
    let target = |v: &Value| {
        let rest = v.as_str()?.strip_prefix("npm:")?;
        let at = rest.rfind('@').filter(|i| *i > 0)?;
        let range = Value::String(rest[at + 1..].to_string());
        registry(&range).then(|| rest[..at].to_string())
    };
    matches!((before.and_then(target), target(value)), (Some(a), Some(b)) if a == b)
}

/// Whether a `packageManager` value is a released version (`pnpm@9.15.0+sha512.abc`),
/// not a URL Corepack would download from.
fn release(value: &Value) -> bool {
    value.as_str().is_some_and(|s| {
        let (name, version) = s.rsplit_once('@').unwrap_or(("", ""));
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '@' | '/'))
            && version.starts_with(|c: char| c.is_ascii_digit())
            && version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-'))
    })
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

/// Every leaf under `value`, keyed by its path of keys (npm overrides nest; a list's
/// items are keyed by their place). A list of segments, not a dotted string: the key
/// `"a.b"` and `"a": {"b"}` are different packages to npm and must not collide.
fn leaves(value: Option<&Value>) -> BTreeMap<Vec<String>, Value> {
    fn walk(path: &mut Vec<String>, value: &Value, out: &mut BTreeMap<Vec<String>, Value>) {
        let mut step = |key: String, v: &Value, out: &mut BTreeMap<Vec<String>, Value>| {
            path.push(key);
            walk(path, v, out);
            path.pop();
        };
        match value {
            Value::Object(map) => map.iter().for_each(|(k, v)| step(k.clone(), v, out)),
            Value::Array(items) => items
                .iter()
                .enumerate()
                .for_each(|(i, v)| step(i.to_string(), v, out)),
            leaf => {
                out.insert(path.clone(), leaf.clone());
            }
        }
    }
    let mut out = BTreeMap::new();
    if let Some(value) = value {
        walk(&mut Vec::new(), value, &mut out);
    }
    out
}
