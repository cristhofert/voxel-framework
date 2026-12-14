# Test automation and inspection

`AutomationPlugin` lets a program drive a running game and look at the result:
a test script, a CI job, or an AI agent that has to check a visual change
without a person watching the screen. It can press keys, press UI buttons,
move the camera, list what is on screen, save screenshots, and exit with a
status code.

It is off by default, twice:

1. The code is behind the **`automation` cargo feature**. Without it nothing
   is compiled, and `bevy_remote` is not a dependency.
2. Even when compiled in, the plugin does nothing unless the game adds it with
   **`AutomationPlugin::enabled(config)`**. The framework never reads the
   command line or the environment to turn it on.

A game built without the feature, or one that adds `AutomationPlugin::disabled()`,
opens no port and runs no automation system.

## Enabling it from a game

The game decides when automation is on, usually from a flag of its own:

```rust
use bevy::prelude::*;
use voxel_framework::prelude::*;

fn main() -> AppExit {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins);
    // ...the game's plugins...

    #[cfg(feature = "automation")]
    {
        // `--automation <script.json>` is the game's flag, not the framework's.
        let args: Vec<String> = std::env::args().collect();
        let script = args.windows(2).find(|w| w[0] == "--automation").map(|w| w[1].clone());
        app.add_plugins(match script {
            Some(path) => AutomationPlugin::enabled(
                AutomationConfig::default()
                    .with_script_file(path)
                    .expect("valid automation script"),
            ),
            None => AutomationPlugin::disabled(),
        });
    }

    app.run()
}
```

Return `app.run()` from `main` (`fn main() -> AppExit`). A failed script asks
the app to exit with an error, and that only reaches the shell as a non-zero
exit code if `main` returns it.

In the game's `Cargo.toml`, forward the feature:

```toml
[features]
automation = ["voxel-framework/automation"]
```

`AutomationConfig` options:

| Method | Effect |
|---|---|
| `with_script(script)` / `with_script_file(path)` | Steps to run from the first frame |
| `with_remote(port)` | Serve the remote endpoint on `127.0.0.1:port` |
| `with_output_dir(dir)` | Where screenshots, UI lists and the report go (default `./automation`) |
| `exit_when_script_ends` (field) | Exit when the script finishes or fails (default `true`) |

## Trying it with the bundled example

```sh
cargo run --example basic_world --features asteroid,automation -- \
    --automation examples/automation/pause_menu.json
```

The example waits for the world to load, opens the pause menu, enters the
settings submenu and exits by itself. It leaves in `./automation/`:

- `world.png`, `pause-menu.png`, `settings-menu.png`: screenshots.
- `pause-menu-ui.json`: the UI elements visible in the pause menu.
- `settings-menu-ui.json`: the same for the settings screen, hidden elements
  included (`"visible": false`).
- `report.json`: every step, whether it succeeded, and the error if one failed.

The `survival_terrain` example accepts the same two flags. Its player walks with
gravity instead of flying, and its log reports every damage and respawn of
the player, so it is the one to use for falls and landings.

## Scripts

A script is a JSON array of steps. Each step is an object whose `do` field
names the command. Unknown commands and unknown fields are rejected when the
script is loaded.

```json
[
  { "do": "wait_until", "condition": { "is": "world_ready" }, "timeout_frames": 3000 },
  { "do": "key", "key": "Escape" },
  { "do": "wait_until", "condition": { "is": "ui_visible", "target": { "id": "pause.resume" } } },
  { "do": "screenshot", "name": "pause-menu" },
  { "do": "ui_activate", "target": { "id": "pause.resume" } },
  { "do": "quit" }
]
```

| Step | Fields | What it does |
|---|---|---|
| `wait_frames` | `frames` | Lets the game run that many frames |
| `wait_until` | `condition`, `timeout_frames` (default 600) | Waits for a condition; fails on timeout |
| `key` | `key`, `action` (`tap` default, `press`, `release`) | Drives a keyboard key |
| `mouse_button` | `button` (`left`, `right`, `middle`, `back`, `forward`), `action` (`tap` default, `press`, `release`) | Drives a mouse button; the cursor does not move |
| `scroll` | `y` (lines; positive turns the wheel away from the user) | Sends one `MouseWheel` message for the primary window |
| `ui_activate` | `target` | Presses a UI element, as a click would |
| `ui_list` | `name` (optional) | Lists UI elements; with `name`, saves `<name>.json` |
| `camera_teleport` | `position: [x, y, z]` | Moves the camera (the `InteractionCamera` if there is one, else the first `Camera3d`) to a world position |
| `camera_look_at` | `target: [x, y, z]` | Turns the camera toward a world position |
| `screenshot` | `name` | Saves `<name>.png` of the primary window |
| `quit` | | Exits successfully |

Conditions for `wait_until`:

| `is` | Fields | Holds when |
|---|---|---|
| `world_ready` | | The initial region has loaded and meshed (`LoadingPlugin` required) |
| `ui_visible` | `target` | A visible UI element matches the target |
| `ui_hidden` | `target` | No visible UI element matches the target |

Rules worth knowing:

- **Steps that act take one frame.** After `key`, `mouse_button`, `scroll`,
  `ui_activate`, `camera_teleport`, `camera_look_at` and `ui_list` the next
  step runs on the following frame. A `screenshot` step waits until the file is written.
- **Wait for effects, do not guess.** A key press takes effect over the next
  frames (state transitions, UI spawn, layout). Use `wait_until` with
  `ui_visible` before a screenshot or a click instead of a fixed
  `wait_frames`.
- **A failed step stops the script.** The app exits with a non-zero status
  (see the note on `main` above) and `report.json` says which step failed and
  why.
- **File names** in `screenshot` and `ui_list` may contain letters, digits,
  `-`, `_` and `.` only, so a script cannot write outside the output directory.
- **Key names** are `KeyCode` names (`"KeyW"`, `"Digit1"`, `"Escape"`,
  `"ArrowUp"`, `"F3"`) or short forms (`"W"`, `"1"`, `"Esc"`, `"Up"`,
  `"Shift"`, `"Ctrl"`, `"Space"`, `"Enter"`, `"Tab"`).
- **Mouse buttons and the wheel** reach the systems that read
  `ButtonInput<MouseButton>` and `MessageReader<MouseWheel>`, such as the
  framework's mining, placement and hotbar input. To hold a button for a
  while, `press` it, `wait_frames`, then `release` it. A `scroll` is written
  after Bevy's input systems, so `AccumulatedMouseScroll` does not include it;
  a system that reads that resource instead of the messages does not see it.
  Both steps act on the input state only: they do not click whatever is under
  the cursor (use `ui_activate` for UI elements).

## Finding UI elements

A `target` selects an element by any of:

- `text`: the visible text. For a button, the text of its children.
- `id`: the element's `AutomationId`.
- `entity`: the number reported by `ui_list`.

All the fields that are set must match. `ui_activate` needs exactly one
visible, interactive match; if several elements share a text (for example the
`◀` and `▶` arrows of the settings menu), it fails and says how many matched.
Use an `id` (see [the names of the built-in UI](#names-of-the-built-in-ui)) or
the `entity` number from `ui_list` in that case.

Text is the weakest handle: a relabeled button breaks the script. Tag your own
UI with `AutomationId`, which is always available (no feature needed) and does
nothing by itself:

```rust
commands.spawn((Button, Text::new("Start"), AutomationId::new("main_menu.start")));
```

### Names of the built-in UI

The framework's own screens are tagged, so scripts can use these ids instead
of the visible text. They are stable: a rename is a breaking change for
scripts and is announced in the changelog.

| Screen | Element | Id |
|---|---|---|
| Pause menu | Overlay | `pause.menu` |
| Pause menu | Buttons | `pause.resume`, `pause.settings`, `pause.quit` |
| Settings | Overlay | `settings.menu` |
| Settings | Back button | `settings.back` |
| Settings | Built-in rows | `settings.<row>.decrease`, `settings.<row>.increase`, `settings.<row>.value`, where `<row>` is `fov`, `sfx_volume`, `render_distance` or `sensitivity` |
| Settings | Options the game registered | `settings.custom.<key>.decrease`, `.increase`, `.value`, with the key given to `SettingDef` |
| Hotbar | Root, slots (from 0) | `hotbar`, `hotbar.slot.<n>` |
| Hotbar (item content) | Selected item name | `hotbar.selected_name` |
| Hotbar (item content) | Symbol and count of a slot | `hotbar.slot.<n>.symbol`, `hotbar.slot.<n>.count` |
| Loading screen | Overlay, heading, status line | `loading.screen`, `loading.heading`, `loading.status` |
| Loading screen | Progress bar and its fill | `loading.bar`, `loading.bar.fill` |

The arrows are on the buttons, so `ui_activate` presses them; a `.value` id is
on the text that shows the current value, so a target with both `id` and
`text` checks it:

```json
{ "do": "ui_activate", "target": { "id": "settings.fov.increase" } },
{ "do": "wait_until", "condition": { "is": "ui_visible",
  "target": { "id": "settings.fov.value", "text": "95°" } } }
```

The retained HUD, the crosshair and the pickup notifications are not tagged:
the HUD only shows what the game registered, so the game names those
elements itself.

`ui_list` reports, for every button, text node and tagged node:

```json
{
  "entity": 4294966123,
  "id": "pause.resume",
  "kind": "button",
  "text": "Resume",
  "interactive": true,
  "visible": true,
  "rect": { "x": 500.0, "y": 321.0, "width": 280.0, "height": 52.0 }
}
```

`rect` is in logical pixels from the top-left corner of the window.

## Remote control

`with_remote(port)` serves the [Bevy Remote Protocol] over HTTP on
`127.0.0.1` only. The endpoint is never bound to another interface, and it is
not started unless the game asked for it. Besides Bevy's built-in methods it
has three of its own:

| Method | Params | Result |
|---|---|---|
| `voxel.status` | none | `frame`, script progress, pending screenshots, last error |
| `voxel.ui_list` | none | The same list as the `ui_list` step |
| `voxel.run` | One step, or an array of steps | `{ "queued": n, "frame": f }` |

```sh
curl -s -X POST http://127.0.0.1:15702 \
    -d '{"jsonrpc":"2.0","id":1,"method":"voxel.run","params":{"do":"key","key":"Escape"}}'
```

Steps sent with `voxel.run` are applied on the next frame. `wait_frames` and
`wait_until` are rejected: a client waits by polling `voxel.status` and
comparing `frame`. A step that fails does not exit the app; its message
appears in `last_error`.

Bevy's own methods (`world.query`, `world.get_components`, …) work for types
registered for reflection, which covers Bevy's components such as `Transform`.
The framework's own components are not reflected, so use the `voxel.*` methods
for those.

### Hovered and pressed buttons

No step hovers a button, and `ui_activate` releases its press on the next
frame, before a following `screenshot` step is captured. Bevy's own methods
reach both states:

1. Move the cursor over the button with `world.mutate_components` on the
   window entity: component `bevy_window::window::Window`, path
   `.internal.physical_cursor_position`, value `[x, y]` in physical pixels
   (the logical `rect` of `ui_list` times `resolution.scale_factor`). Bevy's
   UI focus system then marks the button `Hovered` every frame by itself.
2. With the cursor over it, `world.insert_components` of
   `{"bevy_ui::focus::Interaction": "Pressed"}` on the button. Bevy keeps a
   pressed button pressed until the mouse is released, which never happens
   here, so it stays pressed until its menu closes.

A button whose action closes its menu, such as the pause-menu buttons, is
drawn pressed for one frame. Send the press and a `voxel.run` screenshot at
the same time, on two connections, so both are applied before that frame.

`examples/automation/button_outlines.py` does all of this with
`basic_world --outlines`, which outlines the menu buttons in white, yellow
on hover and red when pressed. It checks the border color in every
screenshot:

```sh
cargo run --example basic_world --features asteroid,automation -- \
    --outlines --automation-remote 15702
python3 examples/automation/button_outlines.py
```

[Bevy Remote Protocol]: https://docs.rs/bevy_remote

## What the plugin touches

The plugin writes only: Bevy's keyboard and mouse button input, `MouseWheel`
messages, the `Interaction` of the UI element being pressed, the camera's `Transform` and, when present, the
framework's `ViewerPosition` so terrain streams around a teleported camera. It
reads `WorldLoadingState` for `world_ready`. It does not change the behavior of
any other plugin.

## Limits

- Screenshots need a real window and GPU. They do not work on a machine
  without a display.
- Player movement keys only act while the window is focused and the cursor is
  captured, as in normal play. A window started by a script is often not
  focused, so move the camera with `camera_teleport` instead of holding `W`.
  With `PlayerPlugin`, mining, placement and hotbar input
  (`GameplayInputSystems`) wait for the same condition, so a `mouse_button`,
  `scroll` or digit `key` step does nothing in such a window
  (`mouse_input.json` and the end of `input_while_paused.json` included).
  Gravity waits for the same condition: in such a window a grounded player
  does not fall, so a script alone cannot check a fall or a landing. The
  plugin does not fake that input. Give the window real focus and a real
  click from outside (on X11, `xdotool windowactivate` and a click in the
  window), check with Bevy's `world.query` on `CursorOptions` that
  `grab_mode` is `Locked`, then use `camera_teleport` to lift the player.
  `docs/verification/player-fall.md` records a run done this way with the
  `survival_terrain` example.
- There is one script per run and no branching. Use the remote endpoint for
  anything conditional.
- Mouse movement, the cursor position and clicks at screen coordinates are
  not simulated: `mouse_button` presses a button without a position. Hover
  and press a UI button through the remote endpoint instead (see "Hovered and
  pressed buttons").
