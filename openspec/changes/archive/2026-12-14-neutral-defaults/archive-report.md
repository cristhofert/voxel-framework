# Archive — 2026-12-14

Issue #177, released in 0.15.0 (PR #223).

Delta specs applied to `openspec/specs/`:

- `generator/spec.md`: 3 requirements.
- `items/spec.md`: 1 requirement.
- `player/spec.md`: 1 requirement; "Continuous Roll Is Default and Preserved" and "Explicit Free-Flight Modes" no longer make `FreeFlightSixDof` the default; the scenario "Default selects six-degree-of-freedom flight" was removed (the new requirement covers the default).
- `skybox/spec.md`: 1 requirement; "Existing modes unchanged" no longer makes the starfield the default. The delta also said that `world.toml` `[skybox] mode` defaults to `"color"`; `world-config-sections`, merged before it, removed that section, so that sentence and its scenario were not archived.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- No "before" screenshots: the shared `baseline` worktree is in use by
  another session and writes to the same `automation/` directory. The old
  default (starfield) is what `basic_world` shows above.
- `visual_check` screenshots were not taken; it compiles, and it now inserts
  the starfield explicitly unless `--static-sky`, so its pictures should not
  change.
- In both runs the hotbar of `survival_terrain` showed empty slots; not investigated
  (the example's starting items are seeded by its own setup system, which
  this change only touched for item names).
- Loading a world saved before this change with `AsteroidVoxel` was not
  tried by hand; the bytes are covered by the unit tests above.
