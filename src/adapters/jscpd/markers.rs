//! jscpd 5.4.3 scans raw bytes for its case-sensitive paired directives,
//! regardless of the language or whether the words occur inside a string.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Seek, SeekFrom, Write};
use std::path::Path;

const PREFIX: &[u8; 5] = b"jscpd";
const SUFFIXES: &[&[u8]] = &[b":ignore-start", b":ignore-end"];

pub(super) fn neutralize<'a>(
    input: &Path,
    names: impl Iterator<Item = &'a String>,
) -> io::Result<()> {
    let mut used = HashSet::new();
    let mut affected = Vec::new();
    for name in names {
        let path = input.join(name);
        let offsets = locate(&path, &mut used)?;
        if !offsets.is_empty() {
            affected.push((path, offsets));
        }
    }
    if affected.is_empty() {
        return Ok(());
    }
    // Substitute the same unused spelling throughout the scan. Choosing one that
    // cannot collide with existing text preserves comparisons of string literals.
    let replacement = unused_prefix(&used)?;
    for (path, offsets) in affected {
        let mut file = File::options().write(true).open(path)?;
        for offset in offsets {
            file.seek(SeekFrom::Start(offset))?;
            file.write_all(&replacement)?;
        }
    }
    Ok(())
}

fn locate(path: &Path, used: &mut HashSet<[u8; PREFIX.len()]>) -> io::Result<Vec<u64>> {
    let mut file = BufReader::new(File::open(path)?);
    let mut line = Vec::new();
    let mut offsets = Vec::new();
    let mut line_start = 0;
    while file.read_until(b'\n', &mut line)? != 0 {
        for (start, prefix) in line.windows(PREFIX.len()).enumerate() {
            if prefix == PREFIX
                && SUFFIXES
                    .iter()
                    .any(|suffix| line[start + PREFIX.len()..].starts_with(suffix))
            {
                offsets.push(line_start + start as u64);
            } else if prefix.iter().all(u8::is_ascii_uppercase) {
                // The tokenizer can ignore whitespace after an identifier.
                used.insert(prefix.try_into().expect("fixed-length marker prefix"));
            }
        }
        line_start += line.len() as u64;
        line.clear();
    }
    Ok(offsets)
}

fn unused_prefix(used: &HashSet<[u8; PREFIX.len()]>) -> io::Result<[u8; PREFIX.len()]> {
    let mut candidate = [b'A'; PREFIX.len()];
    while used.contains(&candidate) {
        let Some(index) = candidate.iter().rposition(|&byte| byte != b'Z') else {
            return Err(io::Error::other(
                "no unused spelling for jscpd ignore markers",
            ));
        };
        candidate[index] += 1;
        candidate[index + 1..].fill(b'A');
    }
    Ok(candidate)
}
