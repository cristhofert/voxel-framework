# Tasks

## Tests first

- [x] 1. Failing tests for the delta: hotbar keys and wheel ignored while `Paused` / `Settings` and back on `Playing`; placement ignored while paused; mining held while paused breaks nothing; a button held through Resume breaks nothing; a game condition on the set; no pause menu, unchanged.

## Core implementation

- [x] 2. `GameplayInputSystems` in `src/world/input.rs`, re-exported from `world` and the prelude.
- [x] 3. The three adapters put their systems in the set.
- [x] 4. `PauseMenuPlugin` configures the set and resets mouse buttons on `OnEnter(Playing)`.

## Docs

- [x] 5. README (pause menu and input adapters), rustdoc of the three plugins and of `PauseMenuPlugin`, `CHANGELOG.md` (Fixed, with the new set).

## Verify

- [x] 6. fmt, both clippy lanes, `cargo check --all-targets`, `scripts/check-examples.sh`, the new tests; `examples/automation/input_while_paused.json` before (on `dev`) and after; `verify-report.md`.
