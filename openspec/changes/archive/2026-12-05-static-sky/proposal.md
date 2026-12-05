# Static sky: a background color and layers of figures

Request #26: the skybox offers two fixed modes. `SkyboxMode::Starfield` forces
a black background and spawns every star from one mesh and one material;
`SkyboxMode::Color` is a solid color with no geometry. A game cannot describe
its own sky: a background color of its choice plus several sets of figures,
each with its own shape, size, colors and count.

Scope:

- `SkyboxMode::Static(StaticSkyConfig)`: a third mode next to the existing two.
- `StaticSkyConfig { background, radius, seed, follow_viewer, layers }`, with
  `StaticSkyConfig::color` and `StaticSkyConfig::from_starfield`.
- `SkyLayer { shape, count, size, colors, placement, region, orientation,
  animation }` and its parts: `SkyShape` (`Cube`, `Quad`, `Diamond`, `Mesh`),
  `SkyRange`, `SkyPlacement` (`Even`, `Scattered`), `SkyRegion` (full sphere,
  band, cap), `SkyOrientation` (`FaceCenter`, `WorldAligned`), `SkyTwinkle`.
- Pure layout functions seeded with `noise::hash3`: `generate_sky_layer`,
  `generate_sky_layout`, `pick_weighted_index`, `sky_twinkle_timing`,
  `sky_brightness`, plus `sky_diamond_mesh` and the `SkyFigure` result type.
- `SkyFollowViewer` marker: the sky root follows `ViewerPosition`.
- Out of scope: replacing `SkyboxConfig { mode }` with the flat
  `SkyboxConfig { background, layers }` shape the request suggests (it would
  break every existing struct literal); a `[skybox]` TOML form of the static
  sky (`world.toml` keeps `"starfield"` and `"color"`); textures on figures;
  rebuilding the sky when `SkyboxConfig` changes at runtime; day cycles.

Consumer impact: additive for games that build `SkyboxConfig`. The default is
still the 800-star starfield and the `Starfield` and `Color` paths are
untouched. `SkyboxMode` gains a variant, so a downstream exhaustive `match` on
it needs a new arm. `SkyboxPlugin` registers two more systems that do nothing
outside the static mode.

Affected modules: `src/skybox/mod.rs`, `src/skybox/static_sky.rs` (new),
`src/prelude.rs`.

Rollback: revert the change, or do not select `SkyboxMode::Static`.

Substantial because it adds public types and a skybox mode. SDD files are
maintained directly because the referenced SDD skills are not installed in
this environment.
