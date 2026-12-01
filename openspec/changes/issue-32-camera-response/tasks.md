# Tasks

- [x] 1. Pure math in `src/player/camera_response.rs` (`speed_fraction`, `lateral_fraction`, `fov_boost_target`, `lean_target`, `smooth_toward`, `resolve_base_fov`, `boosted_fov`, `unleaned_rotation`) with unit tests.
- [x] 2. `CameraResponseConfig`, `CameraResponse`, `camera_response_restore`, `camera_response_apply`, with headless system tests.
- [x] 3. `PlayerPlugin` wiring, prelude exports, rustdoc, `README.md`, `CHANGELOG.md`.
- [ ] 4. Compile, run the tests, `verify-report.md` (left to the coordinator: cargo was not run).
- [ ] 5. Look at it in a window (FOV at speed, lean while strafing, settings FOV after pausing at speed).
