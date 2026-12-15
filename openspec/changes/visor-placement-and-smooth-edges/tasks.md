# Tasks

## Scaffolding
- [x] 1. Reproduce: `visual_check` with the issue's visor values; zoomed captures flat vs visor; add `--nearest-images` and confirm the text stair comes from nearest sampling.

## Core implementation
- [x] 2. `HotbarPlacement` with tests (default, runtime change, negative, NaN, inserted before startup); `place_hotbar` and spawn.
- [x] 3. `VisorDrawnNodes` recorded by `apply_visor_transforms`, with a test (only turned nodes, cleared in flat).
- [x] 4. `smooth_visor_edges` (grown backgrounds, border strips) with unit tests of the geometry.
- [x] 5. `sample_font_atlases_linearly`.

## Plugin wiring and examples
- [x] 6. `VisorSmoothingPlugin` from `register_visor`; `bevy_ui_render` feature; prelude export.
- [x] 7. `visual_check`: `--hotbar-bottom`, `--nearest-images`.

## Docs and verification
- [x] 8. README, AGENTS.md, `docs/hud.md`, rustdoc, CHANGELOG.
- [x] 9. fmt, both clippy lanes, `cargo doc -D warnings`, tests in both feature sets, doctests, examples; screenshots; `verify-report.md`.
