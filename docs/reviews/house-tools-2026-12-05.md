# Review: `house tools`, 2026-12-05

The owner's ask (2026-12-05): "housekeeper need to have option to only install the tools for
the project it uses e.g. typescript. If not using python, no need to install tools for python",
then "house tools add". Agreed design: list the tools this repo needs, installed or missing,
with one `brew install` line; install nothing (Homebrew here belongs to the admin account).

## Work check (Sonnet)

Verified by running on Python-only, Swift-only, TypeScript, mixed and README-only repos, and a
repo whose commit and push lists differ: scoping is right, and the missing set matches the
"cannot check" set of `house check --all` with the same PATH.

- **Medium: the combined line broke on swift-format.** Its fix, `brew install xcode
  (xcode-select --install)`, was folded in as a formula. **Fixed:** only a single formula name
  joins the combined line. Test: `a_fix_that_is_not_one_formula_stays_on_its_own_line`. The
  test PATH no longer includes `/usr/bin`, whose `swift` and `python3` hid the case.
- **Low: README paragraph garbled and glued to the next.** **Fixed**, and it now states that
  the commit and push lists are joined and that tracked files are counted.
- **Low: the error line goes to stdout.** **Ruling: leave**, as `house init` does.
- **Low: a Python-only repo is told it needs python (r3) and jscpd.** That is what a check runs.
  **No change.**

## Code review (Opus)

- **Medium: `house tools` and `check --all` read different file lists.** A tracked link or a
  deleted file made a tool "needed" that the check never runs. Reproduced. **Fixed at the
  root:** one function, `files::whole_repo`, used by both. Test:
  `a_tracked_link_or_a_deleted_file_needs_no_tool_as_check_all_skips_them`.
- **Medium: after `house init` in a tsconfig-only repo, init's tools were "not needed".**
  Init counts a tsconfig as a TypeScript repo; `house tools` did not. Reproduced. **Fixed at
  the root:** one rule, `init::has_files_for`, used by init's starter list and `house tools`.
  Test: `after_init_in_a_repo_with_only_a_tsconfig_its_tools_are_needed`.
- **Low: an empty PATH entry.** The system reads it as the current folder, the repo root a
  check runs from. **Fixed** to match. Test:
  `an_empty_path_entry_is_the_repo_folder_as_the_system_reads_it`.
- **Low: Apple's `/usr/bin/swift` and `/usr/bin/python3` exist without the developer tools,
  and `cargo` may lack clippy.** `house tools` says installed; the check then fails. **Ruling:
  stated in the README** (it does not try the program).
- **Low: a non-executable file on PATH** is called missing, where a check says "could not
  start". **Ruling: leave**; the install line still leads to a working tool.
- **Low: swift-format's own fix text is not a runnable command.** Older adapter text, outside
  this change. **For later.**
- **Low: no test for `[paths] exclude`.** Covered now through `files::whole_repo`, which
  `check --all`'s exclude tests already pin.

## Re-review (Opus) of the fix pass

No High or Medium. Verified by running: `house init` output is byte for byte the same as
origin/main's in TS, tsconfig-only, JS + package.json, Python, SwiftFormat and README-only
repos, and `house check --all` output is the same with links, a deleted file and an exclude.

- **Low: jscpd named by hand in a tsconfig-only repo is "not needed"**, but the first `.ts`
  commit needs it. `init::has_files_for`'s list matches init's starter list, which leaves
  jscpd out. **Ruling: leave**; adding it would change what `house init` writes.
- **Low: an empty PATH entry agrees with a check only when run from the repo root.** **Fixed:**
  the comment now says so; hooks run from the root.
- **Low: init reads raw tracked files, `house tools` reads `whole_repo`.** A tracked
  tsconfig.json that is a link or deleted makes init list the node tools. Older than this
  change. **Ruling: leave**, named here.

## Proof

`cargo test --no-fail-fast`: 690 passed, 0 failed (the last two full runs); `house check
--all`: nothing to fix; fmt and clippy `-D warnings` clean.

## Seen in passing, not this change

`dash_names::swiftformat_lints_files_named_like_options` failed in 2 of 6 full runs (line 81,
the findings list) and passed every time on its own. The cause is not found. For the owner as
a separate task; Phase B's flaky-test count is meant for exactly this.
