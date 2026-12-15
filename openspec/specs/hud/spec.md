# HUD Specification

## Purpose

Define game-neutral retained HUD behavior for author-published values.

Source of truth: this file. Last updated by archive of `visor-placement-and-smooth-edges` on 2026-12-15.

## Requirements

### Requirement: Publication and registration

The system MUST publish generic typed values under `HudValueId` without domain or voxel-type dependencies. `HudRegistry` MUST reject duplicate `HudElementId` registration, offer explicit replacement, and provide keyed reads and membership consistent with content, stats, and effects registries.

#### Scenario: Publish and replace a value
- GIVEN a value exists under an id
- WHEN another compatible value is published under that id
- THEN keyed reads MUST return the replacement without game semantics

#### Scenario: Register a duplicate
- GIVEN an element id is registered
- WHEN registration and explicit replacement are attempted
- THEN registration MUST return a duplicate-id error and replacement MUST become readable

### Requirement: MVP presentations and safe inputs

Rust definitions MUST support text, continuous bar, icon, and bounded repeated segments. Bars MUST resolve a bounded proportion and segments a bounded count. Missing, mismatched, non-finite, invalid-range, or excessive values MUST NOT panic, MUST use a deterministic hidden or configured fallback, and SHOULD produce diagnostics.

#### Scenario: Resolve all presentations
- GIVEN valid definitions and compatible values for all four presentations
- WHEN presentation state is resolved
- THEN text, bar, icon, and segment state MUST match author data

#### Scenario: Resolve invalid data
- GIVEN a presentation receives missing or invalid data
- WHEN resolved or rendered
- THEN its safe state MUST be used and the application MUST continue

### Requirement: Retained reconciliation

The renderer MUST key entities by element identity, preserve identity across updates, mutate affected state, and MUST NOT rebuild unchanged trees each frame. Definition changes MUST reconcile without duplicate identities.

#### Scenario: Update retained state
- GIVEN an element registered during `Startup` is rendered with identity
- WHEN its value changes before the HUD update
- THEN identity MUST reflect the value in that update

#### Scenario: Process an unchanged frame
- GIVEN definitions and values are unchanged
- WHEN another update runs
- THEN element identities and child counts MUST remain unchanged

### Requirement: Placement and theme

Definitions MUST support nine screen anchors, pixel offsets, stack direction, stable ordering, a default theme, and narrow overrides. Equal-order elements MUST resolve deterministically.

#### Scenario: Resolve layout and style
- GIVEN elements share an anchor and some override theme values
- WHEN layout is resolved
- THEN offset, stack, deterministic order, defaults, and overrides MUST be applied

### Requirement: Independent composition

`VoxelHudPlugin` MUST initialize an empty HUD without gameplay plugins or default Cargo features. It MUST remain explicit, MUST NOT join `UiPlugin` or convenience bundles, and MUST coexist with other UI.

#### Scenario: Compose plugins
- GIVEN an app uses `VoxelHudPlugin` alone or alongside `UiPlugin`
- WHEN it starts with zero or more HUD definitions
- THEN it MUST initialize without domain prerequisites or replacing existing overlays

### Requirement: Deterministic inspection and headless tests

Registries and value sets MUST provide keyed reads and deterministic identity-ordered inspection; inspection MUST NOT imply persistence or configuration. Model behavior MUST be headless-testable, and renderer behavior testable through ECS state without screenshots or asset I/O.

#### Scenario: Verify headlessly
- GIVEN equivalent data inserted in different orders under `MinimalPlugins`
- WHEN inspection and updates are tested
- THEN inspection MUST match and state MUST be assertable without GPU, window, filesystem, or gameplay plugins

### Requirement: Consumer acceptance

Public exports, a neutral example, migration guidance, and 0.8.0 release notes MUST document registration, publication, updates, fallbacks, and composition. The example MUST check default and no-default-feature configurations.

#### Scenario: Follow the example
- GIVEN a consumer has no gameplay-domain plugins
- WHEN they follow the documentation
- THEN all four presentations MUST render and update without reserved ids or semantics

### Requirement: Conditional style

A definition MAY carry ordered style rules, each a `HudStyleOverride` and a
`HudStyleCondition`. A `Flag` condition MUST hold while its published `Bool`
value is `true`. A `RatioBelow` condition MUST hold while the clamped ratio
of its published `Scalar` value is strictly below the threshold, and a
`RatioAtLeast` condition while it is at or above it. The resolved style MUST
be the theme, overlaid by the base override, overlaid by every holding rule
in declaration order. Rule changes MUST follow published values without
replacing the definition, rebuilding the element tree or changing its
identity. A rule whose value is missing or of another kind MUST NOT apply,
MUST NOT panic and SHOULD produce a diagnostic with binding `Style`. A rule
with an invalid style or a non-finite threshold MUST be rejected at
registration.

#### Scenario: Warning color below a threshold
- GIVEN a bar bound to a scalar with a `RatioBelow` 0.2 rule that sets the foreground color
- WHEN the published ratio goes from 0.5 to 0.1 and back to 0.5
- THEN the bar fill MUST use the theme color, then the rule color, then the theme color, with the same entities

#### Scenario: State set by the game
- GIVEN a text element with a `Flag` rule that sets the text color
- WHEN the game publishes the flag `true` and then `false`
- THEN the text MUST use the rule color, then the base color

#### Scenario: Several rules
- GIVEN a base override and two holding rules that set the same field and different fields
- WHEN the style is resolved
- THEN the later rule MUST win for the shared field and each rule MUST keep its other fields

#### Scenario: Missing condition value
- GIVEN a rule whose value is not published, or is published with another kind
- WHEN the element is resolved
- THEN the element MUST be drawn with its base style and one diagnostic with binding `Style` MUST be emitted

#### Scenario: Invalid rule
- GIVEN a rule with a non-finite threshold or a negative size
- WHEN it is registered
- THEN registration MUST fail with an invalid-definition error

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

### Requirement: Hotbar placement

`HotbarPlacement` MUST set the distance in logical pixels from the bottom
edge of the window to the bottom of the hotbar's slot row; the held-item
label MUST move with the row. Without the resource the distance MUST be 16.
The resource MUST be read every frame and apply in both HUD modes. A
negative distance MUST count as 0 and a non-finite one as 16.

#### Scenario: Raised hotbar
- GIVEN `HotbarPlacement::new(120.0)` inserted while the game runs
- WHEN the next frame is updated
- THEN the hotbar root MUST be 120 logical pixels above the bottom edge

#### Scenario: Default and invalid values
- GIVEN no `HotbarPlacement`, then `HotbarPlacement::new(-5.0)`, then `HotbarPlacement::new(NaN)`
- WHEN frames are updated
- THEN the hotbar root MUST be at 16, 0 and 16 logical pixels

### Requirement: Smooth edges in perspective

For every node that `HudMode::Visor` draws turned or scaled, the framework
MUST draw untextured backgrounds and square borders with their whole outer
edge blended, at the same position and size as Bevy would draw them. While
any node is drawn in perspective, glyph atlases of smoothed fonts that use
the app's default sampler MUST be sampled linearly, and MUST get the default
sampler back once no node is drawn in perspective. Nodes that are not turned
or scaled, textured nodes and rounded borders MUST be drawn by Bevy
unchanged.

#### Scenario: Only nodes in perspective are smoothed
- GIVEN side panels turned by `side_tilt_deg = 16` and a hotbar with no tilt or curve
- WHEN a frame is updated
- THEN the side panels MUST be among the nodes to smooth, and the hotbar slots and label MUST NOT

#### Scenario: Same shape, edge inside the quad
- GIVEN a background of 50×20 with 2 px border insets
- WHEN it is smoothed with a margin of one pixel
- THEN its quad MUST be 52×22 and the drawn fill MUST still be 46×16

#### Scenario: Border strips
- GIVEN a square border with insets left 2, top 3, right 4, bottom 5 on a 50×50 node
- WHEN it is split into strips
- THEN the strips MUST lie inside the node and cover the border ring exactly once

## Non-goals

The HUD MUST NOT define game semantics, automatic stats/effects/content bridges, rules, interactions, a JSON/config DSL, a full stylesheet, or accessibility beyond supported Bevy basics. Authors MUST explicitly publish external-domain data.
