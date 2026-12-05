# Tasks

- [x] 1. Move the crosshair code to `src/ui/crosshair.rs`; `CrosshairShape`, `CrosshairStyle`, `CrosshairStyles`; state-driven redraw; tests for defaults, resolution, layouts and switching.
- [x] 2. `CrosshairTarget`, `CrosshairSystems`; `CrosshairTargetPlugin<V>`, `CrosshairReach`, `crosshair_target_system`; tests for reach, tool level, missing camera and change detection.
- [x] 3. Prelude exports, plugin category; rustdoc, `README.md`, `CHANGELOG.md`, `docs/architecture.md`.
- [ ] 4. Local checks (`cargo fmt --check`, tests, doctests, `--no-default-features`), a look at the shapes in a window, `verify-report.md`.
