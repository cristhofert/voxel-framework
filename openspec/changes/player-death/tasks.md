# Tasks

- [x] 1. Failing test: a death by damage leaves the player where it died.
- [x] 2. `src/player/mod.rs`: `PlayerRespawned`; `respawn_system` does the whole respawn; `player_fall_damage` only sends `PlayerDamaged`; system order in `PlayerPlugin`; tests for each scenario of the player delta.
  - [x] 2.1. Failing test for fall damage taken twice, found while testing a lethal fall; fix.
- [x] 3. `src/items/drops.rs`: `DROP_SPAWN_VELOCITY`, `DROP_LIFETIME_SECS`, `DroppedItem::new`, `spawn_dropped_item`; `spawn_drops_system` uses them; tests.
- [x] 4. `src/items/death_drops.rs`: `DeathDropsPlugin<I>`, `DeathDropsConfig`; tests; plugin category.
- [x] 5. Prelude exports; rustdoc of `PlayerHealth`, `PlayerDied`, `PlayerDamaged`, `DroppedItem`; `README.md`, `AGENTS.md`, `docs/drops.md`, `CHANGELOG.md`.
- [x] 6. Mutation check of the new tests; local checks; `verify-report.md`.
