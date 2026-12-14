# Visor HUD mode

Issue #194. Adds an opt-in "visor" HUD mode in which the HUD is drawn in
perspective, as if projected on the inside of a helmet visor. The flat HUD
stays the default and a game that sets nothing renders exactly as before.
Audit and route choice: `exploration.md` (per-element transforms).

Scope (owner's decisions of 2026-12-13, in the issue):

- `HudMode` resource: `Flat` (default) or `Visor(VisorHudConfig)`. One
  `insert_resource` selects the mode; the resource is read every frame, so a
  change takes effect on the next frame without rebuilding the HUD.
- `VisorHudConfig` fields: `hotbar_tilt_deg` (−30..=60), `hotbar_curve`
  (−1..=1 slot sizes), `slot_gap` (`Option`, 0..=0.4 slot sizes),
  `side_tilt_deg` (0..=45, one value, right mirrors left), `perspective`
  (0.5..=3 viewport widths), `panel_backdrop_alpha` (`Option`, 0..=0.5).
  `Default` is visually identical to the flat mode. Out-of-range values are
  clamped, non-finite ones fall back to the default.
- Three zones: bottom centre (the hotbar with its held-item label), left edge
  and right edge (retained HUD elements on the left/right anchors, the pickup
  notification stack when anchored to a side, and any game node tagged with
  the public `VisorHudZone` component).
- Both types derive `serde` with `#[serde(default)]`, so a game can keep them
  in its own data files. The framework reads no new file.
- A game can expose visor parameters as player settings:
  `app.register_visor_setting(VisorHudParam::HotbarTiltDeg, SettingDef::stepper(..))`
  registers an ordinary custom setting and applies its value to the visor
  configuration, so `SettingsPlugin` shows and saves it.
- Hit-testing follows the drawing (Bevy maps the pointer through the same
  transforms); the automation `ui_list` report gives the bounding box of
  what is drawn.

Out of scope: render to texture, true curvature, world-space/VR UI, helmet
frame, reflections, presets. No HUD element, slot count or selection rule
changes: slot clicks stay unsupported (owner, 2026-12-13; `design.md`).

Affected: new `src/ui/visor.rs`; `src/ui/mod.rs` (exports, notification
zone and backdrop), `src/ui/hotbar.rs` (zone marker, gap), `src/ui/hud.rs`
(zone markers on side anchor roots, backdrop alpha), `src/automation/runtime.rs`
(`ui_list` rect of transformed nodes), `src/settings/` (setting binding),
`src/prelude.rs`, `examples/visual_check.rs` + automation scripts, README,
AGENTS.md, `docs/hud.md`, CHANGELOG.

Consumer impact: additive. New public types `HudMode`, `VisorHudConfig`,
`VisorHudZone`, `VisorHudParam` and the `register_visor_setting` extension
method. Default behaviour is unchanged (proved by a test that compares every
`UiGlobalTransform` with and without `HudMode::Flat`/default visor). The
automation `ui_list` rect of a node rotated or scaled by the game (for example
the pickup pulse) becomes its drawn bounding box instead of its untransformed
rect; identical for untransformed nodes.

Rollback: remove the resource and the `PostLayout` system; no persistence
format or trait changes. A settings file that holds a visor setting keeps
loading (it is an ordinary custom setting).
