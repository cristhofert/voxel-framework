# Stat thresholds and bounds

Issue #198. A game wants to know when a stat reaches its minimum or maximum,
or crosses a threshold the game defines, so it can react (for example, the
player dies when a breathing reserve runs out). Today:

- `set_stat`, `add_stat`, `drain_stat` and `fill_stat` send `StatChanged`
  with the previous and current value, and nothing more. A game that wants
  to act once, when the value reaches zero, compares the value before and
  after itself.
- To make that death and its respawn happen in the same frame, the game
  orders its system against `player_resolve_collision::<V>` and
  `respawn_system`, internal systems whose order may change.
- A stat registered after a `StatSet` exists is not stored in that set: the
  game rebuilds the set with `StatSet::from_registry` and inserts it again.

## Scope

1. **Thresholds in the definition.** `StatDefinition::threshold(value)` adds
   an absolute threshold to a stat; `thresholds()` reads them (sorted, inside
   the bounds) and the snapshot carries them. The framework gives them no
   meaning.
2. **Crossings in `StatChanged`.** The message gains `crossings`: each bound
   (`StatMark::Min`, `StatMark::Max`) the change reached and each registered
   threshold (`StatMark::Threshold`) it crossed, with the direction. Helper
   methods `reached_min()`, `reached_max()`, `crossed_down(t)` and
   `crossed_up(t)` answer the common questions. A value that stays at a
   bound sends nothing, so the reaction happens once.
   `StatDefinition::crossings(previous, current)` is the pure function the
   helpers use.
3. **Registered stats are present in every stat set.** A `StatSet` inserted
   on an entity receives the registered stats it lacks at once (a component
   hook). When `StatRegistry` changes, a system adds the new stats to the
   `StatSet` resource and to every `StatSet` component, without overwriting
   stored values. `VoxelStatsPlugin` and `PlayerPlugin` both install it.
4. **A stable ordering point for death.** `PlayerRespawnSystems` is a public
   system set holding `health_system` and `respawn_system`. A game system
   that sends `PlayerDamaged` or `PlayerDied` and runs
   `.before(PlayerRespawnSystems)` sees the death and the respawn in the
   same frame.

Out of scope: an entity field in `StatChanged` (the helpers do not know the
owner today), stat effects or rules, HUD styling by threshold (#199 reads
`StatDefinition::thresholds()` if it needs them; the stats API does not know
the HUD).

## Consumer impact

Breaking for source that builds the affected structs with literals:

- `StatChanged` has a new public field `crossings`.
- `StatDefinitionSnapshot` has a new public field `thresholds`.

Behavior change: a `StatSet` component holds every registered stat after it
is inserted and after the registry changes, so `StatSet::len`, `iter` and
`snapshot` list stats that were only read through their default before.
Values already stored are never changed.

Everything else is additive. The next release is 0.15.0.

## Affected modules

`src/stats/mod.rs`, `src/player/mod.rs` (new set), `src/prelude.rs`,
`src/plugin_category.rs` if needed, README, AGENTS.md, CHANGELOG,
`examples/stats_definitions.rs`.

## Rollback

No persistence format changes (`StatSet` serializes the same map). Reverting
the PR restores the previous API.
