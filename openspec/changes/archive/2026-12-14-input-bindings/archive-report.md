# Archive — 2026-12-14

Issue #181, released in 0.15.0 (PR #219).

Delta specs applied to `openspec/specs/`:

- `input/spec.md` (new capability): 3 requirements.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- No real keyboard/mouse session; rebinding was verified only by tests.
- Crafting toggle and debug overlay rebinding have no dedicated test (same `ActionInput` path).
- MSRV 1.89 lane not run locally (it passed in CI on the PR).
