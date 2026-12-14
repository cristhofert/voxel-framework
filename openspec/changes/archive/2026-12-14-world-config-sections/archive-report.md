# Archive — 2026-12-14

Issue #185, released in 0.15.0 (PR #216).

Delta specs applied to `openspec/specs/`:

- `persistence/spec.md`: 2 requirements.

Changed by a later change of the same release: "world.json is a read contract" named `{WorldDataDir}` and `WorldConfig::from_world_dir`, removed by `world-storage`; it now names `WorldStorage::world_dir()` and `WorldConfig::from_storage`.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- Nothing drawn changes (the removed sections were applied by no system),
  so no screenshots were taken.
- `basic_world` and `minetest` were type-checked, not run: the reopen of a
  saved world (second run restoring the asteroid radii) is covered by the
  round-trip test, not observed in a running example.
- MSRV 1.89 lane not run locally; CI runs it.
