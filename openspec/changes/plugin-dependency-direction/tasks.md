# Tasks

## Tests first
- [x] 1. Failing tests: `PausePlugin` gates `GameplayInputSystems` and releases buttons; pause menu sub-state flow; player rests on `PauseState::Paused` without the menu; `WorldClock` advance/wrap/freeze; night rule with clock and no lighting; `UiPlugin` registers no pickup notifications; module cycle test.

## Core
- [x] 2. `src/pause.rs`: `PauseState`, `PausePlugin`; `PauseMenuState` sub-state and menu systems; player, camera response, crosshair, `world::input` docs.
- [x] 3. Move `SaveSettingsRequest` to `settings`.
- [x] 4. `world::clock` (`WorldClock`, `WorldClockPlugin`); move day cycle to `lighting::daycycle`; mobs read the clock.
- [x] 5. Manifest without `crafting`: done by #185, nothing left here.
- [x] 6. `UiPlugin` without pickup notifications.
- [x] 7. Move mining, placement, mining overlay to `interaction`.

## Wiring and docs
- [x] 8. `lib.rs`, prelude, `plugin_category.rs`, examples, README, AGENTS.md, CONTRACT.md, docs, CHANGELOG.

## Verify
- [x] 9. fmt, both clippy lanes, `cargo doc`, examples, tests in both feature sets, doctests of touched modules; pause menu screenshots with automation; `verify-report.md`.
