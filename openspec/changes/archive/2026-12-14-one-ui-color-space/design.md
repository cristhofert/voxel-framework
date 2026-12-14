# Design — `one-ui-color-space`

## Decision: sRGB arrays, not `Color`

The owner chose to keep `[f32; 4]` and make it sRGB everywhere (2026-12-13).

- sRGB is what most of the UI already reads, and what `VoxelType::color` and
  `ItemIconPalette` use since #85, so a game passes the same array to blocks,
  icons and UI.
- `HudTheme` and `HudStyleOverride` derive `Serialize` / `Deserialize` for
  snapshots. `Color` would need `bevy_color/serialize` and would change the
  serialized shape; arrays keep both.
- It is source-compatible: no field changes type, only the HUD changes how it
  reads values.

## Implementation

- `src/ui/hud.rs`: `color_from_array` uses `Color::srgba`. It is the only
  place HUD colors become Bevy colors, so text, background, bar fill, bar
  track, segments and root backgrounds all follow.
- `HudTheme::default().foreground_color` becomes the sRGB encoding of linear
  `[0.2, 0.8, 1.0, 1.0]`, rounded to four decimals:
  `[0.4845, 0.9063, 1.0, 1.0]`. White and black (with any alpha) are the same
  in both spaces.
- Docs: every color field of the types in the delta says "sRGB", and the
  "linear sRGB" wording goes.

No system, schedule or plugin change. No generic-type implications.
