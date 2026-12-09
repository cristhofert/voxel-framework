# Hotbar icons next to the terrain of the same voxel — verification

Issue #149. Since 0.13.5 (#85), `ItemIconPalette::register_voxel` and the
mesher both read `VoxelType::color` as sRGB. The change was tested, but an
icon had never been looked at next to the terrain of its voxel in a window.

Date: 2026-12-08. Code: `dev` at `b370861` (0.13.11) plus the new
`hotbar_terrain` example of this pull request, which adds no framework code.
Machine: Linux, X11, NVIDIA GTX 1050 Ti, Vulkan, window 1280×720.

## Result

The icons show exactly the voxel colors, and so does the terrain once the
scene adds nothing of its own: with an unlit terrain material and the
camera's tonemapping off, every icon and its terrain column have the same
pixel value, for the dark `Rock` and the saturated `RareMineral` alike.

With the defaults a game gets, the terrain does **not** show the same color
as its icon, and this is expected rather than a defect: the 3D scene is lit
and tonemapped, and Bevy draws the UI after tonemapping, untouched. A game
that wants the icon and the terrain to look alike under its own lighting
must choose the icon color itself with `ItemIconPalette::register`.

## Pixels

Values read from the screenshots in the middle of each terrain column
(y = 300) and of each icon (y = 679). "Voxel color" is `VoxelType::color`
of `DefaultVoxel` times 255.

| Voxel | Voxel color | Icon (all runs) | Terrain, unlit, no tonemapping | Terrain, unlit, default tonemapping | Terrain, lit, default tonemapping | Terrain, lit, no tonemapping |
|---|---|---|---|---|---|---|
| `Rock` (dark) | 89, 76, 71 | 89, 76, 71 | 89, 77, 71 | 90, 78, 72 | 133, 117, 109 | 139, 121, 113 |
| `IronOre` | 140, 89, 51 | 140, 89, 51 | 140, 89, 51 | 136, 88, 52 | 187, 127, 82 | 216, 140, 83 |
| `SiliconCrystal` | 102, 128, 204 | 102, 128, 204 | 102, 128, 204 | 97, 120, 180 | 137, 164, 226 | 158, 197, 255 |
| `RareMineral` (saturated) | 51, 217, 153 | 51, 217, 153 | 51, 217, 153 | 69, 177, 130 | 116, 215, 168 | 84, 255, 234 |

- **Icons**: equal to the voxel color in all four runs. `register_voxel`
  gives the UI the sRGB value unchanged.
- **Unlit, no tonemapping**: the terrain equals the voxel color within one
  step (the green of `Rock`, 77 for 76, from Bevy's deband dithering). The
  mesher's conversion to linear and the sRGB output undo each other.
- **Default tonemapping** (TonyMcMapface): pulls saturated colors toward
  grey. `RareMineral` loses the most: green 217 becomes 177. Dark, low
  saturation colors barely move.
- **Lit**: the directional light of the example (8000 lux, from the camera)
  brightens every column. Without tonemapping the brightest channels clip
  at 255.

## Captures

The bottom of each screenshot, where the hotbar sits over the wall. Slots,
left to right: Rock Fragment, Iron Ore, Crystal, Rare Mineral, each
registered with `register_voxel` on the voxel of the column behind it in
the same order.

Unlit, no tonemapping: each icon disappears into its own column.

![Unlit terrain without tonemapping](hotbar-terrain/unlit-none.png)

Lit, default tonemapping, as a game draws it by default: the terrain is
brighter than its icon.

![Lit terrain with default tonemapping](hotbar-terrain/lit.png)

Unlit with default tonemapping, and lit without tonemapping:

![Unlit terrain with default tonemapping](hotbar-terrain/unlit.png)

![Lit terrain without tonemapping](hotbar-terrain/lit-none.png)

## How it was run

`examples/hotbar_terrain.rs` builds a one-voxel-thick wall of four
`DefaultVoxel` columns facing the camera and a hotbar holding one item per
voxel. `--unlit` registers an unlit white `StandardMaterial` for
`TerrainMaterialId::DEFAULT`; `--no-tonemapping` puts `Tonemapping::None`
on the camera. The automation script waits for `world_ready`, 60 more
frames, then takes the screenshot.

```sh
cargo run --example hotbar_terrain --features automation -- \
    --automation examples/automation/hotbar_terrain.json [--unlit] [--no-tonemapping]
```

All four runs ended with `ok: true` in `automation/report.json`. The pixels
were read with Pillow from the full screenshots; the captures above are
1000×200 crops of them.

## Not checked

- Other GPUs, backends and HDR output.
- The texture-array path (`ChunkTextureArray`): its shader multiplies the
  texture by the vertex color, so the terrain shows the texture, not the
  voxel color alone.
- Drops: they read the same color, but were not captured here.
