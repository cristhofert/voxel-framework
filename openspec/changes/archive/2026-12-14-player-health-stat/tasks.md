# Tasks

- [x] 1. Failing tests: default and game-defined health stat; damage and death on the stat (all existing death/respawn scenarios moved to the stat and `PlayerSpawnPoint`); `damage_taken`; `mining_speed`; mob attack sends `PlayerDamaged`.
- [x] 2. `PlayerSpawnPoint`, `PlayerModifiers`, `PlayerConfig::health_stat` / `fall_safe_speed`, `Player` requires `StatSet`, registration.
- [x] 3. `health_system`, `respawn_system`, fall damage, spawn persistence, mining, mobs; remove `player::effects`.
- [x] 4. Death drops and settings tests, `player_focus`, `minetest` effects on `EffectRegistry`, prelude, plugin categories, README, AGENTS.md, docs, CHANGELOG, `CONTRACT.md`.
- [x] 5. fmt, both clippy lanes, `cargo doc`, examples, lib + integration tests in both feature sets, doctests; `minetest` run; `verify-report.md`.
