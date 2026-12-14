# Tasks

## Tests first

- [x] 1. Point the `world/config.rs` tests at `examples/survival_terrain.toml` and `survival_terrain`; watch them fail (the file does not exist yet).

## Rename

- [x] 2. `git mv` the example, its TOML, `assets/minetest/` and the automation script; `[[example]]` in `Cargo.toml`; world name, asset paths and module doc line in the example; TOML header; texture generator keys.

## Docs

- [x] 3. README, AGENTS.md, CONTRIBUTING.md, `llms.txt`, `docs/automation.md`, `assets/CREDITS.md`, `examples/basic_world.md`; `CHANGELOG.md` (Changed, with the save folder).

- [x] 5. Reword the rustdoc in `src/voxel.rs` and `src/player/mod.rs` that named games.

## Verify

- [x] 4. fmt, both clippy lanes, `cargo doc`, `scripts/check-examples.sh`, tests in both feature sets; run the renamed automation script; `verify-report.md`.
