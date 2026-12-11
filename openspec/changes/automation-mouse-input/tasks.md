# Tasks

## Tests first

- [ ] 1. Failing tests for every scenario of the delta: tap, hold, unknown button, one wheel message, no window, nothing written without mouse steps; plus a parse test with both steps.

## Core implementation

- [ ] 2. `MouseButtonName` and the `MouseButton` / `Scroll` variants of `AutomationStep`; apply them in `AutomationState::apply`, release tapped buttons on the next tick.
- [ ] 3. Prelude export of `MouseButtonName` (with the other automation types).

## Docs

- [ ] 4. `docs/automation.md` (step table, rules, the `AccumulatedMouseScroll` note), `README.md` Test Automation, `CHANGELOG.md` (with the source-breaking note on `AutomationStep`).

## Verify

- [ ] 5. `cargo check` (default and `--features automation --all-targets`), `cargo clippy --features automation --all-targets -- -D warnings`, `cargo test --lib --features automation automation::`; a run of a script with both steps in an example; `verify-report.md`.
