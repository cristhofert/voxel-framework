# Tasks

## Scaffolding

- [x] 1. Failing tests: `DefaultVoxel` byte mapping (neutral), `PlayerMode::default()` grounded, `SkyboxMode::default()` color and `world.toml` without `[skybox]`, `DefaultItem` bytes 20–22 → `Empty`, `AsteroidConfigToml` section/absent, `WorldConfig` still parses `[asteroids]`.

## Core implementation

- [x] 2. `asteroid` feature; `AsteroidVoxel` and its block definitions in `generator::asteroid`; `AsteroidConfigToml` moved there with `from_toml_str` / `from_file` / `to_config` / `build_generator`.
- [x] 3. `DefaultVoxel` = neutral palette, deprecated `DefaultTerrainVoxel` alias; every crate use updated (tests that used asteroid materials move to the neutral palette).
- [x] 4. `WorldConfig` without asteroids; sky default and `DEFAULT_SKY_COLOR`; player default grounded (free-flight tests set their mode).
- [x] 5. `DefaultItem` trimmed; item, crafting, UI, mining and placement tests updated.

## Plugin wiring and examples

- [x] 6. Prelude without asteroid types; `basic_world` and `visual_check` with `asteroid` in `required-features`; other examples renamed to `DefaultVoxel`.

## Docs

- [x] 7. Neutral `stats` / `effects` / player docs, `lib.rs`, README, AGENTS.md, CONTRACT.md, CHANGELOG.

## Verify

- [ ] 8. fmt, both clippy lanes, `cargo doc`, `check-examples.sh`, lib + integration tests with all features and with no default features, doctests of touched modules; screenshots of the default sky (`survival_terrain`) and of `basic_world` (still a starfield) with the automation feature; `verify-report.md`.
