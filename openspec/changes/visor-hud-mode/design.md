# Design — `visor-hud-mode`

## Public API

```rust
/// Which HUD presentation is drawn. Read every frame.
#[derive(Resource, Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub enum HudMode {
    #[default]
    Flat,
    Visor(VisorHudConfig),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisorHudConfig {
    pub hotbar_tilt_deg: f32,             // -30..=60, 0
    pub hotbar_curve: f32,                // -1..=1 slot sizes, 0
    pub slot_gap: Option<f32>,            // 0..=0.4 slot sizes, None = HotbarUiConfig::slot_gap
    pub side_tilt_deg: f32,               // 0..=45, 0
    pub perspective: f32,                 // 0.5..=3 viewport widths, 1
    pub panel_backdrop_alpha: Option<f32>,// 0..=0.5, None = each panel's own colour
}

/// Puts a game's own UI node (and its subtree) in a visor zone.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisorHudZone { Bottom, Left, Right }

/// A visor parameter a game can expose as a player setting.
#[non_exhaustive]
pub enum VisorHudParam { HotbarTiltDeg, HotbarCurve, SlotGap, SideTiltDeg, Perspective, PanelBackdropAlpha }

pub trait RegisterVisorSettingExt {
    fn register_visor_setting(&mut self, param: VisorHudParam, def: SettingDef) -> &mut Self;
}
```

`VisorHudConfig::clamped()` returns the configuration the renderer uses:
each field clamped to its range, non-finite values replaced by the default.
`VisorHudParam::range()` gives the range, so a game builds its stepper from it.

Lives in `src/ui/visor.rs` (Default Implementation, next to the HUD).
Re-exported from `ui` and the prelude. Not generic: no `V`/`I` parameter.

## Rendering: per-element affine approximation

The audit (exploration §5) settles the route. Each zone has an exact
projective map `M` from flat screen position to drawn position (logical
pixels, y down), with the eye at the viewport centre `(cx, cy)` at distance
`D = perspective × viewport width` in front of the screen:

    project(X, Y, Z) = (cx + (X − cx)·D/(D+Z), cy + (Y − cy)·D/(D+Z))

- **Hotbar arc** (per slot, rigid): slot `i` of `n` has `d = 2i/(n−1) − 1`
  (`d = 0` when `n = 1`). It moves by `−curve·s·d²` in y (positive curve
  raises the ends; `s` is the fitted slot size) and rotates by the tangent
  angle of that parabola, `atan(2·curve·s·d / half_span)`, where `half_span`
  is the distance from the row centre to the centre of the last slot. The
  rotation is about the slot centre. Slot and its children share it.
- **Hotbar tilt** (after the arc): axis = the bottom edge `y0` of the hotbar
  row. A point at height `h = y0 − y` goes to `X = x, Y = y0 − h·cos θ,
  Z = h·sin θ`, then `project`. Positive θ leans the top away (smaller and
  lower), negative leans it toward the eye. The held-item label is above the
  row, so it tilts with it.
- **Left zone**: axis = the left screen border. A point at `u = x` goes to
  `X = u·cos φ, Y = y, Z = u·sin φ`, then `project`. **Right zone**: mirror,
  `u = W − x`, `X = W − u·cos φ`.

For every UI node in a zone subtree, with flat global transform `G` and
centre `c = G.translation`, the system writes

    G' = Affine2 { translation: M(c), matrix: J_M(c) · G.matrix }

where `J_M(c)` is the Jacobian of `M` at `c` (central differences, step
1 px). For hotbar slots `M = Tilt ∘ Arc_slot`, so arc rotation is part of
`J`. Each node is approximated at its own centre: icons, counts and the
label are placed and sheared by the map at their own position.

Hit-testing: Bevy's picking backend and `Interaction` focus system test
`G'.inverse() · pointer` against the node rect, so pointer interaction hits
what is drawn. Keyboard and wheel selection are untouched.

Identity: when `HudMode` is `Flat`, or the clamped visor configuration is
neutral (`tilt = curve = side = 0`, `slot_gap`/`backdrop` `None`), the
system returns before touching anything: bit-identical to today.
`perspective` alone has no effect when all tilts are zero.

### Scheduling (load-bearing)

- `apply_visor_transforms` runs in `PostUpdate`, `in_set(UiSystems::PostLayout)`.
  `ui_layout_system` (`UiSystems::Layout`) rewrites every
  `UiGlobalTransform` from `UiTransform` each frame, so the visor transform
  never accumulates and a configuration change shows on the next frame.
- Rendering extracts after `PostUpdate`: same frame. Picking runs in the next
  `PreUpdate` and reads the written transforms: matches what was drawn.
- Gap: `fit_hotbar` (already `PostUpdate` before `UiSystems::Prepare`) reads
  the visor `slot_gap` when set: `gap = g × fitted slot size`, solved
  together with the slot size so the row still fits the window.
- Backdrop: the retained HUD renderer and the notification container read
  `HudMode` when resolving background colours; a change of `HudMode`
  re-renders retained elements (as a `HudTheme` change does today).

The system is registered by an idempotent `register_visor(app)` helper
called from `HotbarUiPlugin`, `VoxelHudPlugin` and
`PickupNotificationPlugin` (the pattern of `register_ui_text_shadow`), so no
new plugin has to be added and "one call" (`insert_resource(HudMode::Visor(..))`)
suffices.

### Zones

- Bottom: `HotbarUiRoot` (internal marker) + game nodes with `VisorHudZone::Bottom`.
- Left/Right: retained HUD anchor roots whose `HudAnchor` is on that side
  (their element subtrees, not the full-screen root), the notification
  container when its anchor is on that side, game nodes with
  `VisorHudZone::Left/Right`.
- Centre column anchors (`TopCenter`, `Center`, `BottomCenter`), crosshair,
  menus and loading screen stay flat.

### Settings binding

`register_visor_setting(param, def)` calls `register_setting(def)` and
records `(def.key, param)` in a `VisorSettingBindings` resource. A system in
`Update` copies the value of each bound key from `CustomSettings` into the
`HudMode::Visor` configuration when `CustomSettings` changes (this covers
the value loaded from `settings.json` at startup and menu changes). In
`Flat` mode it does nothing. The stepper limits are the game's; the value is
clamped to the parameter's range anyway.

### Automation

`ui_list` reports the axis-aligned bounding box of the four transformed
corners instead of `translation ± size/2` (identical for untransformed
nodes). Screenshots need no change (normal UI pass).

## Decisions

- Per-element transforms over render to texture: exploration §5.
- `Option` for `slot_gap` and `panel_backdrop_alpha`: the issue's "default:
  current value" cannot be a single number (exploration §7).
- `HudMode` is `#[non_exhaustive]`, so another mode later is not breaking.
- No new plugin: the mode is a resource read by the plugins that draw the
  zones.

## Slot clicks (owner's decision, 2026-12-13)

Hotbar slots are not clickable today and the cursor is locked during play
(exploration §4, §7.1). The change stays purely presentational: no click
selection is added. "Pointer interaction hits elements as drawn" is proved
by a test that runs Bevy's UI hit-testing at the drawn position of each slot
under tilt and curve and gets that slot back.
