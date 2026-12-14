# UI — delta for `plugin-dependency-direction`

Modifies the requirements "Crosshair hidden while the pause menu is open",
"The file is written on request" (the message moves module) and the two
requirements added by `gameplay-input-paused` ("Gameplay input set",
"Gameplay input stops while the pause menu is open"): the run condition now
comes from `PausePlugin` and reads `PauseState`. Adds the pause menu
sub-state.

### Requirement: Pause menu screens are a sub-state of the pause
`PauseMenuPlugin` MUST add `PausePlugin` when it was not added, and MUST
register `PauseMenuState { Main, Settings }` as a sub-state that exists only
while `PauseState` is `Paused`, with `Main` as its default. Escape while
`Playing` MUST set `PauseState::Paused`, which MUST show the pause menu.
Resume, and Escape on the main screen, MUST set `PauseState::Playing`. The
Settings button MUST set `PauseMenuState::Settings` and Back MUST set
`PauseMenuState::Main`. The cursor MUST be released when `PauseState`
becomes `Paused`. Every automation id of the menu MUST be unchanged.

#### Scenario: Open, settings, back, resume
- GIVEN `PauseMenuPlugin` while playing
- WHEN Escape is pressed, Settings is activated, Back is activated and Resume is activated
- THEN `PauseState` MUST be `Paused` with `PauseMenuState::Main`, then `Paused` with `Settings`, then `Paused` with `Main`, then `Playing` with no `PauseMenuState`

### Requirement: Save request belongs to the settings
`SaveSettingsRequest` MUST be defined in the `settings` module. The pause
menu MUST write it when the player leaves the settings screen, and
`SettingsPlugin` and `PauseMenuPlugin` MUST both register it.

#### Scenario: Back writes the request
- GIVEN `PauseMenuPlugin` on the settings screen
- WHEN Back is activated
- THEN one `settings::SaveSettingsRequest` MUST be written

### Requirement: Crosshair hidden while paused
When `PauseState` exists, `CrosshairPlugin` MUST set the crosshair root to
`Visibility::Hidden` in the frame the state becomes `Paused`, and to
`Visibility::Inherited` in the frame it becomes `Playing`. It MUST NOT write
the visibility in a frame where the state did not change, and MUST NOT write
it at all when `PauseState` does not exist.

#### Scenario: Paused and resumed
- GIVEN `PauseState` and `CrosshairPlugin`
- WHEN the state goes `Paused` then `Playing`
- THEN the crosshair root MUST be hidden and then inherited

### Requirement: No pickup notifications from the UI bundle
`UiPlugin` MUST add the crosshair, the loading screen and, with `items`, the
hotbar UI, and MUST NOT add `PickupNotificationPlugin`. A game that wants
notifications MUST add `PickupNotificationPlugin::<I>` for its item type.

#### Scenario: Quick-start bundle
- GIVEN `VoxelPlugin`
- WHEN the app is built
- THEN no pickup notification container MUST be spawned
