# Tasks

- [x] 1. Configuration types in `src/skybox/static_sky.rs`: `StaticSkyConfig`, `SkyLayer`, `SkyShape`, `SkyRange`, `SkyPlacement`, `SkyRegion`, `SkyOrientation`, `SkyTwinkle`; `SkyboxMode::Static`.
- [x] 2. Pure layout: `generate_sky_layer`, `generate_sky_layout`, `pick_weighted_index`, `sky_twinkle_timing`, `sky_brightness`, `sky_diamond_mesh`; unit tests.
- [x] 3. Runtime: spawn under `SkyboxRoot`, `SkyFollowViewer` system, brightness system; registration in `SkyboxPlugin`.
- [x] 4. Prelude exports; rustdoc, `README.md`, `CHANGELOG.md`.
- [ ] 5. Local checks (`cargo check`, `cargo test`, visual check with the automation feature); `verify-report.md`. Not run by the implementing agent; left to integration.
