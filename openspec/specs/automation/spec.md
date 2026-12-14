# Automation Specification

## Purpose

Define the optional test-automation capability (`src/automation/`): how it is
enabled, what a script or a remote client can do, and what it must never do
when it is not asked for.

Source of truth: this file. Last updated by archive of `automation-mouse-input` on 2026-12-14.

## Requirements

### Requirement: Off unless asked for, twice

Everything except `AutomationId` MUST be compiled only with the `automation`
cargo feature. With the feature, `AutomationPlugin::disabled()` MUST add no
resource, system, plugin or network listener. The framework MUST NOT read
command-line arguments or environment variables to enable automation; only
`AutomationPlugin::enabled(config)` enables it. An enabled plugin without a
remote port MUST NOT add the remote plugins.

#### Scenario: Disabled plugin

- GIVEN an app with `AutomationPlugin::disabled()`
- WHEN the app is built and updated
- THEN no automation state and no remote plugin MUST exist

#### Scenario: Enabled without remote

- GIVEN `AutomationPlugin::enabled` with a default configuration
- WHEN the app is built
- THEN automation state MUST exist and no remote plugin MUST be added

### Requirement: Remote endpoint on loopback only

With `AutomationConfig::with_remote(port)` the plugin MUST serve the Bevy
Remote Protocol bound to `127.0.0.1` and MUST register `voxel.status`,
`voxel.ui_list` and `voxel.run`. `voxel.run` MUST accept one step or an array
of steps, MUST apply them on the next frame, and MUST reject `wait_frames` and
`wait_until` and malformed input with an invalid-params error without queueing
anything. A remote step that fails MUST NOT exit the app and MUST be reported
by `voxel.status`.

#### Scenario: Methods are registered

- GIVEN a configuration with a remote port
- WHEN the app is built
- THEN the three `voxel.*` methods MUST be known to the remote plugin

#### Scenario: Queued steps

- GIVEN a key step and a UI step sent with `voxel.run`
- WHEN the call returns and then one frame runs
- THEN nothing MUST have changed before the frame, and both MUST be applied in it

#### Scenario: Rejected input

- GIVEN no params, an unknown command, or a wait step
- WHEN `voxel.run` is called
- THEN it MUST return invalid params and the queue MUST stay empty

### Requirement: Script format

A script MUST be a JSON array of objects whose `do` field names the command.
Unknown commands and unknown fields MUST be rejected at load time. A script
MUST serialize back to JSON that parses to the same script. A script file that
cannot be read MUST produce a read error naming the path.

#### Scenario: Every step kind

- GIVEN a script using every command, condition and key action
- WHEN it is parsed
- THEN every step MUST be present with its fields and defaults (`timeout_frames` 600, `action` tap)

### Requirement: Script execution and exit status

Steps MUST run in order. `wait_frames` MUST let that many frames pass.
`wait_until` MUST be evaluated every frame and MUST fail after
`timeout_frames`. After a step that acts, the next step MUST run no earlier
than the following frame. A failing step MUST stop the script; later steps
MUST NOT run. When the script ends, a `report.json` with one entry per executed
step MUST be written to the output directory. With `exit_when_script_ends`
(default) the app MUST exit successfully after a clean run and with an error
status after a failure; `quit` MUST always exit successfully. With the option
off, a finished script MUST NOT exit the app.

#### Scenario: Clean run

- GIVEN a script that waits two frames and quits
- WHEN three frames run
- THEN the app MUST request a successful exit on the third and the report MUST say ok

#### Scenario: Failing step

- GIVEN a script whose first step names an unknown key and whose second presses another key
- WHEN one frame runs
- THEN the app MUST request an error exit, the report MUST carry the error, and the second key MUST NOT be pressed

#### Scenario: Timeout

- GIVEN a `wait_until` for a UI element that never appears, with a timeout of two frames
- WHEN three frames run
- THEN the app MUST request an error exit on the third

### Requirement: Keyboard input

`key` MUST accept `KeyCode` variant names and short forms. `tap` MUST press the
key for exactly one frame; `press` MUST hold it until a `release`. An unknown
key name MUST fail the step.

#### Scenario: Tap

- GIVEN a `key` step for Escape
- WHEN one frame runs, then another
- THEN Escape MUST be pressed and just-pressed in the first and not pressed in the second

### Requirement: UI inspection and activation

`ui_list` MUST report every button, every text node and every node tagged with
`AutomationId`, each with its entity, id, kind, text, whether it is
interactive, whether it is visible, and its rectangle in logical pixels. A
button's text MUST be its own or the text of its descendants. With a name the
list MUST also be saved as `<name>.json`.

`ui_activate` MUST set `Interaction::Pressed` on the single visible,
interactive element matching the target, for one frame. It MUST fail when no
such element matches, when more than one matches, or when the target is empty.
A target MUST match on every field that is set (`text`, `id`, `entity`).

`ui_visible` MUST hold while a visible element matches the target and
`ui_hidden` while none does.

#### Scenario: Activation by text and by id

- GIVEN a button labelled Resume and a button tagged `menu.quit`
- WHEN each is activated in turn
- THEN each MUST be pressed during exactly one frame

#### Scenario: Missing, ambiguous, hidden or passive targets

- GIVEN targets that match nothing, two buttons, a hidden button, or a plain label
- WHEN `ui_activate` runs
- THEN it MUST fail and say why

### Requirement: Camera

`camera_teleport` MUST move the 3D camera to the given position by writing the
transform of the camera, or of the root of its hierarchy when it is a child,
and MUST update `ViewerPosition` when that resource exists. `camera_look_at`
MUST turn the same transform toward the target. Both MUST fail without a 3D
camera, with non-finite values, or when the look target is the camera position.

#### Scenario: Camera under a parent

- GIVEN a camera that is a child of a rig entity
- WHEN it is teleported and then turned toward a point
- THEN the rig MUST be at the position and face the point, and `ViewerPosition` MUST match

### Requirement: Screenshots and output files

`screenshot` MUST request a capture of the primary window saved as
`<output_dir>/<name>.png`, and the script MUST NOT continue, and `quit` MUST
NOT exit, until requested captures are written. It MUST fail without a primary
window. File names for screenshots and lists MUST be limited to letters,
digits, `-`, `_` and `.`, and MUST NOT start with a dot, so output stays inside
the output directory.

#### Scenario: Unsafe names

- GIVEN names containing a path separator, a parent reference, a leading dot, or nothing
- WHEN `screenshot` runs
- THEN it MUST fail with an invalid-file-name error

### Requirement: Isolation
The plugin MUST only write Bevy keyboard and mouse button input, `MouseWheel`
messages, the `Interaction` of an activated element, the camera transform and
`ViewerPosition`, and MUST only read `WorldLoadingState` among framework
state. It MUST NOT change the behavior of other plugins.

#### Scenario: Nothing written without mouse steps

- GIVEN a script without `mouse_button` or `scroll` steps
- WHEN it runs to the end
- THEN no mouse button MUST be pressed and no `MouseWheel` message MUST have been written by the plugin

### Requirement: Mouse button input

`mouse_button` MUST accept the button names `left`, `right`, `middle`, `back`
and `forward`, and the same actions as `key`: `tap` (the default) MUST press
the button for exactly one frame; `press` MUST hold it until a `release`;
`release` MUST release it. An unknown button name MUST make the script fail to
load. The step MUST fail if the app has no mouse button input resource.

#### Scenario: Tap

- GIVEN a `mouse_button` step for `left`
- WHEN one frame runs, then another
- THEN the left button MUST be pressed and just-pressed in the first, and not pressed in the second

#### Scenario: Hold

- GIVEN a `mouse_button` step for `right` with `press`, two frames of waiting, then a `release`
- WHEN the frames run
- THEN the right button MUST be pressed in every frame until the `release` and not pressed after it

#### Scenario: Unknown button

- GIVEN a script with a `mouse_button` step for `wheel`
- WHEN the script is parsed
- THEN parsing MUST fail

### Requirement: Mouse wheel input

`scroll` MUST send exactly one `MouseWheel` message with unit `Line`, the
given `y`, `x` equal to zero and the primary window as its window, in the
frame the step runs. The step MUST fail if `y` is not finite or if there is no
primary window.

#### Scenario: One message

- GIVEN a `scroll` step with `y` of `-1` and an app with a primary window
- WHEN one frame runs
- THEN exactly one `MouseWheel` message with unit `Line`, `y` of `-1` and that window MUST be readable in that frame

#### Scenario: No window

- GIVEN a `scroll` step and an app without a primary window
- WHEN the step runs
- THEN the step MUST fail and the script MUST stop with an error
