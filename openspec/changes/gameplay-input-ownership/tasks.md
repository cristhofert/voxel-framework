# Tasks

## Tests first

- [x] 1. Failing tests: with `PlayerPlugin`, a free cursor blocks the hotbar keys and a captured cursor does not; no primary window keeps them; mining progress is discarded when a condition on the set becomes false and restarts from zero.

## Core implementation

- [x] 2. `PlayerPlugin` configures `GameplayInputSystems.run_if(player_input_active)`.
- [x] 3. `MiningInputPlugin` discards progress in frames where its mining system did not run.

## Docs

- [x] 4. Rustdoc of `GameplayInputSystems`, `PlayerPlugin`, `MiningInputPlugin`, `player_input_active`; README; `docs/automation.md` limits; `CHANGELOG.md`.

## Verify

- [x] 5. fmt, both clippy lanes, `cargo doc`, tests in both feature lanes, touched doctests; a window run; `verify-report.md`.
