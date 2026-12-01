# Design

## A new mode, not a new `SkyboxConfig`

The request suggests replacing the modes with a flat
`SkyboxConfig { background, layers }`. `SkyboxConfig { mode }` has a public
field and is built with struct literals by games and by
`WorldConfig::build_skybox_config`, so changing its shape breaks all of them.
The static sky is instead `SkyboxMode::Static(StaticSkyConfig)`. The starfield
stays the default and its code path is not touched, so its output cannot
change. The request's `SkyboxConfig::starfield()` preset becomes
`StaticSkyConfig::from_starfield(&StarfieldConfig)`, for games that want the
starfield as a first layer of their own sky. A new enum variant can break a
downstream exhaustive `match`; that is accepted for a 0.x release.

## Layout is pure

`generate_sky_layer(layer, layer_index, seed, radius) -> Vec<SkyFigure>` holds
all placement, size, color and group decisions. Randomness is
`noise::hash3(figure, layer_index, channel, seed)`, one channel per attribute,
so attributes are independent and layers sharing a seed differ. The spawn code
only turns `SkyFigure`s into entities. Tests run on the function, headless.

Height along the region axis is linear in a fraction (`i / count` for `Even`,
a hash for `Scattered`), which is uniform by area on a sphere. `Even` uses the
same golden-angle spiral, with the same expression order, as the starfield, so
the preset reproduces its positions.

## One region type

Band and patch are the same thing around different axes: an elevation interval
relative to an axis. `SkyRegion { axis, min_elevation, max_elevation }` covers
the full sphere, a horizontal band and a circular cap with one code path; the
layout is generated around `+Y` and rotated onto the axis.

## Animation by material groups

Per-figure brightness needs a per-figure material, which defeats batching for
large layers. Figures are split into `groups`; each (color, group) pair has
one unlit `StandardMaterial` with its own period and phase. A system rewrites
`base_color` of those materials each frame. The material count is
`colors × groups` whatever the figure count; a layer without animation has one
material per color. Time is read as `f64` and reduced to a cycle fraction
before the cosine, so precision does not degrade in long sessions. The system
runs only while the private `SkyTwinkleMaterials` resource exists.

## Fixed distance from the viewer

The starfield sits on the world origin. The request asks for a fixed distance
from the viewer, so the static sky root gets `SkyFollowViewer` (default on)
and a `PostUpdate` system, before transform propagation, copies
`ViewerPosition` into its translation. The framework does not discover
cameras; `ViewerPosition` is already the game-published viewer. Without that
resource the sky stays on the origin. The preset turns following off to match
the starfield.

## Shapes

Built-in meshes are unit-sized and scaled per figure, so a layer shares one
mesh. `Quad` is a `Rectangle` facing local `+Z`; with `FaceCenter` it faces a
viewer at the sky center, which is the "camera-facing" case without a
per-frame billboard system. `Diamond` is an octahedron built by
`sky_diamond_mesh`, readable from any direction. `Mesh(Handle<Mesh>)` takes a
game mesh. Figures get `NotShadowCaster`. Colors with alpha below one use
`AlphaMode::Blend`.

## Known limits

- The sky is built once at `Startup`; changing `SkyboxConfig` later does not
  rebuild it (same as the existing modes).
- `DayCyclePlugin` also writes `ClearColor`; with both active the day cycle
  wins the background.
- `world.toml` cannot describe a static sky; games insert `SkyboxConfig` in
  code.
