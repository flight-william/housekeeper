# Review: the Swift formatter and SwiftLint agree on layout, 2026-12-05

The problem, reported by the muwatch session on 2026-12-04: code formatted as house says (swift
format, defaults) failed house's SwiftLint. Measured on muwatch's code, formatted by each
formatter: `trailing_comma`, `opening_brace` and `closure_parameter_position` rise after
formatting with both Apple's swift format and SwiftFormat. File, function and type length rise
too, because wrapping adds lines; they are R3 by design and stay.

## First delivery (ebde31e, replaced before any push): SwiftLint yields at run time

The three findings were dropped whenever a formatter was among the stage's tools (`yields_to`).

- **Work checker (Sonnet):** every claim proven. One gap: SwiftFormat makes the clash only on
  code that was already wrapped, since it has no default maximum width.
- **Code reviewer (Opus), High:** dropped when the formatter is named but never read the file.
  Reproduced with a `.swiftformat --exclude` folder and with `// swift-format-ignore-file`:
  layout was then checked by nothing. **Ruling: accepted; the design is replaced.**
- **Medium:** a repo's explicit SwiftLint choice (`trailing_comma: mandatory_comma: true`) was
  overridden silently. **Ruling: accepted; replaced.**
- **Medium:** CI never runs SwiftFormat, so its half was untested there. **Ruling: the new
  design's SwiftLint half runs in CI. SwiftFormat's own run is still skipped where it is not
  installed (CI), and that gap is stated.**
- **Low:** the module doc was stale, and the `yields_to` pin was loosened. **Ruling: both are
  moot, since the runtime change is reverted.**

## Second delivery: `house init` writes the setting

`house init`, in a repo with Swift files and no `.swiftlint.yml`, writes one that lists the three
rules under `disabled_rules`, with a comment saying why. With a `.swiftlint.yml` already present,
it leaves the file alone and prints the three rules to add. The choice is visible in the repo,
and the repo can change it. No finding is dropped out of sight.

- **Tests:** tests/swift_layout.rs, red first (5 of 6 failing), then green:
  - each formatter's own output fails SwiftLint by default;
  - after init it passes, with swift format and with SwiftFormat;
  - the file turns off exactly the three rules;
  - an existing file is left alone, with the lines printed;
  - a repo with no Swift gets no file.
- **Result:** `cargo test --offline --locked` 602 passed, 0 failed. fmt and clippy `-D warnings`
  are clean.
- **For repos already adopted** (muwatch): run `house init` again, or add the three rules to
  `disabled_rules` yourself. `.swiftlint.yml` is protected, so that commit needs the owner's line.
