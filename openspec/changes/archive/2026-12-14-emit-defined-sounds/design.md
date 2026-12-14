# Design

## Mining

`SfxConfig` gains `pub mining_interval: f32` (seconds, default `0.25`).

`mining_progress_sfx_system` (public, added by `SfxPlugin` in `Update`)
reads `MiningProgress` and keeps a `Local` state: the position and progress
of the last message and the seconds since the last request. Per message:

- progress `>= 1.0`: forget the voxel, no request (the break frame plays
  `MiningComplete`);
- another position, or lower progress than the last one, or no voxel
  remembered: a new voxel; write `Mining` at its position, reset the timer;
- otherwise add the frame's `Time::delta_secs()` (once per frame, not per
  message) and write `Mining` when the timer reaches the interval, then
  reset it to zero (no bursts after a long frame).

A non-finite or non-positive interval never repeats.

Why not reset when a frame has no message: the game calls `tick_mining`
from its own systems, which are not ordered with `SfxPlugin`; with
Bevy's double-buffered messages an unordered reader can see zero messages
in one frame and two in the next. Detecting a restart by position and
falling progress does not depend on that order. `stop_mining` followed by
mining the same voxel again restarts progress near zero, which is lower
than the last value, so it counts as a new voxel.

## Hotbar

`hotbar_sfx_system` (public, `#[cfg(feature = "items")]`) turns each
`HotbarSelectionChanged` into `HotbarScroll` without position. `SfxPlugin`
registers the message so it works without `HotbarPlugin`, as it does for
`VoxelBroken` and `VoxelPlaced`.

## Pickup

`ItemPickedUp<I>` is generic and `SfxPlugin` is not. `magnet_system::<I>`
in `DropsPlugin<V, I>` writes `SfxRequest { event: ItemPickup, position:
Some(drop position) }` right after `ItemPickedUp`; `DropsPlugin` registers
`SfxRequest`. The drops module already depends on `world`; it now uses
`audio` too, which needs no feature.

## Order

No new schedule order. All systems are in `Update`; requests are read by
the playback layer the same frame or the next, as before.
