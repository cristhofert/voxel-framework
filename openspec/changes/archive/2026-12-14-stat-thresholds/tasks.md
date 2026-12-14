# Tasks

- [x] 1. Failing tests: thresholds normalized; minimum reached once; threshold crossed down and up; several marks in order; component inserted after registration; stat registered after the set exists; death from a game stat before `PlayerRespawnSystems`.
- [x] 2. Thresholds, `StatMark` / `StatDirection` / `StatCrossing`, `StatDefinition::crossings`, `StatChanged::crossings` and its helpers, snapshot field.
- [x] 3. `StatSet` insert hook, `sync_registered_stats`, `StatSyncPlugin` in `VoxelStatsPlugin` and `PlayerPlugin`.
- [x] 4. `PlayerRespawnSystems`; prelude.
- [x] 5. Docs: rustdoc, README (stats and death sections), AGENTS.md, CHANGELOG, `examples/stats_definitions.rs`.
- [x] 6. fmt, both clippy lanes, `cargo doc`, examples, tests in both feature sets, doctests of `stats` and `player`; `verify-report.md`.
