# Tasks

## Core

- [x] 1. Failing tests: ratio rule switches the bar fill color with the same entities; flag rule on text color; layering order; missing/mismatched condition value → base style + one `Style` diagnostic; invalid rule rejected; snapshot carries the rules.
- [x] 2. `HudStyleCondition`, `HudConditionalStyle`, `style_when`, `conditional_styles`, snapshot field, `HudBindingKind::Style`, `HudDefinitionError::NonFiniteStyleThreshold`, validation.
- [x] 3. Resolution: effective override and style diagnostics.

## Wiring and docs

- [x] 4. Exports in `src/ui/mod.rs` and `src/prelude.rs`.
- [x] 5. `examples/hud.rs` shows a rule; `docs/hud.md`, README, AGENTS.md, CHANGELOG.

## Verify

- [x] 6. fmt, both clippy lanes, `cargo doc`, examples, tests in both feature sets, HUD doctests; look at the rule drawn with automation; `verify-report.md`.
