# UI — delta for `issue-38-crosshair-shape-and-target`

Adds crosshair requirements to the `ui` capability. Existing requirements are
unchanged.

### Requirement: Crosshair defaults
`CrosshairPlugin` MUST initialize `CrosshairStyles` and `CrosshairTarget` without replacing resources the game inserted earlier. `CrosshairStyles::default()` MUST have no `idle` and no `targeting` style, `CrosshairTarget::default()` MUST be `Idle`, and `CrosshairStyle::default()` MUST be a cross with the default measures and color of `CrosshairConfig`. With the default styles the crosshair MUST be the same entities as before this change, in both states: a full-screen root and four arm nodes positioned from `CrosshairConfig`. When `CrosshairConfig::visible` is `false` at startup, no crosshair entity MUST be spawned in any state.

#### Scenario: Defaults
- GIVEN the plugin and no crosshair resource inserted by the game
- WHEN a frame runs
- THEN five crosshair nodes MUST exist, and the arms MUST have the sizes and offsets the previous code produced

#### Scenario: State change without styles
- GIVEN the default styles
- WHEN `CrosshairTarget` becomes `Targeting`
- THEN the same four arm entities MUST remain

#### Scenario: Resources inserted by the game
- GIVEN styles, a target and a reach inserted before the plugins are added
- WHEN the app is built
- THEN the three resources MUST keep the game's values

#### Scenario: Hidden crosshair
- GIVEN `visible` set to `false` and both styles set
- WHEN the state changes
- THEN no crosshair entity MUST exist

### Requirement: Crosshair style per state
The style to draw MUST be `idle` while the state is `Idle`, and `targeting` while it is `Targeting`, falling back to `idle` when `targeting` is `None`. A state left without a style MUST draw the classic cross from `CrosshairConfig`. The crosshair MUST be redrawn when `CrosshairStyles` or `CrosshairTarget` changes and the resulting look differs from the one on screen, and MUST NOT be rebuilt otherwise.

#### Scenario: Two styles
- GIVEN an idle dot and a targeting diamond
- WHEN the state goes `Idle`, `Targeting`, `Targeting`, `Idle`
- THEN the dot, the diamond, the same diamond entity and the dot MUST be shown in turn

#### Scenario: Targeting style only
- GIVEN no idle style and a targeting cross style
- WHEN the state becomes `Targeting` and then `Idle`
- THEN the styled cross MUST replace the four classic arms and the four classic arms MUST come back

#### Scenario: Styles changed at runtime
- GIVEN a running app with the default styles
- WHEN an idle style is set
- THEN after one frame the classic arms MUST be replaced by that style

### Requirement: Crosshair shapes
A styled shape MUST be a single child of the centering root. `Cross` MUST be a square of side `2 × (gap + size)` holding four arms of length `size` and width `thickness` that start `gap` from its center. `Dot` MUST be a filled node of diameter `size` with fully rounded corners. `Diamond` MUST be an outlined square rotated 45 degrees whose corner-to-corner width is `size` and whose outline is `thickness`, at most half its side. `Image` MUST be a square of side `size` showing the handle tinted with the style's color. Measures that are negative or not finite MUST count as zero.

#### Scenario: Cross geometry
- GIVEN a cross style with size 10, gap 3 and thickness 2
- WHEN its layout is computed
- THEN the square MUST be 26 wide and each arm MUST start 3 from the center

#### Scenario: Invalid measures
- GIVEN non-finite or negative measures
- WHEN a layout is computed
- THEN every length MUST be zero

#### Scenario: Image
- GIVEN an idle image style with a tint
- WHEN it is drawn
- THEN one node of the configured side MUST carry the handle and the tint

### Requirement: Published target state
`CrosshairTarget` MUST be a public resource that the framework only writes through `crosshair_target_system`. `CrosshairPlugin` and `CrosshairTargetPlugin<V>` MUST order `CrosshairSystems::Publish` before `CrosshairSystems::Render` in `Update`, and the crosshair MUST be redrawn in `Render`.

#### Scenario: Same-frame update
- GIVEN the adapter, both styles and a minable voxel in reach
- WHEN the first frame runs
- THEN the targeting style MUST be on screen at the end of that frame

### Requirement: Raycast adapter
`CrosshairTargetPlugin<V>` MUST be opt-in and MUST NOT be added by `UiPlugin` or a convenience bundle. It MUST initialize `CrosshairReach` (default `6.0`) and `CrosshairTarget`. Each frame, `crosshair_target_system` MUST set `Targeting` when the first solid voxel along the forward direction of the single `Camera3d`, within `CrosshairReach::max_distance`, has a `mining_level` not greater than `ToolStats::tool_level`, and `Idle` otherwise. A missing `ToolStats` MUST count as level `0`. Without exactly one `Camera3d`, without a `ChunkManager`, or with a reach that is not finite and positive, the state MUST be `Idle`. The resource MUST be marked as changed only when the state changes.

#### Scenario: Reach
- GIVEN a minable voxel three units in front of the camera
- WHEN the reach is 6, then 2, then not a number
- THEN the state MUST be `Targeting`, `Idle` and `Idle`

#### Scenario: Tool level
- GIVEN a voxel of mining level 2 in reach
- WHEN there is no `ToolStats`, then tool level 1, then tool level 2
- THEN the state MUST be `Idle`, `Idle` and `Targeting`

#### Scenario: Nothing to point at
- GIVEN a state of `Targeting` and either an empty view or no camera
- WHEN a frame runs
- THEN the state MUST be `Idle`

#### Scenario: Stable state
- GIVEN a voxel in reach for three frames
- WHEN a system counts the frames in which the resource is changed
- THEN it MUST count one
