# Archive — 2026-12-14

Issue #176, released in 0.15.0 (PR #214).

Delta specs applied to `openspec/specs/`:

- `inventory-persistence/spec.md`: 2 requirements.
- `items/spec.md`: 5 requirements; "Representational Integrity" modified in place: a capacity/length mismatch can no longer be built.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- No "before" screenshot from a baseline worktree: the drawing code did not
  change, only where it reads the inventory.
- `minetest`'s inventory overlay (now 9 + equipment) was compiled, not run.
- The equipment slot is not drawn by the framework, so there is nothing of it
  to look at.
- MSRV 1.89 lane not run locally (CI covers it).
