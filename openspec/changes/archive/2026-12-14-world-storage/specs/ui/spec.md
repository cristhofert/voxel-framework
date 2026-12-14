# UI — delta for `world-storage`

Replaces the requirement "Settings file of a world" of the `ui` capability:
`SettingsPlugin::with_world` and `SettingsFile` are removed. Other
requirements are unchanged; where they say "the file" it is
`WorldStorage::settings_file()`.

### Requirement: Settings file of a world
`SettingsPlugin` MUST read and write the file `WorldStorage::settings_file()`
(`{root}/{world}/settings.json`). With `WorldStorage::disabled()` it MUST NOT
read or write any file: the configured values stay, and a
`SaveSettingsRequest` writes nothing.

#### Scenario: Settings under a chosen root
- GIVEN `WorldStorage::new(temp, "alpha")` and a `SaveSettingsRequest`
- WHEN `Update` runs
- THEN `temp/alpha/settings.json` MUST exist

#### Scenario: Settings without storage
- GIVEN `WorldStorage::disabled()` and a configured field of view
- WHEN the app starts
- THEN the field of view MUST be unchanged
