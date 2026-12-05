# Review: R5 "Not copied", checked by jscpd, 2026-11-29

**Status (2026-11-29, 22:15): accepted, with one limit the owner chose to ship with.** Four
review gates and three fix passes; the last gate's code review found the code correct and one
limit that no patch removes (jscpd hides some copies depending on path order); the owner's
answer was "Ship with the limit stated", and the check of the final change is "accept". This
file is long because the delivery took four rounds: it is kept in order of time. Read "What was
delivered" just below, then "The owner's answers" (three sections of that name, in time order)
and "Open decisions for the owner (current)".

## What was delivered (final)

- **R5 "Not copied"**: the adapter `jscpd` (`src/adapters/jscpd.rs`,
  `src/adapters/jscpd/{scan,objects,report,markers}.rs`), run at every stage by default.
- **A finding** is a file that holds duplicated code: one per file in the stage, measured as the
  number of its lines that jscpd reported as duplicated. An excuse is (R5, file, `value`).
- **What is compared:** the index at commit, the pushed commit at push and merge (read from git
  objects), tracked working-tree files at `house check --all`.
- **What a repo cannot do:** switch it off with `.jscpd.json`, bring its own jscpd in
  `node_modules`, or silence a copy with `jscpd:ignore` comments. jscpd is taken from PATH only.
- **`[paths] tests`** in `.house.toml` names test paths, left out of R5 only.
- **The limit the owner accepted:** jscpd does not report every copy; removing, fixing or
  renaming a file can reveal one on a file the change did not touch; it is a real copy and has
  to be fixed, not excused. Stated in the README, "When a change reveals a copy".
- **This repo:** `jscpd` is NOT in its own `[tools]` yet. The follow-up pull request removes
  house's own copies in `src/` (20 findings, 10 clones, with `tests/` left out), then adds
  `jscpd` to `[tools]` and `tests = ["tests/"]` to `[paths]`; both edits are approved by the owner.
- **Last verified by the coordinator** on the uncommitted tree: fmt 0, clippy `-D warnings` 0,
  663 tests passed, 0 failed, `house check --all` exit 0 (F8). The two README sentences of F9
  were verified by the builder only, before the commit-stage run named in the commit message.

## Where the work is

- Worktree `/Users/proagent/orca/workspaces/housekeeper/r5-not-copied`, branch
  `flight-william/r5-not-copied`, base bc1d898 (main). Three commits, local, not pushed: the
  model ids, the CI install line, and the delivery with this file.
- Built by Codex (gpt-6.2-sol, high effort) through Orca, run `run_9a8e23358080`; coordinated,
  verified and committed by a Claude Code session (claude-fable-5-2); reviewers Opus, checkers
  Sonnet. The dispatch ids are in each section below.
- The builder's reports, the reviewers' test repos and the probe logs are in the session
  scratchpad and in `/tmp`, outside the repo; a reboot clears them (one already did, at 15:20).
  Their findings are in this file.
- Next: rebase onto pull request #10 (`ts-house`, version 0.5.0), full checks on the combined
  tree, the owner's word to push. One release carries both.
- To undo: `git revert` the three commits, or delete the branch. main is untouched.

## Why

The owner asked (in the KOLConnect session, relayed here, then confirmed in this one) for house to
detect duplicated code, so projects do not each bolt on their own detector. In KOLConnect two
parallel builders wrote the same helper on the same day and nothing reported it.

## The owner's decisions (2026-11-29)

| Question | Answer |
|---|---|
| Shape | "Enforcing adapter": each clone touching a changed file is an R5 finding; existing clones go on the excuse list at adoption |
| Test files | "Skip tests at first": left out by a setting in `.house.toml` |
| Who builds | "use codex for implementation" |
| Protected edits | "add", then chose all three: the model ids `gpt-6.2-sol` and `claude-fable-5-2` in `[commit] models`; `jscpd` in this repo's `[tools]`; `jscpd` in the CI `brew install` line |

Not yet decided by the owner:

1. Whether this repo's `.house.toml` names `tests/` under `[paths] tests` (protected edit, not approved).
2. What to do with the copies house finds in its own code: fix them in this branch, or excuse
   them (deadline at most 56 days).
3. How commits are made here once `jscpd` is in `[tools]`: the pre-commit hook runs the installed
   house 0.4.1, which does not know `jscpd`, so it cannot check until a release with the adapter
   is installed.

## What was built

- `src/adapters/jscpd.rs`, `src/adapters/jscpd/scan.rs`: the adapter. It copies the tracked code
  files (minus `[paths] exclude` and `[paths] tests`) into a private temporary folder, runs
  jscpd 5.4.3 on the copy with house's own config (`scripts/jscpd.json`, so the repo's
  `.jscpd.json` is not read), reads the JSON report, and removes the folder. Thresholds: 50 tokens
  and 8 lines. Only clones touching the stage's files are findings; `house check --all` reports all.
- `src/adapter.rs`, `src/cli/stage.rs`: a `prepare` hook on the adapter interface.
- `src/config.rs`: `[paths] tests`.
- `src/files.rs`: `code_extension`, replacing the `KNOWN` list.
- `src/init.rs`: a commented `[paths] tests` example in a starter that names jscpd.
- Docs: `README.md`, `docs/setup.md`, `docs/why.md`.
- Protected, approved: `.house.toml`, `.github/workflows/ci.yml`.

## Coordinator's verification (clean build each time, real jscpd 5.4.3 on PATH)

| Delivery | fmt | clippy `-D warnings` | tests passed / failed | `house check --all` |
|---|---|---|---|---|
| Base | – | – | 593 (builder's count, not rerun by the coordinator) | – |
| T1 | 0 | 0 | 606 / 0 | exit 0 |
| T2 | 0 | 0 | 612 / 0 | exit 0 |
| T3 | 0 | 0 | 613 / 0 | exit 1: "58 to fix", every line R5, no cannot-check (111.6 s) |

T1 and T2 ran before `jscpd` was in this repo's `[tools]`, so their `--all` did not check house's
own code for copies.

## What house finds in itself

- 58 R5 findings with test files included (builder's run, and the coordinator's own run).
- 10 (builder's run only; the coordinator did not rerun this one) with `tests = ["tests/"]`, all in `src/`: eight between adapters under `src/adapters/`
  (cargo_deny, cargo_fmt, clippy, shellcheck, swift_format, swiftformat, swiftlint, gitleaks), one
  between `src/cli/merge.rs` and `src/cli/message.rs`, and a second `cargo_fmt.rs:195` group. The
  full lists are in the T3 report.

So `house check --all` exits 1 on this branch as delivered. That is expected until decisions 1
and 2 above are made.

## Review gate

Two read-only agents were started at 13:50: a work checker (Sonnet, in a detached worktree at
`<session scratchpad>/r5-check`) and a code reviewer (Opus).

### Work checker (Sonnet): nothing the builder claimed was false

| Claim | Verdict |
|---|---|
| `cargo fmt --check` and clippy `-D warnings` exit 0 | PROVEN |
| `cargo test --offline --locked`: 613 passed, 0 failed | PROVEN |
| release build; `house check --all` exit 1 with 58 findings, all R5, no cannot-check | PROVEN |
| with `tests = ["tests/"]`: 10 findings, every file under `src/`; `.house.toml` restored | PROVEN |
| scope: 18 modified files and 8 new ones, all in the allowed set; Cargo.toml, Cargo.lock, Formula/, `.house-excuses.toml` and the version unchanged | PROVEN |
| existing tests: only pinned lists gained `jscpd` and the known-keys example gained `tests`; no assertion weakened | PROVEN |
| `.house.toml` and `ci.yml` hold exactly the three approved edits | PROVEN |
| no secret in the changed files (`gitleaks dir`: no leaks found) | PROVEN |
| behaviour in a throwaway repo: a staged copy is one R5 line; a staged `.jscpd.json` with `{"ignore":["**"]}` does not hide it; a staged test copy is not reported; no scratch folder left after a run | PROVEN WITH GAPS: no crash or kill case, no leftover check after an exit 2 |
| README statements | PROVEN WITH GAPS: `house init` not run by hand; only TypeScript run through the real tool by the checker; non-UTF-8 names untested |
| the jscpd tests on a machine without jscpd | PROVEN WITH GAPS: see finding C1 |

Checker's findings, with the coordinator's rulings:

- **C1. Ten tests pass by skipping when jscpd is not installed** (9 of the 14 in `tests/jscpd.rs`,
  each opening with `if !installed() { return; }`, and the one in `tests/dash_names.rs`). On such
  a machine nothing proves the finding's place and text, exit 1, `--all`, the `.jscpd.json`
  guard, the excluded third copy, first-line routing, `[paths] tests`, or option-like names.
  **Ruling: known limit, already in the README's "Known limits" for every real tool; not a defect
  of this delivery.** It matters here because CI did not install jscpd before this branch: the
  approved `ci.yml` edit is what makes these tests real on GitHub. Keep that edit in the same
  pull request as the adapter.
- **C2. The checker saw `house check --all` report a production file copying `tests/c.ts` with
  `[paths] tests = ["tests/"]` set**, and concluded the key is a stage-only filter.
  **Ruling: not reproduced; no change.** The coordinator repeated it in a fresh repo (a.ts, b.ts
  and tests/c.ts identical, the key committed, then a staged tests/d.ts): `--all` reported one
  finding, `a.ts` copies `b.ts`, both times. The checker's own item on this repo (10 findings, all
  under `src/`) agrees. What differed in the checker's throwaway repo is unknown.
- **C3. `tests/core_runner.rs`: the comment that said why the starter holds those tools was
  replaced, not only the list.** The old comment said r3 is there because "it counts .py file and
  function length". **Ruling: fix in the fix pass**: restore the reason and add jscpd to it.
- **C4. The T1 report lists the option-like-names test under `tests/jscpd.rs`; it lives in
  `tests/dash_names.rs`.** **Ruling: no change**; the report is not part of the repo.

Not verified by the checker: house killed mid-run (does the scratch folder survive), the push
and merge stages beyond one selection test, non-UTF-8 file names, languages other than
TypeScript, Python and shell through the real tool, and the CI workflow itself.

### Code reviewer (Opus)

**Verdict: accept after fixes.** The copy into a private scratch folder is judged the right
design. The reviewer ran the real jscpd and a copy of the release binary on throwaway repos
(`<session scratchpad>/reviewer-tmp/`, cleared by a reboot); it ran no cargo command.

The coordinator checked H1, H3, M1 and M2 against the code and the machine (noted in each
ruling). H2 and the reviewer's repos were not re-run by the coordinator before the session ended.

#### High

1. **H1. The scan compares the working tree, not what is committed or pushed**
   (`src/adapters/jscpd/scan.rs:23-26,49`). Commit `src/a.ts`, stage a copy `src/c.ts`, then
   delete or edit `a.ts` without staging: the commit exits 0 though it holds both copies. The
   same at push. Unstaged work in another file can also give a false finding. Proven by the
   reviewer; the coordinator confirmed in the code that `Scan::new` copies `ctx.root.join(file)`.
   - **Ruling: fix (root cause).** Fill the scratch from git objects: the index at commit, the
     pushed commit's tree at push and merge, the working tree only for `--all`.
2. **H2. The excuse list cannot hold an existing clone** (`src/adapters/jscpd.rs:165-175`). With
   both sides in the stage the finding goes at the smaller path, so `--all` reports `p/a.ts`; a
   later commit that touches only `p/b.ts` reports it at `p/b.ts`, which the excuse does not
   cover; excusing both makes `--all` report a stale excuse. No list passes both.
   - **Ruling: fix (root cause), and the coordinator's brief caused it.** T1 behaviour 2 ("one
     clone is one finding") was the coordinator's wording, not an owner decision, and it breaks
     the owner's decision that existing clones go through the excuse list. Change to one finding
     for each side that is in the stage (both sides at `--all`). Effect to tell the owner: the
     counts above roughly double (each clone is two lines at `--all`).
3. **H3. An unrelated file moves findings** (`scan.rs:48`). Inputs are named `{i}{ext}` with no
   padding and jscpd anchors pairs on the smallest name, so "10" sorts before "9": adding or
   removing any tracked file re-anchors the pairs, changes which file a finding names and its
   count, and breaks a fitting excuse. Proven by the reviewer; the format string is as described.
   - **Ruling: fix (root cause).** Fixed-width zero-padded names, so name order is path order,
     with a test that adds an unrelated file and expects the same findings.

#### Medium

4. **M1. A file over 1 MB is skipped silently** (jscpd's default `--max-size`; its help says
   "Default: 1mb"). A copy with one very long comment line passes. **Ruling: fix.** Pass
   `--max-size` explicitly, with a test.
5. **M2. Landing as delivered turns this repo's CI red and breaks an older house.** CI runs the
   built `house check --all`, which now exits 1 on the existing clones. An installed house 0.4.1
   refuses `"jscpd"` in `[tools]` (unknown tool) and `[paths] tests` (unknown key), exit 2.
   - **Ruling: the owner's decision; see "Open decisions" below.** The README must also say an
     older house refuses `jscpd` in `[tools]`, not only `tests`. **Fix (docs).**
   - Correction of something the coordinator told the owner: this checkout has **no** house
     pre-commit hook installed (`.git/hooks` holds only samples, no `core.hooksPath`), so "the
     pre-commit hook runs house 0.4.1" was wrong. The problem is real only for CI and for anyone
     running the installed house by hand.
6. **M3. The adapter interface's own doc is now untrue** (`src/adapter.rs:4-6`): it says an
   adapter never runs or reads anything. **Ruling: fix.** Correct the doc comments; moving the
   scan into the core has one caller today and is not earned.
7. **M4. A repo can bring its own jscpd.** A `node_modules/.bin/jscpd` stub that writes an empty
   report makes a copy pass; a pull request could commit one. The Node tools already trust that
   folder; the coordinator's brief extended it to every repo. **Ruling: the owner's decision; see
   below.** The coordinator recommends PATH only for jscpd (Homebrew), since it is not a Node
   project's own tool.

#### Low

8. **L1.** `parse` reads `out.stdout` as JSON when no scan exists: a test-only path in production
   code. **Ruling: fix.** A pure function over (report text, name map), tested directly.
9. **L2.** The `HOUSE_SCRIPTS_DIR` lookup is written in `jscpd.rs` and in `r3.rs`. **Ruling: fix
   (one definition).**
10. **L3.** When jscpd fails before writing a report, the reply drops jscpd's own error. **Ruling:
    fix.** Quote its first stderr line.
11. **L4.** Time spent in `prepare` is not counted in the tool's seconds. **Ruling: fix.**
12. **L5.** A run killed by a signal leaves the copy in the temp folder (mode 0700), and a later
    run reusing that process id cannot check. Reasoned, not run. **Ruling: fix.** A unique name;
    say in the README that a killed run can leave the copy.
13. **L6.** jscpd compares only within one format, so TypeScript copied into a `.js` file is not
    found; `--cross-formats js-ts` exists. **Ruling: deferred**; state the limit in the README.
14. **L7.** README: "R5 ✓" sits under "checked by 0.2.0"; the limits from H1 (once fixed, what is
    compared at each stage), M1 and L6 are missing; a Python starter shows `**/*.test.ts`.
    **Ruling: fix.**
15. **L8.** Four extension lists still exist (`files.rs`, `r3.rs`, `semgrep.rs`, `r3_count.py`).
    **Ruling: deferred**, pre-existing; this delivery added none.

Not findings (inherent to exact matching at 50 tokens and 8 lines): a copy put on one line, or
split into pieces under 8 lines, or with a name changed, is not found. An unstaged `.house.toml`
change can switch R5 off at commit, as it can any rule; at merge the base's rules judge.

Timing: jscpd's own part of `house check --all` here is 0.2 s. The run grew from about 70 s to
about 105 s in the test step, cause not found (three cargo runs shared the machine at the time).

Tests the reviewer found missing: removal of the scratch folder, cleanup when `prepare` fails,
an unknown input name in the report, a clone inside one file, working tree against index (H1),
excuses with R5 (H2, H3), a file over 1 MB (M1), and jscpd at the merge stage.

## Fix pass (not started)

From this file, test first, each test seen red: H1, H2, H3, M1, M3, L1, L2, L3, L4, L5, L7, C3,
and the README lines of M2, L6. Then re-review. The builder's Codex session
(dispatch `ctx_6403eb48e590`) still holds the context and can take it as a follow-up.

## The owner's answers (2026-11-29, 15:35), which close the open decisions below

The owner's goal, in their words: "my goal is to let housekeeper equip with typesript lane and R5
capabilities".

| Question | Answer | What it means for the work |
|---|---|---|
| Release plan | "One release with both" | Pull request #10 (`ts-house`: TypeScript in R9, protected TS settings, version 0.5.0) waits. After R5's fix pass and re-review, R5 is rebased onto it and one release carries both. |
| House's own copies | "Follow-up PR, then turn on" | The R5 pull request ships the adapter **without** `jscpd` in this repo's `[tools]`: that edit is taken back out of `.house.toml` in this branch. A second pull request removes the `src/` copies, then adds `jscpd` to `[tools]`. |
| House's own test paths | "Yes, name tests/" | `[paths] tests = ["tests/"]` goes into this repo's `.house.toml` in that second pull request, with `jscpd`. |
| Where jscpd comes from (M4) | "PATH only" | No lookup in `node_modules/.bin`. Fix pass F3. |

Still approved from earlier and kept in the R5 pull request: the two model ids in `[commit]
models`, and `jscpd` in the CI `brew install` line (the real-tool tests need it).

Also since the review: the machine restarted at about 15:20. The first builder's session and the
files in `/tmp` and the session scratchpad are gone (the builder's three reports, the reviewer's
test repos). The fix pass runs in a new Codex session, dispatch `ctx_290d5a7f9009`, task
`task_4ab10f343209` (F1: H2, H3, M1); F2 is H1; F3 is the lows, M3, M4, the README and taking
`jscpd` out of this repo's `[tools]`.

## Fix pass 1: outcome (2026-11-29, 15:30 to 18:46)

Built by Codex (gpt-6.2-sol, high) in three follow-ups of one session, each test seen red first.
The coordinator ran a clean build after each: fmt 0, clippy `-D warnings` 0, and

| Task | Dispatch | Findings | Tests passed / failed | `house check --all` |
|---|---|---|---|---|
| F1 | `ctx_290d5a7f9009` | H2, H3, M1 | 617 / 0 | exit 1, 114 R5 (each clone now shows at both sides) |
| F2 | `ctx_2a79edb53d9c` | H1 | 631 / 0 | exit 1, 114 R5 |
| F3 | `ctx_f2de4a651e74` | M3, M4, L1–L5, L7, C3, README, this repo's `[tools]` | 638 / 0 | exit 0, "nothing to fix" |

What changed, by finding:

- **H1.** At commit the scan reads the index, at push and merge the pushed commit's tree, both
  from git objects through one `git cat-file --batch`; `--all` still reads tracked working-tree
  files. The existing rule in `tests/stage_content.rs` (a stage file edited again in the working
  tree is cannot-check) was kept; the coordinator's brief had asked for a test that contradicted
  it and was corrected. Measured by the builder: preparing 2,000 files at commit takes 0.13 s
  (0.23 s before). Limit: git's stored bytes, so no LFS content.
- **H2.** One finding at each side of a clone that is in the stage, each naming the other. An
  existing pair is excused with one entry per file. For N copies jscpd reports pairs with the
  first path, so house reports 2(N−1) findings: N−1 at the first path, one at each other.
- **H3.** Scratch names are zero-padded to one width, so their order is git's path order.
- **M1.** `--max-size` is passed at its largest value; a copy in a file over 1 MB is found.
- **M4.** jscpd is taken from PATH only (the owner's answer).
- **L1.** The report is read by one pure function; `parse` no longer reads stdout. For this,
  `tests/exits.rs` leaves jscpd out of its four shared loops by name (the coordinator authorized
  it): the same four assertions are made for jscpd in `tests/jscpd_report.rs`, and
  `tests/exits.rs` gained `unprepared_jscpd_cannot_check_for_any_exit`.
- **L2–L5, M3, C3, L7:** as ruled. `house init` now shows `tests/` as the example in every starter.
- **This repo's settings:** `jscpd` is out of `[tools]` again; `git diff bc1d898 -- .house.toml`
  shows only the two model ids. The CI install line keeps `jscpd`.
- **Work list for the follow-up pull request:** with `jscpd` and `tests = ["tests/"]` set, house
  reports 20 R5 findings in `src/` (the same 10 clones, now shown at both sides). The list is in
  the builder's F3 report.

Seen once, not caused by this work as far as is known: the existing test
`swiftformat_lints_files_named_like_options` failed in one full run of the builder's and passed
alone and on rerun. It passed in each of the coordinator's runs.

Tests that existed on main and were changed, all by authorization: pinned starter lists gained
`jscpd` (`tests/init.rs`, `tests/core_runner.rs`); the known-keys example gained `tests`
(`tests/config_strict.rs`); a `mod` line (`tests/wire_excuses.rs`); the `tests/exits.rs` change
above.

## Review gate 2

Started 18:48: a work checker (Sonnet, detached worktree) and a code reviewer (Opus).

### Work checker (Sonnet): every claim proven, no defect found

| Claim | Verdict |
|---|---|
| fmt `--check` and clippy `-D warnings` exit 0 | PROVEN |
| `cargo test --offline --locked`: 638 passed, 0 failed, in two full runs; the swiftformat test passed both times | PROVEN |
| release build; `house check --all` exit 0, "nothing to fix" | PROVEN |
| `.house.toml` differs from bc1d898 only by the two model ids; `ci.yml` only by `jscpd` on the install line; Cargo files, Formula, excuses, CODEOWNERS and the version unchanged | PROVEN |
| scope: 32 paths, all in the allowed set | PROVEN |
| tests that existed on main: only the authorized changes; `tests/jscpd_report.rs` makes for jscpd each assertion the four `tests/exits.rs` loops make for the others | PROVEN WITH GAPS: read, not proven by breaking the code |
| behaviour with the release binary on throwaway repos, real jscpd 5.4.3 (below) | PROVEN |
| README statements | PROVEN WITH GAPS: push and merge not run by hand; LFS, a killed run and non-UTF-8 names not run |
| no secret in the 37 changed and new files (`gitleaks dir`) | PROVEN |

Behaviour the checker ran by hand, each with the expected exit:

- a staged copy of a committed file: one R5 line at the copy; both staged: one line at each side;
- H1: the original deleted or edited without staging: still found; the reverse (the staged code
  also in an unstaged edit elsewhere): no finding;
- H2: an existing pair excused with one entry per file (`symbol` = the other file): `--all`
  "nothing to fix, 2 excused"; a commit to one side "1 excused"; a new third copy exits 1;
- H3: three copies and ten other files: the `--all` lines are identical after an unrelated file
  that sorts first is added;
- M1: a copy in a file of 1,100,574 bytes is found;
- M4: a `node_modules/.bin/jscpd` stub, untracked and committed, is never run;
- a staged `.jscpd.json` that ignores everything changes nothing;
- `[paths] tests`: a staged test copy is not reported; `--all` reports only the production pair;
- jscpd off PATH: exit 2, "fix: brew install jscpd".

Checker's notes, with the coordinator's rulings:

- **C5. Folders named `house-jscpd-…` were in the temp dir from before the checker's run.**
  **Ruling: traced, not a leak of the adapter.** `house-jscpd-49004-0` holds only a file
  `sentinel` and was made at 18:34:19, the second the builder's red run of the leftover-folder
  test was logged (`f3-scratch-collision-red.log`). The `house-jscpd-empty-scratch-<pid>-<n>`
  folders are empty: they are the dedicated temp folders of the two cleanup tests, left behind
  like the suite's other `house-<name>-<pid>-<n>` test repos. Follow-up, low: the suite does not
  remove its own temp folders (pre-existing for every test).
- **C6. Two tests in `tests/tests_interrupt.rs` failed when the checker ran the suite under
  `nohup`**, and passed 5 times of 5 without it. **Ruling: no change;** the checker's own harness
  (a process ignoring SIGHUP) is the likely cause, not proven.

Not verified by the checker: push and merge by hand, languages other than TypeScript through
the real tool, non-UTF-8 names, a house run killed mid-scan, the CI workflow itself.

### Code reviewer (Opus)

**Verdict: accept after fixes.** H1, H3, M1, M4, M3, L1–L5, L7 and C3 are judged fixed at the
root (H1 re-run at commit and at push; M4 with a stub; H3 with 9→12→9 tracked files). H2 is
fixed for a pair, not for a group of three or more (N3). Two more routes past R5 were found (N1,
N2). The reviewer ran a copy of the release binary and the real jscpd on throwaway repos; no
cargo run. A trial rebase onto `origin/ts-house` (pull request #10) had no textual conflict.

The coordinator has not re-run N1–N3; each is a run on the binary by the reviewer, and each
matches the code as read (`measure: None`; one finding per reported pair; nothing touches
`jscpd:ignore`).

#### High

1. **N1. jscpd's own suppression comment gets a copy through.** Stage a copy wrapped in
   `/* jscpd:ignore-start */ … /* jscpd:ignore-end */` (or `//`, or Python `#`): the commit
   exits 0, with no R9 finding and no excuse.
   - **Ruling: fix (root cause).** House already writes every input into its scratch folder, so
     it neutralises the markers there, byte length and lines unchanged; the copy is then found
     like any other. Test and README line. An R9 rule that reports the marker itself is
     **deferred** to after the rebase onto pull request #10, which also edits `patterns/r9.yml`;
     with the marker made powerless it silences nothing.
2. **N2. An excused clone can grow.** Excuse a pair; then copy a second function directly after
   the first: jscpd reports one longer clone, still one finding naming the same file, so the
   commit says "nothing to fix, 1 excused".
   - **Ruling: fix (root cause).** Each R5 finding carries a measure (the clone's lines), an
     adoption entry records its `value`, and the existing rule that an excuse's value may not
     rise (`excuses::grew`) does the rest. README example to match.
3. **N3. Removing a copy can make the remaining ones impossible to excuse.** jscpd reports a
   group of N copies as pairs with the first path. Three copies b, c, d, all excused; delete b:
   `--all` then reports c↔d as new findings on files nobody touched, and the list may not grow
   to take them.
   - **Ruling: fix the class, not the instance.** This is the second repair of the same thing
     (H2 was the first), so the rule is restated as an invariant and tested as one: *the set of
     R5 findings is a function of the set of copies only; removing a copy or an unrelated file
     never creates a finding that was not there before.* House groups jscpd's pairs and reports
     each member against every other (N(N−1) findings for N copies). Removing a member then
     leaves only stale excuses, which may be deleted. The README says what a group costs in
     excuse entries.

#### Medium

4. **N4. jscpd's exit rule is not tested through `Jscpd::parse`.** The unprepared test fails
   whatever the exit, and `tests/jscpd_report.rs` calls the judgement itself; if `parse` stopped
   judging the exit, a jscpd killed after writing its report would pass and no test would fail.
   This is the hole the coordinator's `tests/exits.rs` authorization left.
   - **Ruling: fix.** The exit judgement moves into the pure function that `parse` calls
     (report, names, output), and the tests call that one function.
5. **P1 (existed before this delivery; every tool).** `src/run.rs` strips every `GIT_*`
   variable, `GIT_INDEX_FILE` included. With house as the pre-commit hook, `git commit -a` and
   `git commit <path>` use a temporary index that house then does not read: it checks
   `.git/index`, finds nothing staged, and replies "nothing to fix (0.0 s)" while the commit goes
   through. Proven by the reviewer on the binary.
   - **Ruling: not part of this delivery; the owner decides when.** It is the larger hole: it
     lets any finding of any tool through at the commit hook. Recommended as its own pull
     request before the release. See "Open decisions" at the end.

#### Low

6. **L1.** README: `.ts` into `.tsx` is not matched either; the excuse section does not explain
   groups. **Ruling: fix**, with N3's wording.
7. **L2.** `run_one` (`src/cli/stage.rs`) grew from 57 to 77 lines and `starter_config`
   (`src/init.rs`) from 59 to 66: over house's own 60-line rule, which clippy's default of 100
   does not enforce here. **Ruling: fix.** Split both.
8. **L3.** The `git cat-file --batch` child runs outside the hang guard and its stderr goes to
   the terminal. No way to hang it was found. **Ruling: deferred**; stated in the README limits.
9. **L4.** The `scratch` field and `command()`'s fallback folder are a test seam in production
   code. **Ruling: fix.**
10. **L5.** Two push tests assert only exit 0 and would pass if jscpd were skipped. **Ruling:
    fix.** Assert that jscpd ran.
11. **L6.** At `--all` the tracked list and first lines are computed twice. **Ruling: deferred.**
12. **L7 (existing class).** `scripts/` and `patterns/` are not owner-protected in this repo, so
    a pull request could empty `scripts/jscpd.json`'s rules for the next release. **Ruling: the
    owner's decision** (a protected-files change).
13. **L8 (existing, house-wide).** A file name holding a newline breaks "one line per finding".
    **Ruling: deferred**, not this delivery.

Tests the reviewer found missing: intent-to-add files, the `jscpd:ignore` markers, groups of
three or more against the excuse list, excuse growth, a symlink planted at the scratch name.

## Fix pass 2 (started 2026-11-29, 19:00)

F4: N3 and N2 (finding identity and size). F5: N1, N4, L1, L2, L4, L5, the missing tests, README.
Then a third gate.

### Fix pass 2: outcome (19:00 to 19:42)

Same Codex session, two follow-ups, each test seen red first. The coordinator's clean build after
each: fmt 0, clippy 0, `house check --all` exit 0, and 645 / 0 tests after F4 (dispatch
`ctx_77f7858dedca`), 652 / 0 after F5 (dispatch `ctx_905e05cbffe6`).

- **N3.** House joins jscpd's pairs into groups through identical reported spans (format, file,
  start and end line and position) and reports every member against every other: N(N−1)
  findings for N copies in the stage. Tested for groups of three and five: deleting or fixing
  any member, the first path included, leaves only stale excuses.
  - **Limit the builder measured and stated:** when jscpd reports one piece of code with
    different boundaries in different pairs (a function among different surrounding code, a
    partial copy beside full ones), the spans are not identical and house keeps them as separate
    pairs. Removing a copy can then make jscpd report a pair it did not report before, which is
    a new finding. jscpd's report does not hold enough to prove the missing matches, and joining
    by file name or line overlap would claim matches that are not there. **Coordinator's ruling:
    accepted as a documented limit**, for the third gate to judge; the alternative is house
    detecting copies itself, which it does not do by design. The user's way out is to fix the
    remaining copy.
- **N2.** Each finding carries its own side's line count as its measure; an R5 excuse with a
  `value` no longer covers a bigger clone. An excuse without a `value` is unbounded, as for every
  measured rule (R3). The excuse code was not changed. Whether an R5 excuse must carry a `value`
  is left to the owner (below).
- **N1.** jscpd 5.4.3 honours only the exact pair `jscpd:ignore-start` … `jscpd:ignore-end`, in
  any comment style and inside strings (probed with the real tool; other spellings and the CPD
  forms did nothing). House rewrites the marker's prefix in its scratch copy, same length and
  lines. Wrapped copies in TypeScript, Python and shell are found at commit and at `--all`.
- **N4.** `parse` hands the report, the name map and the output to one pure function that also
  judges the exit; the tests call that function. With the judgement removed a test now fails.
- **L1, L2, L4, L5** and the missing tests (intent-to-add, a symlink at the scratch name): done.
- **Cost:** 200 identical files, one staged: a commit check takes 0.25 s (median), 0.58 s at most.

## Review gate 3 (started 19:43)

### Work checker (Sonnet): every claim proven, no defect found

| Claim | Verdict |
|---|---|
| fmt `--check` and clippy `-D warnings` exit 0 | PROVEN |
| `cargo test --offline --locked`: 652 passed, 0 failed | PROVEN |
| release build; `house check --all` exit 0 | PROVEN |
| protected files differ from bc1d898 only by the two model ids and `jscpd` on the CI install line; Cargo files, Formula, excuses, CODEOWNERS, `patterns/` and the version unchanged | PROVEN |
| tests that existed on main: only the authorized changes | PROVEN |
| no function in the jscpd adapter, `run_one`, `run_commands`, `starter_config` or `starter_tools` is over 60 lines (longest 51) | PROVEN |
| no secret in the 41 changed and new files (`gitleaks dir`) | PROVEN |
| behaviour by hand (below) | PROVEN |
| README statements | PROVEN WITH GAPS: LFS, the git child's time limit, a killed run, the overlapping-span limit and non-UTF-8 names not run; none found false |

Behaviour the checker ran by hand with the release binary and the real jscpd:

- **Groups:** three identical files give 6 findings, each file naming each other. All six excused
  (`value = 10`): `--all` "nothing to fix, 6 excused". Delete the first, or the last: only stale
  excuses for the removed file (4), no R5 finding; after removing them, exit 0.
- **Growth:** an excused 10-line clone grown to 22 lines is a finding (exit 1). The same without
  `value` is "1 excused": unbounded, as the README says.
- **Markers:** a copy wrapped in `/* jscpd:ignore-start */`, in `//`, and in Python `#` is found,
  at the real file's lines, and the file on disk is unchanged. Control: the raw jscpd on the
  same files finds 0 clones.
- **Push, by hand** (the first run outside the suite): a pushed copy is reported; with the
  original deleted in the working tree afterwards it is still reported; with the pushed file
  itself deleted, "cannot check" by the existing rule.
- **Merge with `--config-from`:** the R5 line is present beside the expected commit-message
  findings of the throwaway commits.

Checker's note, with the coordinator's ruling:

- **C7. One folder in the temp dir, `house-occupied-scratch-sentinel-34418-2`, holds `input/` and
  `report/` beside its `sentinel`**, which the F5 report says cannot happen. **Ruling: traced,
  not the current code.** It was written at 19:31:59–19:32:00, the second of the builder's red
  run for the symlink test (`f5-scratch-symlink-red.log`, where the defect was put in on purpose).
  The seven later folders of the same test, from the green run and from the coordinator's and
  the checker's full runs, hold only `sentinel`.

Not verified by the checker: a symlink planted by hand, the 200-file timing, the red runs in the
builder's logs, LFS, non-UTF-8 names.

### Code reviewer (Opus)

**Verdict: accept after fixes. One finding blocks.** The reviewer was asked to sort findings into
BLOCKS, FOLLOW-UP and NIT. N1, N4, L2, L4, L5 and the missing tests are judged fixed at the root;
security of the scratch and the git child: no issue found; no new route past R5 was found
(CRLF, BOM, re-indentation, inserted comments, NUL bytes, glob tricks on `[paths] tests`, a
shebang against the extension were all caught); nothing changed for the other 15 adapters.

#### Blocks

1. **B1. The group fix holds only for identical spans, and ordinary code does not give identical
   spans** (`src/adapters/jscpd/groups.rs`). One 13-line helper pasted into three files with
   different imports and neighbours: in 7 of 7 realistic sets jscpd reported different spans in
   the shared file and only some of the pairs. With copies a, b, c: `--all` gives 4 findings (a↔c
   is never reported); all 4 excused; then delete or fix b, which is what R5 asks for: `--all`
   exits 1 with a↔c on files nobody touched, and that pair can never be excused. Proven by the
   reviewer on the binary.
   - **The coordinator's ruling in fix pass 2 was wrong.** It accepted this as a documented limit
     and called the shape an edge case. It is the usual case for three or more copies. This is
     the third repair of the same thing (H2, N3, B1): the model, a finding as a *pair* of
     occurrences, is what is wrong, because jscpd's pairs are not a stable description of a
     group.
   - **Ruling: fix by changing the model, not by a better grouping.** A finding is a *region of
     one file that is duplicated elsewhere*: for each file in the stage, the spans jscpd reported
     in that file are merged where they overlap or touch, and each merged region is one finding,
     measured in lines, with the other files named in its text for information only. An excuse
     is (R5, file, `value`, `count`), with no other file as its identity. The reviewer measured
     this on 9 realistic sets and 37 removals: no remaining file's region count or line count
     rose. It claims no match jscpd did not report, makes N copies N findings instead of N(N−1),
     and makes adoption one entry per file. The excuse code is unchanged.
   - What the fix pass must still prove, because the reviewer's sets do not cover it: the shape
     where two of the files share more than the third (does removing the third make a remaining
     region longer), and partial copies.

#### Follow-up (none blocks; each is stated in the README until done)

2. **F1.** An excused clone can still grow in tokens on the same lines (the measure is lines).
   Needs deliberate packing that a formatter undoes. **Ruling: deferred;** README limit.
3. **F2.** A new copy can take an old excuse's place when the old one is removed in the same
   file and the new one is no bigger. **Ruling: deferred;** README limit. With regions this
   stays true: the excuse covers a count and a size in a file, not a named clone.
4. **F3.** N(N−1) findings are built before the stage filter: 1,000 copies at `--all` gave
   999,000 lines and 1.4 GB. **Ruling: removed by B1's fix** (N findings); the fix pass measures
   1,000 and 2,000 copies again.
5. **F4.** The README's group and excuse section is wrong for the common case. **Ruling: fix,**
   rewritten with B1.
6. **F5.** The group tests use only whole identical files. **Ruling: fix.** The realistic shapes
   become tests.
7. **F6.** Adoption by hand does not scale, and house has no generator for excuse entries.
   **Ruling: partly removed by B1** (one entry per file); a generator is the owner's decision.

#### Nit

8. **N-a.** The marker rewrite's "unused spelling" check misses `AAAAA :ignore-start;` (a space
   before the colon), which can give a contrived false pair. **Ruling: fix.**
9. **N-b (existing).** An excuse `symbol` that is a path also matches a longer path ending in
   it. **Ruling: moot for R5 after B1** (no symbol); the general case is deferred.
10. **N-c.** Extensions are matched case-sensitively (`b.TS` is not scanned). **Ruling: README.**
11. **N-d.** Two exit cases untested (exit 0 with a non-empty report; a signal with a full
    report). **Ruling: fix.**
12. **N-e.** Slips in this record (a heading twice, a list numbered out of order). **Ruling:
    fixed** by the coordinator in this edit.

## Fix pass 3 (started 2026-11-29, 20:00)

F6: B1 (regions), with F3–F5, N-a, N-c, N-d and the README. Then a fourth gate, on B1 only
plus anything F6 touched.

**20:20, the region model failed its own probe before any code was written.** The builder probed
eight shapes with the real jscpd first, as briefed, and stopped: two identical files holding two
helpers with the same three lines between them, and a third file with the same helpers and
different lines between. With all three, each identical file is one region of 31 lines. Remove
one identical file and the other's region splits in two (lines 1–13 and 17–31): the count rises
from 1 to 2 on an untouched file, so `count = 1` no longer fits.

**Ruling: one level up. A finding is a file that holds duplicated code.** One R5 finding per file
in the stage; its measure is the number of distinct lines of that file covered by any span jscpd
reported; an excuse is (R5, file, `value`). In the split case the total goes 31 → 28. In all
eight probed shapes no remaining file's total rose after any single removal. The builder was
told to extend the probe (the reviewer's sets, removal of two files at once, and at least three
sets built to make a survivor's total grow by a span reaching a line further than before) and to
stop again if the total can be made to rise: that would be the limit of what jscpd's report can
support, and the owner would decide.

### Fix pass 3: outcome (20:00 to 20:27)

Same Codex session (dispatch `ctx_6732af4cf4cb`). The coordinator's clean build: fmt 0, clippy 0,
659 tests passed, 0 failed, `house check --all` exit 0; the protected files still differ from
bc1d898 only by the two model ids and `jscpd` on the CI install line; the excuse code is
unchanged.

- **B1.** One R5 finding per file in the stage, at its first duplicated line, measured as the
  number of distinct lines covered by any span jscpd reported in that file (`report.rs`; the
  pair grouping is gone). The text gives the number, the first three ranges and up to three
  places the code also is. An excuse is (R5, file, `value`).
- **Evidence for the invariant** (the builder's probe with the real jscpd, before building): 27
  shapes, 95 removals of one or two files, including the shape that broke the region model, the
  gate-3 reviewer's sets and three sets built to make a survivor's total grow: no remaining
  file's total rose. The builder states this is evidence for the measured cases, not a proof for
  every jscpd report; more than two removals at once and other jscpd versions were not tried.
- **Cost:** 2,000 identical files at `--all`: 2,000 findings in 0.63 s (builder's measure).
- **N-a, N-d:** fixed. README rewritten for the model.

## Review gate 4 (started 20:28)

A work checker (Sonnet) and a code reviewer (Opus), the reviewer asked first of all to attack
the invariant with new shapes.

### Work checker (Sonnet): every claim proven but one, which the machine's load prevented

| Claim | Verdict |
|---|---|
| fmt `--check` and clippy `-D warnings` exit 0 | PROVEN |
| `cargo test --offline --locked`: 659 passed, 0 failed | PROVEN |
| release build exit 0 | PROVEN |
| `house check --all` exit 0 | **NOT PROVEN by the checker** (see C8); exit 0 in the coordinator's run at 20:27 |
| protected files, Cargo files, Formula, `patterns/`, the excuse code and the version | PROVEN: only the two approved lines differ |
| tests that existed on main: only the authorized changes | PROVEN |
| behaviour by hand (below) | PROVEN |
| no function in the jscpd files over 60 lines (longest 28) | PROVEN |
| README: no text of the earlier models left; no false statement found | PROVEN WITH GAPS: LFS, the git child's time limit, a killed run, non-UTF-8 names not run |
| no secret in the 43 changed and new files | PROVEN |

Behaviour the checker ran by hand with its own release binary and the real jscpd:

- **The gate-3 blocker:** a 13-line helper in three files with different imports and neighbours:
  3 findings, one per file, each 18 lines (the helper and a few shared neighbouring lines).
  Excused, one entry per file: "nothing to fix, 3 excused". Then, each in a fresh copy: delete
  a, delete b, delete c, rewrite b without the helper: every time only the removed file's entry
  is stale, no R5 finding, and the survivors stay at 18.
- **The shape that broke the region model:** totals 29, 29, 27; after deleting one identical
  file the other goes 29 → 27 and stays excused.
- **Growth:** a second function copied into an excused file: 33 against an excuse of 18, exit 1.
- **Five identical files**, first or last removed: only that file's entry is stale.
- **An unrelated file added:** still "3 excused".
- **Earlier fixes still hold:** ignore markers, a staged `.jscpd.json`, a `node_modules` stub (not
  run), the original deleted without staging, a 1.1 MB line, `[paths] tests`, jscpd off PATH.
- **Scale:** 1,000 identical files at `--all`: 1,000 lines, 1.2 s, 56 MB, on a loaded machine.

Checker's note, with the coordinator's ruling:

- **C8. `house check --all` exited 1 three times of three for the checker**, each time because
  this repo's own test step failed on `suggestions_over_15000_distinct_rules_and_places_take_well_under_2_s`
  (`tests/review_input.rs`), a test with a 2-second limit, at a load average of 44 to 100 (the
  reviewer's experiments and other agents on the machine). Alone it took 3.1 to 3.8 s. The
  delivery touches neither that test nor the code it times. One of the three runs also had a
  Semgrep timeout. **Ruling: not caused by this delivery; the coordinator re-runs `--all` on a
  quiet machine before any commit.** Follow-up, existing: a test with a wall-clock limit fails
  under load, which is what R8 (deterministic tests) is about.

Not verified by the checker: the builder's 27-shape table (it ran its own shapes), two-file
removals, 2,000 files, push and merge by hand in this gate (run in gate 3), `house init` by hand.

### Code reviewer (Opus)

**Verdict: accept after fixes, with one blocker that no patch removes.** F6's code is judged
correct (the union, the order, the stage rules, the exit judgement, the marker rewrite; N-a and
N-d fixed; no leftover of the earlier models; 2,000 files at `--all` in 1.0 s and 70 MB). What
fails is the invariant itself.

#### Blocks

1. **B1 (gate 4). The invariant is false for jscpd 5.4.3: removing, fixing or renaming a file
   can raise an untouched file's total, or create a finding where there was none.**
   - **Cause (measured by the reviewer):** jscpd matches a piece of code against the first file
     in path order that holds it. When that pair is too short or ends early, the pair with the
     *other* copy is never reported. Remove or rename the first file and the hidden pair
     appears. Its 8-line check looks at one side only and its spans spill onto blank lines and
     the next token, so a copy near 8 lines is found or not depending on path order: in 14 of 96
     two-file cases, swapping the order of the files changed the result.
   - **On this repo's own code** (149 `.rs` files): 14 of 159 single-file deletions or renames
     raised another, untouched file. Deleting `tests/config_from.rs` takes
     `tests/merge_support/mod.rs` from 9 to 21 lines: a copy of `tests/push.rs` that was there
     all along and never reported. In `src/` alone (what the follow-up pull request adopts): 55
     removals, 0 rises.
   - **Ordinary shape, on the binary:** a.ts and o.ts share a 10-line helper, both excused; c.ts
     holds 7 of its lines and is never reported while a.ts exists. Delete or fix a.ts: the
     commit passes; `--all` then reports c.ts, which cannot be excused (the list may not grow).
   - **A pure rename, on the binary:** `git mv p/b.ts p/d.ts` with no content change is blocked
     at commit by a finding that did not exist before.
   - **Random sets:** 80 sets, 1,362 changes: 33 rises on removal, 5 on rename, mostly +1 to +10
     lines. Adding an unrelated file never raised anything.
   - **What a user meets:** the revealed copy is a real copy. At `house check --all` an untouched
     file fails; the next commit that touches that file is blocked; the only way out is to fix
     that copy too. The commit, push and merge stages do not report it unless the file is in
     the stage, so a runner that uses `--stage merge` is not affected; a CI that runs `--all`
     (this repo's) is.
   - **Mitigation the reviewer measured:** one jscpd run per file with that file named first.
     All the real-code rises disappear; 5 of about 800 random checks still rise. Cost: one run
     per file, about 20 s for this repo at `--all`.
   - **Ruling: none. The coordinator said before this gate that a fourth break goes to the
     owner, not to a fourth patch.** See "Open decisions (current)", item 0.

#### Follow-up

2. **F-a.** README: state B1's limit; the swap's later cost to the file a copy came from; that
   the total includes jscpd's boundary lines (a 13-line helper counts as 16 to 18), so `value` is
   copied from the finding, not counted; "N files give N findings" holds only for copies jscpd
   reports.
3. **F-b (existing excuse code).** An excuse whose value was exceeded is reported as "stale".
4. **F-c (existing, house-wide).** `git mv` of an excused file loses its excuse: entries are
   keyed by path.

#### Nit

5. `measure.limit` is 8 but a value below 8 was seen (a 7-line side); nested brackets in the
   text "(41–56 (+7 more))"; "(+N more)" counts places, not files.

Not checked by the reviewer: languages other than TypeScript and Rust, the per-file-run
mitigation at scale, other jscpd versions, whether another detector reports whole groups.

**State at 21:08: stopped for the owner.** The tree holds F6 (659 tests passing in the
coordinator's and the checker's runs; `house check --all` exit 0 in the coordinator's run, not
reproduced by the checker under load, C8). Nothing is committed.

## The owner's answers (2026-11-29, 21:10)

| Question | Answer | What it means |
|---|---|---|
| What R5 does about copies jscpd hides (gate 4, B1) | "Ship with the limit stated" | R5 ships as built in F6. No further change to what a finding is. The README states the limit plainly: a clean-up or a rename can reveal a copy jscpd was not reporting, on a file the change did not touch; it is a real copy; it shows at `house check --all` and when that file is next changed; it is fixed, not excused. |
| Release | "Keep one release" | Pull request #10 keeps waiting; R5 is rebased onto it and both ship together. |

So gate 4's B1 is closed by the owner's decision, as a stated limit. Left to do: F7 (the README
items F-a and the text nits), a check of F7, the rebase onto pull request #10, the commits.

## F7: the limit stated (21:27 to 21:41)

Same Codex session (dispatch `ctx_fdd08ceec016`). README: the path-order limit with a worked
example the builder first reproduced with the real jscpd and the release binary (deleting one
excused copy reveals a 7-line paste in an untouched file, reported as 9 lines, which then cannot
be excused; a rename with no content change is reported at commit); copy `value` from the
finding; the swap and its later cost; an excuse is keyed by path; jscpd's 8-line threshold
applies to one side of a pair. Finding text: "+N more ranges", "+N more locations", no bracket
inside a bracket. A test pins that a 7-line side is still a finding. What a finding is did not
change.

The coordinator's clean build, on a quiet machine (load 5 to 9): fmt 0, clippy 0, 662 tests
passed, 0 failed, `house check --all` exit 0 "nothing to fix (88.8 s)". This closes C8. The
protected files still differ from bc1d898 only by the two approved lines.

A check of F7 was started at 21:43: a checker (Sonnet) proving the README's statements with the
release binary, and a reviewer (Opus) reading the README and the three wording fixes.

### Check of F7: accept

**Reviewer (Opus): accept, nothing blocks.** The limit is stated truthfully and before the
adoption steps; the three wording fixes are correct and tested; the finding text plays no part
in excuse matching for the documented entry form; no scope creep.

**Checker (Sonnet):** every README statement it ran with the release binary held (the limit,
the rename, `value` equals `measure.value`, the example entry pasted as written, growth with
and without `value`, `git mv` losing the excuse, a 7-line side, the "+N more" wording, a planted
`node_modules/.bin/jscpd` and `.jscpd.json` ignored, `[paths] tests`). No sentence describes an
earlier design.

Findings, all FOLLOW-UP or NIT, with the coordinator's rulings. All go to F8, a README task:

1. **The worked example cannot be rebuilt from the README's words** (checker): following the
   text gave no finding; with the builder's exact files it reproduced. **Ruling: fix.** Say what
   it depends on, or give the files.
2. **"Cannot be excused" is only implied**, and raising a `value` is growth too. **Ruling: fix.**
3. **An excused file can also go over its `value` this way** (gate 4's real case was 9 → 21 on a
   file already reported). **Ruling: fix.**
4. **The 8-line sentence overstates:** jscpd counts lines on one of the two copies, so a copy
   squeezed onto a few lines can be missed even when the other copy is long (the reviewer's
   probe: a 10-line function against the same tokens on one line, nothing reported in either
   order). **Ruling: fix.**
5. **The R5 text is a pile of caveats inside the JavaScript tool list**, where a Rust or Python
   adopter will not find it. **Ruling: fix.** Its own heading, in the reviewer's outline: what a
   finding is; turning it on; adopting an existing repo; what it does not catch; when a change
   reveals a copy; swapping copies in an excused file; how it runs. One line in "Known limits".
6. Nits, **fix**: how often the limit was seen (14 of 159 on this repo, 0 of 55 in `src/`); the
   stale entry in the example; a CI that runs `--all` fails on the clean-up, a runner on
   `--stage merge` does not; "guard" undefined; "House" capitalised; the TOML example and the
   worked example use different file names; singular "+1 more range" untested; the two "+N more"
   shapes differ; a comment on the 7-line test saying it pins jscpd 5.4.3's one-sided check.
7. **Not verified by anyone:** that Homebrew's jscpd is 5.4.3 at CI time; CI installs it
   unpinned and the tests pin 5.4.3's exact spans. **Ruling: for the owner's attention at the
   first CI run;** if a newer jscpd reports differently the real-tool tests go red there.

## F8: the README's R5 section (21:45 to 22:03), and its check

Same Codex session (dispatch `ctx_6dae971fb77c`). R5 has its own README section, "R5 Not copied",
under "Start a repo": what a finding is; turning it on; adopting an existing repo; what it does
not catch; when a change reveals a copy; swapping copies in an excused file; how it runs. The
limit is said outright ("The revealed copy cannot be excused"), with the review's numbers and a
fold-out example that holds the full files. Finding text: the two "+N more" shapes read alike;
a test for the singular; a comment on the 7-line test. No behaviour change.

The coordinator's clean build: fmt 0, clippy 0, 663 tests passed, 0 failed, `house check --all`
exit 0; protected files unchanged beyond the two approved lines.

**Checker (Sonnet), with the release binary and the real jscpd:** the fold-out example
reproduces from the README text alone, every reply matching word for word; the excuse entries
pasted as written are accepted; a copy squeezed onto one line is missed and found again on ten
lines, as stated; 37 statements of the earlier text survive the move; pointers from the
JavaScript tool list and from "Known limits" are there; no leftover of an earlier design.
Its findings, both **fixed in F9** (README only, dispatch `ctx_f2899db15705`): the example no
longer said that the commit which deletes the file passes (true, checked by hand: commit stage
exit 0, `--all` exit 1); step 1 gave no exit code.

Not checked by anyone in this round: push and merge for the worked example; the 14-of-159
measurement was not repeated after gate 4.

## F9 and the commits (22:07 to 22:40)

F9 (dispatch `ctx_f2899db15705`), README only: the example says the commit that deletes the file
passes and gives step 1's exit code; two reasons restored in "How it runs".

**Found while committing (P2, existed before this delivery).** `house check --stage commit` run
with the installed house 0.4.1 fails this repo's own test step. The Homebrew wrapper sets
`HOUSE_SCRIPTS_DIR` and `HOUSE_PATTERNS_DIR` to the installed version's folders, house hands its
whole environment to the `[tests]` commands, and the tests' house then looks for
`scripts/jscpd.json` in the 0.4.1 folder, where it is not ("jscpd's JSON report could not be
read … Using config from /opt/homebrew/Cellar/house/0.4.1/share/house/scripts/jscpd.json";
first failing test `r5_test_paths_come_from_the_revision_not_the_pushed_house_toml`). It bites
any change that adds or edits a script or a pattern, only in this repo, only when the installed
house is older than the tree. With the branch's own build, as this repo's CI runs it
(`./target/release/house`), the same check exits 0. **The three commits were checked with the
branch's own release build**, and each message with `house commit-msg`. Not fixed here: the
cause is in the test step (`src/tests_step.rs` passing those two variables on), which this
delivery does not touch. See open decision 5.

## Open decisions for the owner (current)

1. **P1:** fix the commit hook's blind spot for `git commit -a` in its own pull request before
   the release (recommended), or after.
2. **L7:** protect `scripts/**` and `patterns/**` in this repo.
3. **R5 excuses without a `value`:** leave them unbounded like R3's (as built), or make house
   refuse an R5 excuse that records no size (a change to the excuse rules).
4. **A generator for excuse entries** (`house` writing the adoption list from its own findings):
   wanted or not. Adoption is by hand today.
5. **P2:** stop house handing `HOUSE_SCRIPTS_DIR` and `HOUSE_PATTERNS_DIR` to a repo's test
   commands, so an installed house can check this repo when the tree's scripts or patterns are
   newer (its own pull request, recommended before the release, with P1).

## Open decisions for the owner (as they stood at 14:15; answered above)

1. `[paths] tests = ["tests/"]` in this repo's `.house.toml` (58 findings without it, 10 with).
2. House's own copies in `src/`: fix them in this branch, or excuse them (56 days at most).
   After H2's fix each is two findings.
3. Sequencing (M2): this branch cannot land with `jscpd` in this repo's `[tools]` until its own
   clones are fixed or excused, and an installed house older than the release refuses the file.
   Options: land the adapter first and add `jscpd` to `[tools]` after the release; or fix the
   clones in this branch and set `[house] minimum`.
4. M4: whether jscpd may come from a repo's `node_modules/.bin` at all.
5. The model ids and the CI install line are approved and made; they go in their own commits
   with an `Owner-approved:` line. Nothing has been committed.

