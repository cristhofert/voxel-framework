# Tasks

- [x] 1. `src/lighting/scene.rs`: `SceneLightingConfig`, `SunConfig`, `FillLightConfig`, `AmbientConfig`, markers, `light_rotation`, `SceneLightingPlugin`; tests for defaults, directions, spawn, update, despawn, ambient and coexistence with the day-cycle sun.
- [x] 2. `src/lighting/headlamp.rs`: `Headlamp`, `HeadlampLight`, `HeadlampPlugin`; tests for defaults, toggle, child creation, update, removal and carrier despawn.
- [x] 3. `src/lighting/placed.rs`: `PlacedLight`, `PlacedLights`, `PlacedLightBudget`, `PlacedLightSource`, helpers, `PlacedLightsPlugin`; tests for selection, registry, budget, chunk unload and reload.
- [x] 4. `LightingSystems`; category markers in `src/plugin_category.rs`; module in `src/lib.rs`; prelude exports.
- [x] 5. Rustdoc, `README.md`, `AGENTS.md`, `docs/architecture.md`, `CHANGELOG.md`.
- [ ] 6. Local checks (`cargo check`, `cargo test lighting`, doctests, `--no-default-features`) and `verify-report.md`. Not run by the implementing agent, which was not allowed to run cargo. A visual check of the three plugins in a graphical run is also pending.
