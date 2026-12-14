# Exploration — `visor-hud-mode` (issue #194, step 1: audit)

Read on `origin/dev` 00c7896, Bevy 0.18.1. No code was changed for this
report.

## 1. How the HUD is built and rendered today

Everything on screen is ordinary Bevy UI (`Node` trees laid out by taffy,
drawn by `bevy_ui_render`). There is no render-to-texture, no camera of its
own and no custom UI shader for the HUD.

| Piece | Where | How |
|---|---|---|
| Hotbar row | `src/ui/hotbar.rs`, `HotbarUiPlugin` | `Startup` spawns `HotbarUiRoot` (absolute, full width, `bottom: 16px`, column) → `HotbarUiRow` (row, `column_gap`) → one `HotbarSlot(i)` node per slot. `PostUpdate` before `UiSystems::Prepare`: `fit_hotbar` (fits slot size and gap to the window) then `update_hotbar_selection` (fill, border, empty-slot fade). |
| Held-item label | `src/ui/hotbar/content.rs`, `HotbarContentPlugin<I>` | A `Text` node (`SelectedName`, id `hotbar.selected_name`) inserted as the first child of `HotbarUiRoot`, above the row. Each slot also gets an icon node, a symbol text and a count text. The pickup pulse writes `UiTransform::scale` of a slot while it runs and leaves it alone at rest. |
| Retained HUD | `src/ui/hud.rs`, `VoxelHudPlugin` | One full-screen `HudCanvas` with 18 full-screen anchor roots (9 `HudAnchor`s × 2 `HudStackDirection`s), each a flex container aligned to its anchor. Author-registered elements (text, bar, icon, segments) are children of the anchor root of their `HudPlacement`. Runs in `Update` (`HudSystemSet::{Publish, Reconcile, Render}`). |
| Pickup notifications | `src/ui/mod.rs`, `PickupNotificationPlugin<I>` | One absolute `NotificationContainer`, anchored by `PickupNotificationLayout { anchor, offset }` (default `TopRight`, 16 px), stacking timed notification rows. |
| Others | crosshair, loading screen, debug overlay, pause/settings menus | Not HUD panels in the sense of the issue; the visor mode leaves them alone. |

## 2. Which panels exist

- **Hotbar** with its held-item label: yes (bottom centre).
- **Chat panel: no.** The framework has no chat.
- **Status-effect panel: no.** `VoxelEffectsPlugin` stores active effects but
  draws nothing; a game shows effects by publishing them to the retained HUD
  (or its own UI). The framework never mirrors stats/effects to the HUD.
- **Left/right edge content that exists today**: retained HUD elements placed
  at `TopLeft`/`CenterLeft`/`BottomLeft` or the three `*Right` anchors, and
  the pickup notification stack (right by default, any anchor).
- **Edge anchoring with an offset already exists**: `HudPlacement::offset`
  and `PickupNotificationLayout::offset`. The issue's "add anchoring with an
  offset if missing" needs no new configuration.

## 3. How a game configures the HUD today, and the data format

- Configuration is **Rust API**: resources the game inserts (`HotbarUiConfig`,
  `HotbarSlotStyle`, `HotbarPickupPulse`, `HudTheme`, `PickupNotificationLayout`,
  `UiFonts`, …) and registries it fills in `Startup` (`HudRegistry`). Most are
  read every frame, so changing them at runtime works.
- Data-shaped types derive `serde` (`HudTheme`, `HudPlacement`, `HudAnchor`,
  HUD snapshots). The framework itself reads files only from `world.toml` in
  the working directory and `worlds/<name>/` (`settings.json` written by
  `SettingsPlugin`). CONTRACT.md §7 and §11, and AGENTS.md: "there is no JSON
  configuration schema competing with the Rust API".
- **Reading of "loadable from game data files in the format the framework
  already uses"** against that rule: the visor configuration is a plain
  `serde` type (`Serialize + Deserialize`, `#[serde(default)]`), like
  `HudTheme`. A game that keeps its own data files (TOML, JSON, RON, …)
  deserializes it with the crate it already uses and inserts the resource;
  the framework does not read a new file. The part the *player* changes goes
  through the existing settings file (see §6).
- Player-facing options: `SettingsPlugin` + `app.register_setting(SettingDef::stepper(..))`
  stores, shows and saves game options under `custom` in
  `worlds/<name>/settings.json`, and sends `SettingChanged { key }`; the
  framework never interprets them.

## 4. How pointer input reaches HUD elements

- **No hotbar slot is clickable today.** Slots carry no `Button`,
  `Interaction` or picking observer. Selection comes only from number keys and
  the mouse wheel (`hotbar_input_system`, `src/items/hotbar.rs`).
- During play the cursor is locked and hidden by `player_cursor_system` (left
  click locks it), so there is no pointer over the HUD while playing. The
  pointer is free in the pause menu, which covers the screen.
- The only pointer-driven UI is the pause/settings menus and the crafting rows
  (`Interaction`), plus the automation `ui_activate` step, which sets
  `Interaction::Pressed` by entity and does not hit-test.
- Bevy's own hit-testing (`bevy_ui::picking_backend` and the `Interaction`
  focus system) maps the pointer through
  `UiGlobalTransform.inverse()` and tests it against the node rectangle. Any
  affine transform written to `UiGlobalTransform` (rotation, scale, **shear**)
  is therefore hit-tested exactly as drawn, with no extra code.
- The automation `ui_list` report computes each rect as
  `translation ± size/2`: it ignores rotation/scale, so transformed nodes would
  be reported at their untransformed size.

## 5. Which route fits

### Facts that decide it

1. `bevy_ui_render` draws every node, border, image and glyph as a quad whose
   corners are `UiGlobalTransform` (an `Affine2`) applied to the local rect.
   Any affine map is drawn correctly; **a projective map is not**: a node
   cannot become a trapezoid.
2. `UiTransform` (the public per-node component) offers translation, scale and
   rotation only, no shear. But `ui_layout_system` (in `UiSystems::Layout`)
   recomputes every node's `UiGlobalTransform` from scratch **every frame**, so
   a system in `UiSystems::PostLayout` can replace it with any affine without
   accumulating, and the change is picked up by rendering (same frame) and by
   hit-testing (next `PreUpdate`).
3. Text is laid out once and drawn as glyph quads under the node's affine; a
   modest scale/shear keeps it sharp (atlas glyphs are linearly sampled).

### Per-element transforms (recommended)

Each zone has an exact projective map (tilt around an axis, eye at the
viewport centre at distance `perspective × viewport width`). Each node in the
zone gets the **local affine approximation** of that map at its own centre
(value + Jacobian). Small nodes (slots, their icons and texts, one HUD
element, one notification row) are approximated very closely; a large panel
is approximated per element, so the stack of elements still recedes as a
trapezoid even though each element is a parallelogram.

- Text stays the engine's own text, sharp at identity and readable under
  moderate tilt.
- Parameters map one to one onto the formulas of the issue.
- Hit-testing is free and exact for what is drawn (fact 2 + §4).
- Screenshots capture it (it is the normal UI pass).
- Default configuration and `Flat` mode: the system writes nothing, so the
  result is bit-identical to today.
- Limit: a single node is a parallelogram, not a true trapezoid. At the
  motorcycle values (side tilt 16°) the difference between the near and far
  edge of one 200 px element is a few percent; to be checked in screenshots.

### Render to texture

- Needs a second UI camera and target image, a mesh in front of the 3D camera
  (or a 2D quad with a warping shader), and a mapping of pointer positions
  back through the mesh for `bevy_picking` and the `Interaction` system, which
  Bevy does not provide for UI rendered to a texture on a mesh.
- Text resampling blurs at 1280×720; the default would no longer be
  bit-identical (one extra resample).
- Every built-in screen that should stay flat (menus, loading screen) must be
  split from the HUD onto another camera.
- Automation `ui_list` positions would be texture positions, not screen ones.

**Verdict: per-element transforms.** Nothing in the audit argues against
them; render to texture costs a second camera, a picking bridge and text
sharpness for true curvature that the issue does not require.

## 6. Answers to the questions of the issue (owner, 2026-12-13)

- Settings: the API lets a game expose part of the visor configuration as
  player settings → built on the existing `register_setting` mechanism.
- Side panels: one shared `side_tilt_deg`, right mirrors left.
- Negative hotbar tilt: supported, range −30..=60.

## 7. Conflicts found between the issue and the code

1. **Slot clicks.** Acceptance criterion "clicking a hotbar slot selects it"
   assumes slots are clickable. They are not, and adding click selection is a
   change to selection rules, which the issue's constraints exclude ("purely
   presentational … selection rules"). The cursor is also locked during play.
   → Question for the owner (see design.md, "Open question").
2. **`panel_backdrop_alpha` default.** "Default: current value, range 0..0.5"
   cannot hold: the retained HUD background alpha is 0.65 (`HudTheme`), pickup
   notifications have no background by default, and these differ from each
   other. → Proposed as `Option<f32>`, `None` = each panel keeps its own
   colour (identical to flat); `Some(a)` replaces the alpha of side-panel
   backgrounds.
3. **`slot_gap` default.** The current gap is 4 px absolute
   (`HotbarUiConfig::slot_gap`), ≈ 0.08 slot at 50 px. → `Option<f32>`,
   `None` = keep `HotbarUiConfig::slot_gap` (identical); `Some(g)` = `g` slot
   sizes.
