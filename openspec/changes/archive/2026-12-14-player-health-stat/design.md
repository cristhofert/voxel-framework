# Design

## Data

- `Player` gains `#[require(StatSet)]`, so every player entity, spawned by
  `spawn_player` or by the game, has a stat set. An empty set reads each
  stat at its registered default.
- `PlayerConfig` gains `health_stat: StatId` (default `"health"`) and
  `fall_safe_speed: f32` (default `10.0`, the old `PlayerHealth` default).
- `PlayerSpawnPoint(pub Vec3)` resource, default `(0, 30, 0)` (the old
  `PlayerHealth` default). `spawn_player` sets it from
  `PlayerConfig::spawn_position`; `load_spawn_on_startup` and
  `save_spawn_on_exit` read and write it.
- `PlayerModifiers { speed, jump, gravity, mining_speed, damage_taken }`,
  `Default` all `1.0`, initialized by `PlayerPlugin`, never written by the
  framework.

## Registration

`PlayerPlugin::build` initializes `StatRegistry` and `StatChanged`, and
registers the default health definition for the `PlayerConfig` present at
build time if missing. A `Startup` system before `spawn_player` does the same
for the configured id, which covers a `PlayerConfig` inserted after the
plugin. Both use "register if missing", so a definition the game inserted
first wins, and a later `insert_or_replace` by the game replaces the default.

## Systems

- `health_system`: `Query<&mut StatSet, With<Player>>`, `Res<StatRegistry>`,
  `Res<PlayerConfig>` (optional; default id), `Option<Res<PlayerModifiers>>`,
  `MessageWriter<StatChanged>`. Damage through `drain_stat`; death when
  `is_min`, then `set_stat` to the maximum. Without the player entity or the
  stat definition the damage messages are read and dropped.
- `respawn_system`: the stat set and registry are optional (hand-composed
  apps); the spawn point is `PlayerSpawnPoint`, else
  `PlayerConfig::spawn_position`, else the origin.
- `player_fall_damage`: `PlayerConfig::fall_safe_speed`.
- `mob_attack_system`: `MessageWriter<PlayerDamaged>`.

## minetest

Effects become `EffectDefinition`s with attributes (`speed`, `jump`,
`mining_speed`, `damage_taken`, `regen_per_sec`, `damage_per_sec`) scaled by
the level, in an `ActiveEffectSet` resource. One example system ticks them,
writes `PlayerModifiers`, and fills or drains the health stat; the HUD reads
the set. The test keys keep applying the same effects.
