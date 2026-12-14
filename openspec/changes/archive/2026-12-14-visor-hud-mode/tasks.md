# Tasks

## Scaffolding
- [x] 1. Failing tests in `src/ui/visor.rs`: defaults identical to flat, clamping, serde partial data, curve, tilt, side tilt, runtime switch, hit-testing at drawn slot centres.

## Core implementation
- [x] 2. `HudMode`, `VisorHudConfig` (+ `clamped`), `VisorHudZone`, `VisorHudParam`; zone maps and per-node affine in `UiSystems::PostLayout`.
- [x] 3. Hotbar zone marker and visor `slot_gap` in `fit_hotbar`.
- [x] 4. Side zones: retained HUD anchor roots and the notification container; `panel_backdrop_alpha` in both renderers.
- [x] 5. `register_visor_setting` binding.
- [x] 6. Automation `ui_list` rect = drawn bounding box.

## Plugin wiring and examples
- [x] 7. Idempotent registration from `HotbarUiPlugin`, `VoxelHudPlugin`, `PickupNotificationPlugin`; prelude exports.
- [x] 8. `visual_check` flags for the visor mode and automation scripts for the flat, default-visor and motorcycle values.

## Docs and verification
- [x] 9. README, AGENTS.md, `docs/hud.md`, rustdoc, CHANGELOG.
- [x] 10. fmt, both clippy lanes, `cargo doc`, examples, tests in both feature sets, doctests; screenshots; `verify-report.md`.
