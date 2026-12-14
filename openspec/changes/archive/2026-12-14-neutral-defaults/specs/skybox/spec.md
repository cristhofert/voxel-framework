# Skybox — delta for `neutral-defaults`

Modifies the requirement **Existing modes unchanged**: the default
configuration is no longer the starfield. The `Starfield`, `Color` and
`Static` modes draw what they drew before when chosen.

### Requirement: Plain default sky
`SkyboxConfig::default()` and `SkyboxMode::default()` MUST be
`SkyboxMode::Color(DEFAULT_SKY_COLOR)`, a light daytime blue, and spawn no
sky entities. In `world.toml`, `[skybox] mode` MUST default to `"color"`, and
`"color"` without `background_color` MUST use `DEFAULT_SKY_COLOR`.
`"starfield"` MUST still give the starfield.

#### Scenario: Default configuration
- GIVEN no `SkyboxConfig` inserted by the game
- WHEN `SkyboxPlugin` starts
- THEN `ClearColor` MUST be `DEFAULT_SKY_COLOR` and no `SkyboxRoot` entity MUST exist

#### Scenario: world.toml without a sky section
- GIVEN a `world.toml` without `[skybox]`
- WHEN `WorldConfig::build_skybox_config` runs
- THEN the mode MUST be `SkyboxMode::Color(DEFAULT_SKY_COLOR)`
