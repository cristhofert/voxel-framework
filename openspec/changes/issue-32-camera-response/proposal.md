# Camera response to movement: speed-based field of view and lean

Request #32: the player camera's projection and orientation are owned by the
player systems, with no hook for effects driven by movement. A game wants the
field of view to widen slightly at speed and the camera to lean a little
toward sideways movement, both switchable off by an accessibility setting.

Scope:

- `CameraResponseConfig { enabled, fov_boost_degrees, lean_degrees,
  smoothing_seconds, reference_speed }`, a resource initialized by
  `PlayerPlugin` with neutral defaults.
- `CameraResponse`, a component on the player with the current boost, lean and
  base field of view.
- Systems `camera_response_restore` (before `player_look`) and
  `camera_response_apply` (after the player chain), both in `PlayerSystems`.
- Out of scope: head bob, camera shake, impact kicks, per-mode amounts, a
  separate camera entity, a settings-menu toggle (the game owns that).

Consumer impact: additive. No existing type gains a field. With the default
resource the systems write nothing to `Transform` or `Projection` and insert
no component. `PlayerPlugin` gains two `Update` systems.

Differences from the suggested API: the name is `CameraResponseConfig`
(describes what it does rather than a genre term); `smoothing` is
`smoothing_seconds`, a time constant where `0.0` means "follow instantly";
`reference_speed` was added so a game can choose the speed at which the full
amount is reached.

Affected modules: `src/player/camera_response.rs` (new), `src/player/mod.rs`,
`src/prelude.rs`.

Rollback: revert the change, or leave the resource at its default.

Substantial because it adds public types and changes system wiring. SDD files
are maintained directly because the referenced SDD skills are not installed in
this environment.
