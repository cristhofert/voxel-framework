# Emit the defined sound events

Closes #202 (game request). `SfxEvent` defines `Mining`, `ItemPickup` and
`HotbarScroll`, and a game can register files for them with
`SfxConfig::register`, but no framework system writes them. A game that
registers files for them hears nothing, and nothing reports why.

Scope (owner's decision of 2026-12-13 for the mining cadence):

- `SfxPlugin` writes `SfxEvent::Mining` from `MiningProgress`: one request
  when a voxel starts being mined, then one every `SfxConfig::mining_interval`
  seconds of mining (new public field, default `0.25`). No `Mining` request
  on the frame the voxel breaks: `MiningComplete` plays there.
- `SfxPlugin` writes `SfxEvent::HotbarScroll` from `HotbarSelectionChanged`
  (feature `items`): every change of the selected slot, by wheel or by
  number key.
- `DropsPlugin<V, I>` writes `SfxEvent::ItemPickup` next to each
  `ItemPickedUp<I>`, at the position of the collected drop. `SfxPlugin` is
  not generic over the item type, so it cannot read `ItemPickedUp<I>`; the
  system that knows about the pickup writes the request, as the player
  writes `Footstep` and the pause menu writes `PauseOpen`/`PauseClose`.
- The doc of `HotbarScroll` says it is any selection change.

Affected: `src/audio/mod.rs`, `src/items/drops.rs`, README "Sound Effects",
`examples/basic_world.md`, CHANGELOG.

Consumer impact (0.15.0):

- Games that register files for these three events now hear them, with no
  system of their own.
- A game that already writes these requests itself, from `MiningProgress`,
  `ItemPickedUp` or `HotbarSelectionChanged`, now gets two; it removes its
  own system.
- Source-breaking only for code that builds `SfxConfig` with a struct
  literal: it has a new field. `SfxConfig::new()` and `default()` are
  unchanged.

Rollback: revert the PR.
