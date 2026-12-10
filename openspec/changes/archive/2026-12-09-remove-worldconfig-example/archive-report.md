# Archive — 2026-12-09

Issue #158, released in 0.14.0 (PR #160). The 1 requirement of the delta
("World configuration holds only data the framework reads", 2 scenarios) was
appended to `openspec/specs/generator/spec.md`, whose `## Purpose` now names
the `WorldConfig` fields the generator reads. No existing requirement was
modified or removed. `README.md` and `CHANGELOG.md` already described the
change when it was released; this archive changes no code and no public
document.

Never verified, from `verify-report.md`:

- Clippy, the MSRV lane and `--all-features` were left to CI locally; they
  passed in the CI of PR #160 and of the release.
- Downstream games: one that reads `config.example` stops compiling, as the
  changelog states.
