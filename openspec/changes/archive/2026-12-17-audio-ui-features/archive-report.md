# Archive — 2026-12-17

Audit item I4 (first step), released in 0.16.0 (PR #239, release PR #240).

Delta specs applied to `openspec/specs/`:

- `audio/spec.md`: 1 requirement (Audio playback behind the `audio`
  feature).
- `ui/spec.md`: 1 requirement (Built-in UI behind the `ui` feature).
- `headless/spec.md`: the requirement "Headless base plugins" modified in
  place (asset storage follows the features; the full-composition and
  keyboard scenarios name the plugins of each feature) and one scenario
  added (Headless app without UI and audio), instead of the separate
  requirement the delta wrote, so the storage is described once.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- No example was run on screen (only type-checked with its features).
- The `items` branch of `headless_plugins_and_voxel_plugin_run_without_ui_and_audio`
  is compiled only with `items` and without `ui`, which CI does not run.
- An external game built with `default-features = false`.
