# Hotbar placement and smooth visor edges

Issue #229 (game-request). A game wants to adopt the visor HUD of 0.15.0
(#194) with hotbar tilt 0°, curve −0.3, `slot_gap` 0.06 and side panels
turned 16°. Two things stop it:

1. **Hotbar placement.** `spawn_hotbar_ui` gives the hotbar root a fixed
   `bottom: px(16)` and no setting changes it. With a downward arc the end
   slots of a long bar touch the bottom edge.
2. **Jagged edges.** In visor mode slot outlines, bars and rotated text are
   stair-stepped; in flat mode the same elements are crisp.

Cause of 2, found in Bevy 0.18.1 (`bevy_ui_render`): a UI node is drawn as
one quad of exactly the node's rectangle, and its signed-distance
anti-aliasing is evaluated only inside that quad (`ui.wgsl`, `antialias`).
On a flat HUD the edge lies on a pixel border, so nothing is lost. Turned by
the visor, the outer edge is the triangle edge itself and is rasterised with
no blending. The UI pass has no MSAA. Text: a font atlas uses the app's
default sampler; with `ImagePlugin::default_nearest()` (pixel-art games)
glyphs are sampled at the nearest texel, which steps once they are turned or
scaled. Reproduced with `visual_check` (`--nearest-images` added for it).

Scope:

- New resource `HotbarPlacement` (`new(bottom)`, `bottom()`, default 16 px),
  read every frame, in both HUD modes. A resource of its own so existing
  `HotbarUiConfig { .. }` literals keep compiling.
- For the nodes the visor turns or scales, and only for them: after Bevy
  extracts the UI, every untextured background is drawn from a quad one
  screen pixel larger with its shape inset by the same amount, and every
  square border is replaced by up to four such background strips. The whole
  edge is then inside the quad and blended.
- While any node is drawn in perspective, glyph atlases of smoothed fonts
  that follow the default sampler are sampled linearly; they get the default
  back when nothing is drawn in perspective.

Out of scope: textured nodes (item icons; pixel art may want its nearest
look), borders with rounded corners, box shadows, gradients. They keep
Bevy's drawing. No render-to-texture, no shader replacement.

Affected modules: `src/ui/hotbar.rs`, `src/ui/visor.rs`, new
`src/ui/visor_smoothing.rs`, `src/ui/mod.rs`, `src/prelude.rs`,
`Cargo.toml` (Bevy feature `bevy_ui_render`), `examples/visual_check.rs`,
README, AGENTS.md, `docs/hud.md`, CHANGELOG.

Consumer impact: additive. New public type `HotbarPlacement` in the prelude;
the default keeps the hotbar where it was. The flat mode draws exactly as
before (the smoothing runs only for nodes the visor turned or scaled). In
visor mode edges and text are blended. The crate now enables Bevy's
`bevy_ui_render` feature: it adds compile time only for a game that depends
on the framework without rendering any UI.

Rollback: remove `VisorSmoothingPlugin` and the feature; remove
`HotbarPlacement`. No persistence format or public trait changes.
