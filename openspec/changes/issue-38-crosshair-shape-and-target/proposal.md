# Crosshair: selectable shape and in-reach state

Request #38: `CrosshairConfig` describes a four-arm cross, and the crosshair
does not know whether the player is pointing at something minable within
reach. A game wants one shape while a minable voxel is in reach and a smaller
one otherwise, with every color, size and asset decided by the game.

Scope:

- `CrosshairShape`: `Cross`, `Dot`, `Diamond` (outline), `Image(Handle<Image>)`.
- `CrosshairStyle`: `shape`, `color`, `size`, `gap`, `thickness`, plus the
  `dot`, `diamond` and `image` constructors.
- `CrosshairStyles` resource: optional `idle` and `targeting` styles.
- `CrosshairTarget` resource: `Idle` (default) or `Targeting`, published by
  the game and readable by any system.
- `CrosshairSystems` sets (`Publish`, `Render`) in `Update`.
- `CrosshairTargetPlugin<V>`, `CrosshairReach` and `crosshair_target_system`:
  an opt-in adapter that publishes the state from a `Camera3d` raycast and
  `ToolStats::tool_level`.
- Out of scope: transitions or animation between styles, more than two
  states, hiding or showing the crosshair at runtime, a hit description
  (which voxel, at what distance) in the published state, and the position of
  the classic cross (see `design.md`, "Known limits").

Consumer impact: additive. `CrosshairConfig` keeps its fields and
`CrosshairPlugin` its name. With the new resources at their defaults the
crosshair is the same root and four arm nodes as before, in every state.
`CrosshairPlugin` now also initializes `CrosshairStyles` and
`CrosshairTarget`, configures the two sets and adds one `Update` system. The
adapter is not added by `UiPlugin`, `VoxelCorePlugin` or `VoxelPlugin`.

Affected modules: `src/ui/crosshair.rs` (new; the crosshair code moved there
from `src/ui/mod.rs`), `src/ui/mod.rs`, `src/prelude.rs`,
`src/plugin_category.rs`.

Rollback: revert the change, or leave the new resources at their defaults and
do not add `CrosshairTargetPlugin`.

Substantial because it adds public types, a plugin and system sets. SDD files
are maintained directly because the referenced SDD skills are not installed in
this environment.
