# Archive — 2026-12-14

Issue #196, released in 0.15.0 (PR #218).

Delta specs applied to `openspec/specs/`:

- `persistence/spec.md`: 4 requirements.
- `player/spec.md`: 1 requirement.
- `ui/spec.md`: 1 requirement; the requirement "Settings file of a world" was replaced in place (`SettingsPlugin::with_world` and `SettingsFile` are removed).

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- Nothing drawn changes, so no screenshots were taken.
- The examples `basic_world` and `survival_terrain` were type-checked, not run: that
  they still save into `worlds/<name>/` follows from `WorldStorage::new("worlds", name)`
  and the unchanged layout, not from a run.
- "Nothing is written" with a disabled storage is shown for the directory the
  test chose before switching to disabled, and by the chunk staying dirty;
  a disabled storage has no path to watch, so writes elsewhere are excluded
  by the code (every reader returns early on `None`), not by a test.
- The manifest plugin with a disabled storage is not run in a test; its
  system returns before calling `write_manifest_system`.
- MSRV 1.89 lane was not run locally (CI runs it).
