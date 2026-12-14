# Tasks

## Tests first

- [x] 1. Failing `App` tests: one voxel by default; 2×2 and 3×3 with `AreaMiningPlugin`; neighbor above the tool level; unbreakable neighbor; reach from `MiningConfig`; tool speed; unbreakable primary. Remove the tests that copy the adapter's logic.

## Core

- [x] 2. `MiningConfig::reach`; adapter uses it.
- [x] 3. `AreaMiningConfig`, `AreaMiningPlugin`, `area_offsets`; adapter breaks the area only with the resource; `break_voxel` skips hardness `0.0`; break detection without `was_mining`.

## Wiring and docs

- [x] 4. Re-exports (`world`, prelude), plugin category, struct literals in `pause_menu.rs` and integration tests.
- [x] 5. README "Mining", CHANGELOG, `CONTRACT.md` section 5, rustdoc.

## Verify

- [x] 6. fmt, both clippy lanes, `cargo doc`, tests in both feature sets, doctests of `world::mining`; `verify-report.md`.
