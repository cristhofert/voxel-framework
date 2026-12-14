# Archive — 2026-12-14

Issue #180, released in 0.15.0 (PR #222).

Delta specs applied to `openspec/specs/`:

- `architecture/spec.md` (new capability): 3 requirements.
- `lighting/spec.md`: 2 requirements.
- `mobs/spec.md`: 1 requirement; the rule of "Spawn rules" that read `DayCycleConfig` now reads `WorldClock`.
- `player/spec.md`: 1 requirement; "Pause menu coexistence" and "Lean toward sideways movement" now read `PauseState` instead of `PauseMenuState`.
- `ui/spec.md`: 4 requirements; "Crosshair hidden while the pause menu is open" was replaced by "Crosshair hidden while paused"; "Gameplay input set" now names `PausePlugin`; "Gameplay input stops while the pause menu is open" became "Gameplay input stops while paused" and reads `PauseState`.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- No "before" screenshots from a baseline worktree: the change is not meant to alter what is drawn, so only the "after" run was checked.
- Motion (the player at rest while paused) is covered by headless tests only.
- MSRV 1.89 lane not run locally.
