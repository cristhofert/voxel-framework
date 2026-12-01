# Design

## Two gates

A published game must not open a port. The capability is therefore behind a
cargo feature (nothing is compiled without it, and `bevy_remote` is not even a
dependency) and behind an explicit constructor: `AutomationPlugin::enabled`.
`disabled()` exists so a game can add the plugin unconditionally and decide at
run time; it returns from `build` before touching the app.

The framework does not look at `std::env::args` or environment variables.
An environment variable was the first proposal and the maintainer rejected it:
enabling by code keeps the decision in the game, consistent with how the
examples already read `--world`. The example shows the pattern with its own
`--automation <script.json>` flag.

## Bevy Remote Protocol, with our own methods

BRP gives a tested JSON-RPC server, loopback by default, and generic
inspection of reflected components for free. The framework's types are not
reflected, so its state and commands are exposed as three custom methods
instead. They are registered through the public `RemoteMethods` resource after
`RemotePlugin` is added, which also works when the game added `RemotePlugin`
itself.

The address is set explicitly to `Ipv4Addr::LOCALHOST` rather than relying on
the default.

## One executor for scripts and remote calls

Both feed the same `AutomationStep` values to one exclusive system in
`PreUpdate`, ordered after `InputSystems` and `UiSystems::Focus`. That position
is what makes simulated input behave like real input:

- A key pressed there is `just_pressed` for this frame's `Update` systems and
  is cleared normally on the next frame.
- Bevy's `ui_focus_system` recomputes `Interaction` from the cursor every
  frame. Writing `Pressed` after it means the menus' `Changed<Interaction>`
  handlers see the press; the plugin resets it on the next frame.

Remote handlers run at the end of the frame, where a key press would be wiped
before any system read it. They therefore only queue; the executor applies the
queue next frame. That is also why waits are rejected remotely: there is no
response to hold open, and the client can poll `voxel.status`.

## UI elements without touching the UI modules

The maintainer chose to leave the framework's UI modules unchanged for now, so
elements are found through what Bevy already has: `Button`, `Text`,
`Interaction`, `ComputedNode`, `UiGlobalTransform`, `InheritedVisibility`. A
target is a text, an `AutomationId` or an entity number.

Text is a weak handle. The first demo script waited for a button called
"Back"; the framework labels it "< Back", and the step timed out. Ambiguity is
treated as an error for the same reason: the settings menu has eight arrows
with two distinct labels, and pressing "the first match" would be a silent
wrong answer. `AutomationId` is the durable handle and is compiled without the
feature so a game can tag its UI with no `cfg`. Tagging the framework's own UI
is left as a separate change.

## Camera

The camera is moved by writing the transform of the root of the `Camera3d`
hierarchy, which is the player entity in the stock setup. `ViewerPosition` is
written too: the player systems only update it while input is active, and a
window launched by a script is usually not focused, so without it terrain
would not stream around a teleported camera.

## Failure is loud

A script is only useful unattended if failure is visible. A failed step stops
the script, records the step and message in `report.json`, logs it, and asks
for `AppExit::error()`. Bevy only turns that into a process status if `main`
returns the value of `App::run`; the example was changed accordingly and the
docs say so, because the first demo run failed and still exited with 0.

## Output names

Screenshots and lists are written under one directory with names limited to a
safe character set, so a script (or a remote client) cannot write elsewhere.

## Known limits

- Screenshots need a window and a GPU.
- Held movement keys do nothing in an unfocused window, as in normal play.
- No simulated mouse, no branching in scripts.
- The framework's own UI has no `AutomationId` yet.
