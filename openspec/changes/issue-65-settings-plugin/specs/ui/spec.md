# UI — delta for `issue-65-settings-plugin`

Adds requirements for saved settings to the `ui` capability. Existing
requirements are unchanged.

### Requirement: Settings file of a world
`SettingsPlugin::with_world(name)` MUST insert `SettingsFile` with the path `worlds/{name}/settings.json`. A `SettingsFile` inserted after the plugin MUST be the file that is read and written.

#### Scenario: Path of a world
- GIVEN `SettingsFile::for_world("alpha")`
- WHEN its path is read
- THEN it MUST equal `worlds/alpha/settings.json`

### Requirement: Saved settings are applied at startup
In `Startup`, `load_settings_system` MUST write the saved field of view and sensitivity to `PlayerConfig`, the saved volume to `SfxConfig`, and the saved render distance to `WorldConfig` and `ChunkManager`, each only when the resource exists. It MUST run before `spawn_player` and after the `world.toml` load of `WorldConfigPlugin`.

#### Scenario: Saved file
- GIVEN a file with field of view 75, volume 0.4, 12 chunks and sensitivity 60
- WHEN the app starts
- THEN `PlayerConfig` MUST hold 75° and 0.6, `SfxConfig::volume` MUST be 0.4, and `WorldConfig` and `ChunkManager` MUST hold a load distance of 192 and an unload distance of 224

#### Scenario: Player spawned in the same startup
- GIVEN a saved field of view of 75 and `spawn_player` in `Startup`
- WHEN the app starts
- THEN the spawned camera MUST have a field of view of 75°

### Requirement: A file that cannot be used changes nothing
A missing file, or a file that cannot be parsed, MUST leave every configuration resource as it was.

#### Scenario: Missing file
- GIVEN no settings file and a configured field of view of 101
- WHEN the app starts
- THEN the field of view MUST stay 101 and the distances MUST stay as configured

### Requirement: Saved values are limited to the menu ranges
`PersistedSettings::apply` MUST limit the field of view to 50–120, the volume to 0–1, the render distance to 4–32 chunks and the sensitivity to 10–100 percent. A field of view or volume that is not a finite number MUST be skipped.

#### Scenario: Out of range
- GIVEN a file with field of view 500, volume −3, 1000 chunks and sensitivity 0
- WHEN it is applied
- THEN the values MUST be 120°, 0, 32 chunks and 0.1

### Requirement: Configured unload distance is kept
When the saved render distance equals the configured load distance, `apply` MUST NOT change the load or unload distance. Otherwise the unload distance MUST become the load distance plus `RENDER_DISTANCE_UNLOAD_MARGIN`.

#### Scenario: Same render distance
- GIVEN a configured load distance of 192 with an unload distance of 400, and a file with 12 chunks
- WHEN it is applied
- THEN the unload distance MUST stay 400

### Requirement: The file is written on request
When at least one `SaveSettingsRequest` arrives, `save_settings_system` MUST write `PersistedSettings::capture` of the current resources to the settings file. A missing resource MUST contribute the default of its type. `SettingsPlugin` MUST register `SaveSettingsRequest`, so it runs without `PauseMenuPlugin`.

#### Scenario: Round trip
- GIVEN a field of view changed to 65 and a `SaveSettingsRequest`
- WHEN a second app starts with the same file
- THEN its `PlayerConfig::fov_degrees` MUST be 65

#### Scenario: No resources
- GIVEN an app with only `MinimalPlugins` and `SettingsPlugin`
- WHEN it starts and a `SaveSettingsRequest` is written
- THEN no system MUST fail

### Requirement: The menu writes the configured field of view
The field of view buttons of the settings menu MUST write the new value to `PlayerConfig::fov_degrees` when that resource exists, in addition to the camera projection.

#### Scenario: Field of view button
- GIVEN a camera and a `PlayerConfig` at 70°
- WHEN the increase button is pressed
- THEN both MUST be 75°
