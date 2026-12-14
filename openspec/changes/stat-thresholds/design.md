# Design

## Thresholds

`StatDefinition` gains `thresholds: Vec<f32>`, kept sorted, deduplicated and
clamped into the bounds by `threshold()` and again by `bounds()` (bounds may
be set after the thresholds). Non-finite values are ignored. A threshold
equal to a bound is kept: it is reported as `StatMark::Threshold` next to the
bound's own mark, which is what an author who declared it expects.

`StatDefinitionSnapshot` gains `thresholds: Vec<f32>`.

## Crossings

```rust
pub enum StatMark { Min, Max, Threshold(f32) }
pub enum StatDirection { Down, Up }
pub struct StatCrossing { pub mark: StatMark, pub direction: StatDirection }
```

`StatDefinition::crossings(previous, current) -> Vec<StatCrossing>` is pure.
Going down (`current < previous`) it walks the thresholds from the highest
to the lowest and keeps those with `previous > t >= current`, then appends
`Min` if `previous > min >= current`. Going up it is the mirror image, ending
with `Max`. So the list is in the order the value passed the marks; at equal
value the threshold comes before the bound. Equal values give an empty list.

`StatChanged` gains `pub crossings: Vec<StatCrossing>`, filled by
`write_stat_changed` (the single place the helpers send the message).
Methods on `StatChanged`: `reached_min()`, `reached_max()`,
`crossed_down(t)`, `crossed_up(t)`. `crossed_*` compare with registered
thresholds only (exact `f32` equality with the value the author declared,
after clamping), so the answer matches what `crossings` lists.

### Why a field, not a second message

The helpers take `&mut MessageWriter<StatChanged>`. A separate
`StatThresholdCrossed` message would need either a second writer parameter
in every helper (breaking every call site) or a framework system that reads
`StatChanged` and re-sends; the latter adds one more ordering constraint
between the game's writer and the game's reader, which is the problem the
issue reports. A field keeps one message and one ordering: reader after
writer. An empty `Vec` does not allocate.

### Why no entity

`StatChanged` does not carry the owner of the set today and the helpers do
not receive it. Adding it is a separate change; a game that needs it reads
the message right after its own writer and knows which set it drained.

## Presence of registered stats

- Component hook: `StatSet` gets `#[component(on_insert = ...)]`. The hook
  reads `StatRegistry` from the `DeferredWorld`, collects the
  `(id, default)` pairs the set lacks, then inserts them through `get_mut`.
  Collect first, then mutate, because the registry and the component cannot
  be borrowed together. Without a registry the hook does nothing.
- System `sync_registered_stats` in `PreUpdate`, run when
  `StatRegistry` is changed: `ensure_registered` on the `StatSet` resource
  (optional) and on every `StatSet` component. It dereferences mutably only
  the sets that lack a stat, so change detection on `StatSet` stays quiet
  otherwise.
- Installed by a private `StatSyncPlugin`, added by `VoxelStatsPlugin` and
  `PlayerPlugin` when `!app.is_plugin_added::<StatSyncPlugin>()`. The player
  plugin initializes `StatRegistry` itself today, so it must not depend on
  the game adding `VoxelStatsPlugin`.

`StatSet` is also a `Resource`; hooks apply to components only, so the
resource is covered by the system.

## System order

New public set `PlayerRespawnSystems` (`SystemSet`, unit struct, in
`player`). `PlayerPlugin` puts its existing chain
`(health_system.after(player_fall_damage), respawn_system.before(player_sync_viewer)).chain()`
in both `PlayerSystems` and `PlayerRespawnSystems`. No existing order
changes: the set only names the pair so a game can order against it.

`sync_registered_stats` is new in `PreUpdate`; it touches only `StatSet`
values and runs before any `Update` system.

## Generics

None: stats are not generic over `V`.
