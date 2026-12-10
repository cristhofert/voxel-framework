# Render distance: a saved odd count and `minetest`, in a window

Two things the archive reports of 0.14.0 list under "Never verified":

- a start with a saved odd count (for example 9) in a window
  (`openspec/changes/archive/2026-12-09-render-distance-display/archive-report.md`);
- `minetest`, whose configured load distance is 150 world units as well
  (same report).

Looked at on 2026-12-10, on the code of 0.14.0 (`dev` at `78e3e46`), Linux,
X11, NVIDIA GTX 1050 Ti, window of 1280×720 at scale 1.

## How to repeat it

`examples/automation/render_distance_saved.json` opens the settings screen,
waits for `settings.render_distance.value` to read `9 chunks`, saves
`render-distance-saved.png` and `render-distance-saved-ui.json`, goes back
and quits. It presses no arrow.

A start with a saved 9, through `SettingsPlugin`:

```sh
rm -rf worlds/saved_nine && mkdir -p worlds/saved_nine
cat > worlds/saved_nine/settings.json <<'JSON'
{ "custom": {}, "fov_degrees": 90.0, "render_distance_chunks": 9,
  "sensitivity_pct": 100, "sfx_volume": 1.0 }
JSON
cargo run --example basic_world --features automation -- \
    --world saved_nine --game-settings \
    --automation examples/automation/render_distance_saved.json
```

`minetest`, first start and then a second start with what it saved:

```sh
rm -rf worlds/minetest
cargo run --example minetest --features automation -- \
    --automation examples/automation/render_distance_saved.json
cargo run --example minetest --features automation -- \
    --automation examples/automation/render_distance_saved.json
```

## Result

All three runs ended with exit status 0 and `report.json` `ok: true`, 12
steps each.

| Run | Render Distance row | `settings.json` afterwards |
|---|---|---|
| `basic_world`, saved 9 | `9 chunks` | `render_distance_chunks: 9`, plus the two options of `--game-settings` at their defaults |
| `minetest`, first start | `9 chunks` | `render_distance_chunks: 9`, written by the example |
| `minetest`, second start | `9 chunks` | unchanged |

In the three screenshots the value is on one line, centered between its
arrows, and the arrows of every row are in one column. Nothing overlaps. The
crosshair is not drawn over the menu.

`worlds/saved_nine/world.json` and `worlds/minetest/world.json` record a load
distance of 150 and an unload distance of 200 after the runs.

## Not shown by a window

The settings screen reads `9 chunks` for a load distance of 144 and of 150
world units alike, so these runs do not show which of the two was in effect
after the start. That a saved 9 keeps a configured 150 (#163) is shown by the
tests of `SettingsPlugin`, not by this record. `WorldConfig` is not reflected,
so the remote endpoint cannot read it either.

## Found on the way

- `minetest` and `basic_world` without `--game-settings` do not use
  `SettingsPlugin`. They keep their own copy of the logic #163 fixed in the
  framework: on start they set the load distance to the saved count times 16
  and the unload distance to that plus 32. With the 150 units of
  `examples/minetest.toml`, the second start runs with 144 and 176 instead of
  150 and 200. Seen in the source (`examples/minetest.rs`, "Apply persisted
  settings"), not in a window, for the reason above. Filed as #167.
- `minetest` drew `Mirando: ▯` in the top right corner: a label in Spanish
  whose dash has no glyph in the font. The label stays drawn over the pause
  menu and the settings screen. The text is fixed in its own pull request;
  the label over the menus is #168.
