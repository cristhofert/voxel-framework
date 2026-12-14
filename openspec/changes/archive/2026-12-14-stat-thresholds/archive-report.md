# Archive — 2026-12-14

Issue #198, released in 0.15.0 (PR #212).

Delta specs applied to `openspec/specs/`:

- `player/spec.md`: 1 requirement.
- `stats/spec.md` (new capability): 3 requirements.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- Nothing is drawn by this change, so no screenshot was taken.
- The downstream game that asked for it was not run against this branch.
- `StatChanged` still has no owner entity; a game with several stat sets
  reads the message right after its own writer (documented in the design).
