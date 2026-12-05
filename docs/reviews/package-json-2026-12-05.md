# Review: package.json judged by what changed (496319b), 2026-12-05

The owner's ask (2026-12-05, "How to keep it deterministic and not rely on human?", then "go
on package.json"): dependency bumps pass with no line, while a change that could turn a check
off still needs one.

## Code review (Opus) of 496319b

The first design guarded four tool names (eslint, prettier, typescript, typescript-eslint)
against non-registry sources, plus overrides that named them.

- **High: local paths passed.** `".evil"` and `"evil.tgz"` are a folder and a tarball to npm.
  Reproduced: npm installed the fake as `node_modules/.bin/eslint`. **Fixed:** sources are read
  as npm reads them. A leading `.` or `~/`, or a tarball name, is local.
- **High: a workspace takeover.** A nested package renamed `eslint`, plus root `workspaces`,
  replaced the tool while every range stayed a registry one. Reproduced. **Fixed:** `name` and
  `workspaces` are guarded in any package.json.
- **High: what the tools load was unguarded.** Examples: `@eslint/js` from `file:`, an override
  of `espree`, pnpm `patchedDependencies`. Reproduced. **Fixed at the root:** every dependency
  and override from outside the registry is guarded, whatever its name, along with pnpm's
  `patchedDependencies` and `packageExtensions`. The four-name list is gone.
- **Medium: the lockfile and `.npmrc` decide what a registry version resolves to.** This was
  true before the change too. **Ruling: stated in the README as not judged; for the owner.**
  Protecting the lockfile would put every Dependabot bump back behind the line.
- **Medium: README.** **Fixed** with the new list, plus the plain point that an approval line
  is a tripwire. An agent can write it itself, so the owner's GitHub review stays the guard.
- **Low: a resolved package.json conflict in a merge commit always needs the line.** The
  merged-parents tree holds conflict markers. **Ruling: leave.** It fails closed.
- **Low: root and merge commits are untested; a HEAD that exists but can't be read hides a
  delete.** **Ruling: leave**, named here.

Fix pass, test-first: the bypasses were added as cases (`.evil`, `evil.tgz`, `~/evil`,
`@eslint/js` from `file:`, an `espree` override, `name`, `workspaces`, `patchedDependencies`,
`packageExtensions`). They were red, then green. Registry forms stay free: `latest`, a
prerelease range, and an override pinning a registry version.
