# Tasks — `world-config-sections`

## Tests first

1. [x] Failing tests: old `world.toml` with `[lighting]`/`[skybox]` parses;
   example `.toml` files have no such sections; manifest round-trip restores
   the whole `WorldConfig` (asteroids included); written keys are exactly
   the contract; a version-1 file reads.

## Core

2. [x] Remove `lighting`, `skybox`, `LightingConfig`, `SkyboxConfigToml`,
   `build_skybox_config` from `src/world/config.rs`; derive `Serialize`,
   `PartialEq` on `AsteroidConfigToml`; `from_world_dir` via `into_config`,
   ungated.
3. [x] Rewrite `src/world/manifest.rs`: contract fields, `from_config`,
   `into_config`, schema 2, non-generic `WorldManifestPlugin`; ungate the
   module.

## Wiring

4. [x] `src/prelude.rs`, `src/plugin_category.rs`, `src/world/mod.rs`.

## Examples

5. [x] `basic_world` and `minetest`: new plugin form, `.toml` without the
   two sections; `Cargo.toml` comment.

## Docs

6. [x] README, CONTRACT.md section 8, `docs/architecture.md`, CHANGELOG
   with the migration note.

## Verify

7. [x] fmt, clippy (both lanes), doc, tests (all features, no default
   features), doctests of `world::config` and `world::manifest`,
   `scripts/check-examples.sh`; `verify-report.md`.
