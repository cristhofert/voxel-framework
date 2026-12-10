# Archive — 2026-12-09

Issue #161, released in 0.14.0 (PR #162). The 1 requirement of the delta
("Render distance shown as saved", 2 scenarios) was appended to
`openspec/specs/ui/spec.md`. No existing requirement was modified or removed.
`README.md` and `CHANGELOG.md` already described the change when it was
released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- A start with a saved odd count (for example 9) in a window; the label uses
  the helper covered by the tests.
- `minetest`, whose configured load distance is 150 as well.
- Clippy, the MSRV lane and `--all-features` were left to CI locally; they
  passed in the CI of PR #162 and of the release.
