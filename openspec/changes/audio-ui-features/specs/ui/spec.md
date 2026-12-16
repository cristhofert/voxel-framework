# UI — delta for `audio-ui-features`

Adds a requirement on the `ui` Cargo feature to the `ui` capability.
Existing requirements are unchanged and apply when the `ui` feature is
enabled. The requirement "Automation names of the built-in UI" keeps
`AutomationId` available with every feature combination.

### Requirement: Built-in UI behind the `ui` feature
The crate MUST have a Cargo feature `ui`, enabled by default, that is the
only way the crate enables Bevy's `bevy_ui`, `bevy_ui_render`, `bevy_text`
and `bevy_sprite` features and its `ttf-parser` dependency. The module `ui`
and `CraftingUiPlugin` MUST exist only with it. The `automation` feature
MUST imply `ui`. `AutomationId`, `PausePlugin`, `PauseState`,
`SettingsPlugin`, the game-registered settings, `HotbarPlugin` and
`HotbarState` MUST exist without it.

`VoxelPlugin` MUST add `UiPlugin` only with `ui`; without it, `VoxelPlugin`
MUST still build an app with every other plugin it adds.

#### Scenario: Bundle without the UI
- GIVEN the crate built without the `ui` feature
- WHEN an app with `HeadlessPlugins` adds `VoxelPlugin::<DefaultVoxel>`
  and `PausePlugin` and runs one update
- THEN the update MUST succeed and `SfxConfig` MUST exist, and with the
  `items` feature `HotbarState` MUST exist

#### Scenario: No UI stack in the dependency graph
- GIVEN the crate built with `--no-default-features`
- WHEN its normal dependency graph is listed
- THEN it MUST NOT contain `bevy_ui`, `bevy_text`, `taffy` or `cosmic-text`
