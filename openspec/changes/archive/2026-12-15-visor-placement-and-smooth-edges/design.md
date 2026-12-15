# Design — `visor-placement-and-smooth-edges`

## Public API

```rust
/// Distance from the bottom edge of the window to the hotbar's slot row.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct HotbarPlacement { bottom: f32 }   // private: validated on use

impl HotbarPlacement {
    pub const DEFAULT_BOTTOM: f32 = 16.0;
    pub fn new(bottom: f32) -> Self;
    pub fn bottom(&self) -> f32;              // as given
}
impl Default for HotbarPlacement { /* 16 */ }
```

Why a resource and not a `HotbarUiConfig` field: `HotbarUiConfig` is a plain
struct with public fields, so a new field would break every literal written
without `..Default::default()`. `HotbarSlotStyle` was split out for the same
reason. Logical pixels, like every other hotbar length.

No public API for the smoothing: it is how the visor draws, not an option. A
game that wants the old look has no reason to; if one appears, a switch can
be added without breaking anything.

## Why the edges are jagged (Bevy 0.18.1)

`bevy_ui_render::prepare_uinodes` emits one quad per node: the corners of the
node's rectangle through its `UiGlobalTransform`. `ui.wgsl` blends the edge
with `saturate(0.5 - distance)`, where `distance` is the signed distance to
the shape in node units. Inside the quad the blend runs from distance −0.5
to 0; the half from 0 to +0.5 lies outside the quad and is never drawn. A
flat edge on a pixel border loses nothing. A turned edge cuts pixels at
their centres: those inside get 50–100 %, those outside 0 %. That is the
stair. The UI pass renders without MSAA, so nothing else smooths it.

## Options considered

| Option | Result | Rejected because |
|---|---|---|
| Render each zone to a texture, draw it warped | Exact | Bevy UI picking does not reach nodes of an image target, so hit-testing (a visor requirement) breaks; the per-slot arc needs a piecewise inverse map |
| Replace Bevy's `ui.wgsl` | Exact | The vertex stage has no local-to-screen Jacobian to grow the quad; overwriting an embedded engine shader is fragile |
| Enlarge `ComputedNode` | — | Changes layout and hit-testing |
| **Rewrite extracted items** (chosen) | Whole edge blended | Uses public render-world types of `bevy_ui_render` 0.18 |

## Chosen design

`ExtractedUiNodes` and its items are public. After all of Bevy's UI
extraction (`ExtractSchedule`, after `RenderUiSystems::ExtractDebug`, the
last set of Bevy's chain), `smooth_visor_edges` rewrites the items of the
nodes the visor turned or scaled:

- **Background** (`NodeType::Rect`, untextured): the shape is "rect inset by
  the border insets". Grow `rect` by `m` on each side and add `m` to every
  inset and to every non-zero corner radius (`sd_inset_rounded_box` removes
  the inset from the radius). Same shape, now `m` inside the quad, so its
  whole blend is drawn. `m` is one screen pixel in node units:
  `1 / min(|x axis|, |y axis|)` of the transform.
- **Square border** (`NodeType::Border`, all radii zero): the ring cannot be
  inset that way (its outer edge is the rectangle). It is replaced by up to
  four background strips, one per flagged side, each grown as above and
  placed with `transform × translation(strip centre)`: top and bottom span
  the width, left and right the height between them. The original item stays
  with a transparent colour. Strips do not overlap, so translucent borders
  keep their alpha; where two strips meet at a corner each blends its own
  edge, which can lighten a pixel or two at a turned corner.
- Textured items, rounded borders and glyphs are left alone.

The set of nodes comes from the main world: `apply_visor_transforms`
(`PostUpdate`, `UiSystems::PostLayout`, unchanged position) now records every
node whose drawn transform turns or scales into `VisorDrawnNodes`, and the
extraction reads it with `Extract<Option<Res<..>>>`. A node only moved
(never in the current maps, but cheap to exclude) is not recorded, so the
flat mode and the neutral visor never reach the rewrite.

Text: `sample_font_atlases_linearly` (`Last`, after text layout in
`PostUpdate` has created any new atlas) sets `ImageSampler::linear()` on the
atlases of `FontAtlasSet` whose key is not `FontSmoothing::None` and whose
sampler is `ImageSampler::Default`, and remembers them; when
`VisorDrawnNodes` is empty it gives them `ImageSampler::Default` back. An
atlas with a sampler of its own is never touched. The atlases are shared by
all text, so flat text (menus) also samples linearly while the visor turns
something; at 1:1 glyph placement the result is the same texel.

## Plugin wiring

`register_visor` (called once by any HUD plugin) adds the private
`VisorSmoothingPlugin`. Its `build` adds the main-world resource and system;
its `finish` adds the extraction system only when a `RenderApp` with
`ExtractedUiNodes` exists, so headless apps and tests are unaffected.

`place_hotbar` runs in `PostUpdate` before `fit_hotbar` and
`update_hotbar_selection` (same chain, before `UiSystems::Prepare`); the
spawn also reads the resource so the first frame is already placed.

## Feature

The crate enables Bevy's `bevy_ui_render` (it was enabled by every game that
draws UI). It adds compile time only for a consumer that renders no UI.
