# Setting up house

house runs the tools that check our rules, replies to agents in one format and records each run.

## Install

```sh
brew tap-new local/house
cp Formula/house.rb "$(brew --repo local/house)/Formula/"
brew install local/house/house
```

The formula builds from source with cargo and installs the Semgrep pattern files to
`$(brew --prefix)/share/house/patterns`. The `house` command is a wrapper that sets
`HOUSE_PATTERNS_DIR` to that folder.

## Tools per language

house calls these; it never judges code itself. A missing tool is reported as "cannot check"
with the install line. Install only what a repo uses: `house tools` in the repo lists the
tools it needs, says which are missing, and prints one `brew install` line for them. A
TypeScript repo needs no Python or Swift tools.

| language | tools |
|---|---|
| all | `brew install gitleaks semgrep jscpd`. House finds jscpd on PATH. |
| Rust | cargo fmt, clippy (with rustup), `brew install cargo-deny` |
| Swift | `brew install swiftlint` (`swift format` ships with the toolchain); `brew install swiftformat` for a repo that names `swiftformat` in `.house.toml` |
| Python | `brew install ruff` (coverage.py in the project's venv) |
| shell | `brew install shellcheck` |
| TypeScript / JavaScript | `npm install --save-dev prettier eslint typescript typescript-eslint` in the repo, and an `eslint.config.js`. In a repo with a `package.json`, house runs Prettier, ESLint and tsc from `node_modules/.bin` only. Without one, it uses that copy or the one on PATH (`brew install prettier eslint typescript`). |

Each size has one owner, so one long file is one finding. A file's length (R3, 400 lines) is
house's own counter for every language, Swift included: SwiftLint's `file_length` is not
reported, whatever `.swiftlint.yml` sets it to, as long as r3 runs. A `[tools]` list that
names `swiftlint` and not `r3` keeps SwiftLint's `file_length` instead; list `r3` to have
one limit for every language. Function and type length in Swift are
SwiftLint's (`function_body_length`, `type_body_length`), in Rust clippy's, in Python
house's counter, in TypeScript and JavaScript ESLint's (`max-lines-per-function`, only when the
repo's config sets it: `house init` prints the rules, at 60 and 400 lines). ESLint's `max-lines` gives way to r3 as SwiftLint's `file_length` does.

## Start a repo

```sh
cd your-repo
house init
```

`house init` writes `.house.toml`, the protected-file list and the git hooks, and, for a repo
with Swift files and no `.swift-format`, one with the indentation those files use, and with no
`.swiftlint.yml`, one that leaves layout to the formatter. Commit them.

## On a runner

A runner checks each pull request with `house check --stage merge --config-from <base>`: the
push stage's tools and tests, then the commit-msg checks on every commit of the pull request,
by the base's rules. [docs/adopting.md](adopting.md#the-runner) sets it up.

## What the reply means

One line per finding:

```
R4 src/score.py:88 score_hand: complexity 14, limit 10. fix: split the branches into helpers. [ruff C901]
```

rule, place, what, `fix:` the action to take, then the tool's own rule id in brackets.
The first line says how many to fix and how many could not be checked.

| exit | meaning | what to do |
|---|---|---|
| 0 | nothing to fix | carry on |
| 1 | findings | fix each line, run again |
| 2 | house could not check (tool missing, crash, hang) | install the tool or report it |

`house check --json` gives the same findings as JSON. Every run adds one line to
`~/Library/Logs/house/runs/<YYYY-MM>.jsonl` (set `HOUSE_LOG_DIR` to move it).
