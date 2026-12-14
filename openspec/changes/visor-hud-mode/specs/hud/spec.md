# HUD — delta for `visor-hud-mode`

Adds requirements for an opt-in perspective ("visor") HUD mode to the `hud`
capability. Existing requirements are unchanged.

### Requirement: Flat mode is the default and unchanged

`HudMode` MUST default to `Flat`. In `Flat` mode, and in `Visor` mode with a
neutral configuration (`VisorHudConfig::default()`), the framework MUST NOT
modify any HUD node: every `UiGlobalTransform`, background colour and the
hotbar gap MUST equal those of an app that never inserted `HudMode`.

#### Scenario: No mode set
- GIVEN an app with the hotbar, the retained HUD and pickup notifications and no `HudMode`
- WHEN frames are updated
- THEN every UI node transform MUST equal the transform computed by layout

#### Scenario: Default visor configuration
- GIVEN `HudMode::Visor(VisorHudConfig::default())`
- WHEN frames are updated
- THEN every UI node transform, background colour and the hotbar gap MUST equal those of the flat mode

### Requirement: Visor parameters

In `Visor` mode the framework MUST draw three zones in perspective, with the
eye at the viewport centre at `perspective` viewport widths: the bottom zone
(hotbar and held-item label) bent by `hotbar_curve` (each slot raised by
`hotbar_curve × slot size × d²`, `d` from −1 to 1, and rotated tangent to
that parabola) and then tilted by `hotbar_tilt_deg` around the bottom edge of
the row; the left and right zones turned by `side_tilt_deg` around the left
and right screen borders, the right mirroring the left. `slot_gap`, when set,
MUST set the gap between slots in slot sizes; `panel_backdrop_alpha`, when
set, MUST replace the alpha of side-panel backgrounds. Values outside the
documented ranges MUST be clamped and non-finite values MUST fall back to the
default.

#### Scenario: Curve raises or lowers the ends
- GIVEN a hotbar of 9 slots and `hotbar_curve = 0.5` (then `-0.5`)
- WHEN a frame is updated
- THEN the end slots MUST be drawn `0.5 × slot size` higher (lower) than the centre slot, rotated in opposite directions, and the centre slot MUST NOT move

#### Scenario: Tilt leans the hotbar back or forward
- GIVEN `hotbar_tilt_deg = 30` (then `-30`)
- WHEN a frame is updated
- THEN the held-item label MUST be drawn lower (higher) and smaller (larger) than in the flat mode, and points on the bottom edge of the row MUST NOT move

#### Scenario: Side tilt keeps the outer edge
- GIVEN `side_tilt_deg = 16` and HUD elements on a left and a right anchor
- WHEN a frame is updated
- THEN each side element MUST be drawn narrower and closer to its screen border, mirrored between the two sides, and the centre anchors MUST NOT move

#### Scenario: Out-of-range values
- GIVEN `hotbar_tilt_deg = 90`, `hotbar_curve = NaN`
- WHEN the configuration is used
- THEN the tilt MUST be 60 and the curve MUST be 0

### Requirement: Runtime changes and input

A change of `HudMode` MUST take effect on the next frame without respawning
HUD entities. Pointer hit-testing MUST hit HUD elements as drawn; keyboard and
wheel selection MUST be unaffected. Slots MUST NOT gain click selection.

#### Scenario: Change at runtime
- GIVEN a running app in `Flat` mode
- WHEN `HudMode` is set to a visor configuration and then back to `Flat`
- THEN the next frame MUST draw the visor transforms, the frame after the switch back MUST equal the flat transforms, and the HUD entities MUST be the same

#### Scenario: Pointer over a drawn slot
- GIVEN `hotbar_tilt_deg = 30`, `hotbar_curve = -0.5`
- WHEN Bevy's UI hit-testing runs at the drawn centre of each slot
- THEN it MUST return that slot

### Requirement: Configuration as data and player settings

`HudMode` and `VisorHudConfig` MUST be serde-serializable, with missing fields
taking their defaults. `register_visor_setting` MUST register an ordinary
custom setting and copy its value into the visor configuration whenever the
setting changes; in `Flat` mode it MUST NOT change the mode.

#### Scenario: Partial data entry
- GIVEN the data `{ "Visor": { "side_tilt_deg": 16.0 } }`
- WHEN it is deserialized into `HudMode`
- THEN the result MUST be a visor configuration with side tilt 16 and every other field at its default

#### Scenario: Setting drives a parameter
- GIVEN visor mode and a stepper bound to `VisorHudParam::HotbarTiltDeg`
- WHEN the setting value changes to 20
- THEN the visor configuration's hotbar tilt MUST be 20 on the next frame

### Requirement: Automation reports what is drawn

The automation `ui_list` rect of a node MUST be the axis-aligned bounding box
of the node as drawn.

#### Scenario: Tilted slot rect
- GIVEN visor mode with a hotbar tilt
- WHEN `ui_list` runs
- THEN each slot's rect MUST enclose its drawn corners and MUST equal the untransformed rect in flat mode
