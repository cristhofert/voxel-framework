# Design

## New resources instead of new config fields

The request suggests `CrosshairConfig { idle, targeting }`. `CrosshairConfig`
has public fields and no constructor, so a game may build it with a full
struct literal; changing its fields would break that code. As with
`PauseMenuTheme` and `PickupNotificationLayout`, the options live in a new
resource, `CrosshairStyles`, that the plugin initializes next to the config.
Both of its fields are optional: `idle: None` means "the classic cross from
`CrosshairConfig`" and `targeting: None` means "same as idle", so the default
resource changes nothing.

## The state is published, not discovered

The framework has no continuous "what is the player pointing at" value.
`MiningState::target` is only set while the game is ticking mining (the mine
button is held), and `mining_input_system` only raycasts in that case, so
neither can drive a crosshair that must react before the player clicks. The
framework also does not discover players or cameras for the game.

`CrosshairTarget` is therefore a plain resource the game writes, in the same
spirit as author-published HUD values. It is an enum (`Idle`, `Targeting`)
rather than a `bool` so the call sites read well and the type can be the
resource itself. It carries no hit data: a game that needs the voxel or the
distance already has them from its own raycast, and the adapter's rule would
not fit every game.

A message was considered and left out. The resource already supports reacting
(`resource_changed::<CrosshairTarget>`, `is_changed`), and a message would add
a second source of truth that has to be kept in step.

## Optional raycast adapter

The request asks for the state to be "switched from the existing
raycast/mining target". `CrosshairTargetPlugin<V>` does that for the common
case and is the only generic part. It mirrors `mining_input_system`: a ray
along the forward direction of the single `Camera3d`, the same default reach
of `6.0` (as `CrosshairReach`, since that system's constant is not
configurable), and the same rule that `ToolStats::tool_level` must reach the
voxel's `mining_level`. It is classified as Convenience, like
`MiningInputPlugin`, because it adapts existing pieces to a camera convention;
it is not added by any bundle. `ToolStats`, `ChunkManager` and the camera are
optional so the system never fails validation in a game that has not set them
up yet; it then publishes `Idle`.

The adapter writes with `set_if_neq`, so the resource is only "changed" on a
real transition and the crosshair is only rebuilt then.

## Scheduling

`CrosshairSystems::Publish` and `Render` are chained in `Update` by both
plugins. The adapter runs in `Publish` and the redraw in `Render`, so the new
look is on screen in the frame the state changes. A game system outside the
sets still works, at most one frame late.

## Rendering

The root stores what it shows in a private `CrosshairDrawn` component
(`Classic` or `Styled(style)`). The update system returns early unless
`CrosshairStyles` or `CrosshairTarget` changed, resolves the wanted look, and
only when it differs despawns the root's children and spawns the new ones.
With the default styles the resolved look is always `Classic`, so the
original five entities are never touched.

Shapes are built from UI nodes, with no assets:

- `Cross`: a square holder centered by the root, with four absolutely
  positioned arms inside it.
- `Dot`: one node with `BorderRadius::MAX`.
- `Diamond`: one bordered node rotated 45 degrees with `UiTransform`; its side
  is `size / sqrt(2)` so `size` is the visible corner-to-corner width.
- `Image`: one `ImageNode` tinted with the style's color.

Layout numbers come from two pure functions (`cross_layout`,
`diamond_layout`) so they can be tested without a window.

## Module

The crosshair code moved from `src/ui/mod.rs` to `src/ui/crosshair.rs`; the
public paths (`voxel_framework::ui::CrosshairConfig`, `CrosshairPlugin`) are
unchanged through re-exports.

## Known limits

- The classic cross is kept as it was, including how its arms are positioned:
  absolutely, with offsets from the edges of the full-screen root. Reading
  that layout, and an existing screenshot of `basic_world` taken with the
  automation feature, suggest the arms are drawn near the screen corners
  rather than around the center. This change does not alter that, because
  defaults must reproduce the current output; it should be handled as its own
  fix. Styled shapes, including `CrosshairShape::Cross`, are centered.
- `CrosshairConfig` is still read only when the classic cross is (re)built: at
  startup, and when the styles switch back to it.
- `visible: false` at startup means no root exists, so styles and state have
  nothing to draw into for the rest of the session, as before.
- The adapter assumes one `Camera3d` and a fixed reach from the camera; it
  does not look at entities, only voxels.
- Written without compiling or running (cargo was not available to this
  step). The styled shapes have only been described through the nodes spawned
  in tests; nobody has looked at them in a window yet.
