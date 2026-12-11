# Automation — delta for `automation-mouse-input`

Adds requirements for mouse buttons and the mouse wheel to the `automation`
capability. It **modifies** the existing requirement "Isolation": the plugin
may also write the mouse button input and `MouseWheel` messages. The other
existing requirements are unchanged.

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

### Requirement: Isolation (modified)

The plugin MUST only write Bevy keyboard and mouse button input, `MouseWheel`
messages, the `Interaction` of an activated element, the camera transform and
`ViewerPosition`, and MUST only read `WorldLoadingState` among framework
state. It MUST NOT change the behavior of other plugins.

#### Scenario: Nothing written without mouse steps

- GIVEN a script without `mouse_button` or `scroll` steps
- WHEN it runs to the end
- THEN no mouse button MUST be pressed and no `MouseWheel` message MUST have been written by the plugin
