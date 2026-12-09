# Options registered by the game: pressed, saved and loaded in a window

Request #150: options a game registers with `register_setting` are shown in
the settings screen and saved under `custom` in `settings.json` since 0.13.5
(#87). That was checked with unit tests only, and the window check of #128
pressed only the built-in rows
(`openspec/changes/archive/2026-12-08-builtin-automation-ids/archive-report.md`,
"Never verified").

Looked at on 2026-12-08, on the code of 0.13.11 (`dev` at `b370861`) plus
the example flag below, Linux, X11, NVIDIA GTX 1050 Ti, window of 1280×720
at scale 1.

## How to repeat it

`basic_world --game-settings` registers two options and keeps the settings
with `SettingsPlugin` instead of the example's own save system:

- `SettingDef::toggle("sun_shadows", "Sun shadows", true)`, which turns the
  shadows of the sun on and off;
- `SettingDef::stepper("flight_speed", "Flight speed", 8.0, 32.0, 4.0, 16.0)`,
  which sets the speed of the player.

A system of the example applies both on `SettingChanged`. Use a world of its
own so the saves of `basic_world` are not touched, and start without a
settings file:

```sh
rm -rf worlds/game_settings
cargo run --example basic_world --features automation -- \
    --world game_settings --game-settings \
    --automation examples/automation/game_settings_change.json
cargo run --example basic_world --features automation -- \
    --world game_settings --game-settings \
    --automation examples/automation/game_settings_check.json
```

The first script opens the settings screen, checks the defaults (`On`,
`16`), presses `settings.custom.sun_shadows.increase` once and
`settings.custom.flight_speed.increase` twice, waits for `Off` and `24`,
presses `settings.back` and quits from the pause menu. The second one, in a
new process, opens the settings screen and fails unless the two values read
`Off` and `24`. Both scripts wait for the values with `wait_until` on the
`.value` ids, so a wrong value fails the run instead of being left for the
screenshot.

## Result

Both runs ended with exit status 0 and `report.json` `ok: true`.

- `game-settings-defaults.png`: the four built-in rows, then `Sun shadows` with
  `On` and `Flight speed` with `16`, the same theme and columns as the rows
  above; the `< Back` button under them. Nothing overlaps.
- `game-settings-changed.png`: the same screen with `Off` and `24`. The
  arrows did not move when the values changed; in `ui_list` both rows keep
  their arrows at `x 638` and `x 811`.
- `worlds/game_settings/settings.json` after the first run:

  ```json
  {
    "custom": {
      "flight_speed": 24.0,
      "sun_shadows": false
    },
    "fov_degrees": 90.0,
    "render_distance_chunks": 9,
    "sensitivity_pct": 100,
    "sfx_volume": 1.0
  }
  ```

- `game-settings-reloaded.png`, second process: `Off` and `24` from the
  first frame the screen is open, at the same positions as before the
  restart.

## Seen on the way

Not a defect of the game-defined options and not changed here: the settings
screen shows `10 chunks` for the default load distance of 150 units (it
rounds an odd number of chunks up to an even one for display), while the
file saves `render_distance_chunks: 9`, which is what the load distance
really is. The two agree once the player presses an arrow of that row.

## Not checked

- The effect of the options in play: that the shadows disappear and that the
  player flies faster. The screenshots are of the menu only, and the window
  has no captured cursor, so the player does not move (see "Limits" in
  `docs/automation.md`).
- Another resolution, scale factor or platform.
