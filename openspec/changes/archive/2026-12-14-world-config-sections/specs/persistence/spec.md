# Persistence — delta for `world-config-sections`

Adds requirements for the world manifest (`worlds/<name>/world.json`,
`src/world/manifest.rs`) and for the sections of `world.toml`
(`src/world/config.rs`) to the `persistence` capability.
Existing requirements are unchanged.

### Requirement: world.json is a read contract

`WorldManifestPlugin` MUST write `{WorldDataDir}/world.json` in
`PostStartup` when the file does not exist, and MUST NOT overwrite an
existing one. The file MUST hold exactly `schema_version` (2),
`world_name`, `seed`, `spawn_position`, `load_distance`,
`unload_distance` and `asteroids`, taken from `WorldConfig`.
`WorldConfig::from_world_dir` MUST restore every one of those values, so a
world reopened from its manifest gets the same `WorldConfig` it was created
with. The plugin MUST be available without the `items` and `crafting`
features.

#### Scenario: Reopening a world restores its configuration

- GIVEN a `WorldConfig` with a non-default seed, spawn, distances and
  asteroid settings, whose manifest was written
- WHEN the manifest is read back and turned into a `WorldConfig`
- THEN every value MUST equal the one of the original `WorldConfig`

#### Scenario: Only the contract fields are written

- GIVEN a world directory without `world.json`
- WHEN the manifest is written
- THEN its top-level keys MUST be exactly `schema_version`, `world_name`,
  `seed`, `spawn_position`, `load_distance`, `unload_distance` and
  `asteroids`, and `schema_version` MUST be 2

#### Scenario: A version-1 manifest still reads

- GIVEN a `world.json` written with `schema_version` 1, holding the old
  palette, item, drop, recipe, audio, player and lighting fields and no
  `asteroids`
- WHEN it is read
- THEN the read MUST succeed, the old fields MUST be ignored and
  `asteroids` MUST take its defaults

### Requirement: world.toml has no presentation sections

`WorldConfig` MUST NOT have `lighting` or `skybox` fields. Lighting is
configured through `SceneLightingConfig` and the sky through
`SkyboxConfig`. A `world.toml` that still contains `[lighting]` or
`[skybox]` MUST parse, with those sections ignored and every other value
read as without them. The example configurations MUST NOT contain them.

#### Scenario: An old world.toml keeps parsing

- GIVEN a TOML text with `seed = 99`, an `[asteroids]` section, a
  `[lighting]` section and a `[skybox]` section
- WHEN it is parsed with `WorldConfig::from_toml_str`
- THEN parsing MUST succeed, `seed` MUST be 99 and `asteroids` MUST hold the
  section's values

#### Scenario: The example configurations have no presentation sections

- GIVEN `examples/basic_world.toml` and `examples/survival_terrain.toml`
- WHEN their text is inspected
- THEN neither MUST contain a `[lighting]` or `[skybox]` section
