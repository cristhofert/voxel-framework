# Tasks

- [x] 1. `src/settings.rs`: `RENDER_DISTANCE_STEP`, `RENDER_DISTANCE_UNLOAD_MARGIN`, `PersistedSettings::{apply, capture, load_distance, save_to, load_from}`; tests for ranges, non-finite values and the unload distance.
- [x] 2. `SettingsFile`, `SettingsSystems`, `load_settings_system`, `save_settings_system`, `SettingsPlugin`; tests for startup load, missing and unreadable file, save on request, round trip, no resources, field of view of the spawned camera.
- [x] 3. Pause menu: use the two constants; field of view buttons write `PlayerConfig::fov_degrees`; test.
- [x] 4. Category marker, prelude export, rustdoc, `README.md`, `AGENTS.md`, `CHANGELOG.md`.
- [x] 5. Local checks (`cargo fmt --check`, tests, doctests, `--no-default-features`), `verify-report.md`.
