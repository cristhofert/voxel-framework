# Player health as a stat

Step 5 of #179 (plan in `openspec/changes/block-engine-view/exploration.md`).
`CONTRACT.md` section 7: the framework gives no meaning to stats or effects,
but the player keeps a model of its own: the `PlayerHealth` resource, and
`StatusEffect` / `StatusEffectsPlugin` / `EffectModifiers` with built-in
regeneration and poison.

Scope (owner's decisions of 2026-12-13):

- The player's health is a stat in a `StatSet` component on the `Player`
  entity (`Player` requires `StatSet`). Its id is
  `PlayerConfig::health_stat` (default `"health"`). `PlayerPlugin` registers
  `StatDefinition::new(id, 20.0).bounds(0.0, 20.0)` in `StatRegistry` when
  the registry has no stat of that id; the game changes it with
  `insert_or_replace`. The maximum is the stat's upper bound.
- `PlayerHealth` goes away: the spawn point is the new `PlayerSpawnPoint`
  resource (saved and loaded as before, read by the respawn), and
  `fall_safe_speed` moves to `PlayerConfig`.
- `health_system` takes each `PlayerDamaged` from the stat, multiplied by
  `PlayerModifiers::damage_taken`, and sends `StatChanged`; at the stat's
  minimum it sends `PlayerDied`. `respawn_system` fills the stat to its
  maximum.
- `StatusEffect`, `ActiveEffect(s)`, `EffectModifiers`,
  `AppliedEffectModifiers`, `StatusEffectsPlugin` and the `player::effects`
  module are removed. The new `PlayerModifiers` resource (`speed`, `jump`,
  `gravity`, `mining_speed`, `damage_taken`, all `1.0`) is written by the
  game and read by `player_move`, `hotbar_to_tool_system` and
  `health_system`. Regeneration and poison are game code.
- Mobs hurt the player with `PlayerDamaged` instead of writing the health.
- `minetest` rebuilds its effects on `EffectRegistry` / `ActiveEffectSet`: a
  system of the example computes `PlayerModifiers` and applies regeneration
  and poison to the health stat; its HUD reads the active effects.

Affected: `src/player/mod.rs`, `src/player/effects.rs` (removed),
`src/player/persistence.rs` docs, `src/mobs/mod.rs`, `src/world/mining.rs`,
`src/items/death_drops.rs`, `src/settings.rs` (tests), `src/prelude.rs`,
`src/plugin_category.rs`, examples `minetest` and `player_focus`, README,
AGENTS.md, `docs/architecture.md`, `docs/verification/player-fall.md`,
CHANGELOG, `CONTRACT.md`.

Consumer impact (breaking, 0.15.0): every use of `PlayerHealth` and of the
status effect types stops compiling.

## Migration

- `health.health` → the `"health"` stat of the player's `StatSet`
  (`stats.get(&config.health_stat, &registry)`); to hurt, send
  `PlayerDamaged`; to heal, `fill_stat` / `StatSet::fill`.
- `health.max_health` → the stat's upper bound; register
  `StatDefinition::new("health", 40.0).bounds(0.0, 40.0)` with
  `insert_or_replace` for another maximum.
- `health.spawn_position` → `PlayerSpawnPoint`.
- `health.fall_safe_speed` → `PlayerConfig::fall_safe_speed`.
- `StatusEffect` enums → effect definitions in `EffectRegistry` and
  `ActiveEffectSet`; a game system writes `PlayerModifiers` from them and
  changes the health stat for regeneration or poison.

Rollback: revert the PR.
