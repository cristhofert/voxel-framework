# UI — delta for `issue-87-custom-settings`

Adds requirements for options defined by the game to the `ui` capability.
Existing requirements are unchanged.

### Requirement: Registering options
`App::register_setting(def)` MUST create `CustomSettings` if needed, register `SettingChanged`, and add the option with its default value. Options MUST keep their registration order. Registering a key again MUST replace the definition in place and keep the current value when it is valid for the new definition.

#### Scenario: Defaults
- GIVEN a toggle with default `true` and a stepper with default `1.0`
- WHEN the values are read
- THEN `bool` MUST return `Some(true)` and `number` MUST return `Some(1.0)`

#### Scenario: Wrong kind
- GIVEN a toggle
- WHEN `number` is read for its key
- THEN the result MUST be `None`

### Requirement: Valid values only
`CustomSettings::set` MUST ignore an unknown key, a value of the wrong kind and a number that is not finite, and MUST move a number outside the limits to the nearest limit. `SettingDef::stepper` MUST produce a valid definition from any input.

#### Scenario: Out of range
- GIVEN a stepper from 0.5 to 2.0
- WHEN 50 is set
- THEN the value MUST be 2.0

### Requirement: Steps
`CustomSettings::step` MUST flip a toggle in either direction, and MUST add or subtract the step of a stepper without leaving its limits. It MUST return whether the value changed.

#### Scenario: Limit
- GIVEN a stepper at its upper limit
- WHEN it is stepped up
- THEN the value MUST stay and the result MUST be `false`

### Requirement: Rows in the settings menu
The settings screen MUST show one row per registered option after the four built-in rows and before the Back button, in registration order, with the option's label and its current value (`On` or `Off` for a toggle; a number for a stepper). Without registered options the screen MUST be the same as before.

#### Scenario: Order
- GIVEN the options "Edge chamfer" and "UI scale"
- WHEN the settings screen opens
- THEN the texts MUST appear in the order Sensitivity, Edge chamfer, UI scale, Back

### Requirement: Presses
A press on a button of an option row MUST step the option, update the value text of that row and write one `SettingChanged` with its key. A press that does not change the value MUST write nothing.

#### Scenario: Toggle
- GIVEN a toggle that is on
- WHEN one of its buttons is pressed
- THEN the value MUST be off, the row MUST show `Off`, and one `SettingChanged` MUST be written

### Requirement: Saved with the built-in settings
On `SaveSettingsRequest`, `SettingsPlugin` MUST write the value of every registered option under `custom` in the settings file, next to the four built-in values, which MUST stay readable by `PersistedSettings::load_from`. Without registered options the file MUST NOT contain `custom`.

#### Scenario: Saved
- GIVEN a toggle set to off and a save request
- WHEN the file is read
- THEN `custom.chamfer` MUST be `false`

### Requirement: Loaded at startup
At startup `SettingsPlugin` MUST write the saved values to `CustomSettings` and one `SettingChanged` for each option whose value changed. A missing key, a value of the wrong kind or a value that is not a finite number MUST leave the default; a number out of range MUST move to the nearest limit; a saved key that is not registered MUST be ignored. A missing file MUST leave the options as they are.

#### Scenario: Round trip
- GIVEN a saved file with the toggle off
- WHEN a second app with the same options starts
- THEN the toggle MUST be off and exactly one `SettingChanged` MUST be written, for that key
