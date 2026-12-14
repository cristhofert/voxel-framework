# Archive — 2026-12-14

Issue #208, released in 0.15.0 (PR #220).

Delta specs applied to `openspec/specs/`:

- `exposed-faces/spec.md`: 1 requirement; "Generated chunks have no exposed faces" was replaced in place.
- `persistence/spec.md`: 1 requirement; "Unsaved-change tracking" was replaced in place.
- `voxel-edits/spec.md` (new capability): 4 requirements.

Changed by a later change of the same release: "Framework edits use the entry point" named the input adapter's 2×2 patch, removed by `single-voxel-mining`; it now names the adapter and `AreaMiningPlugin`.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- Nothing drawn changed in this PR; no automation screenshots were taken.
  Mining and placement in a running example (`survival_terrain`, `mouse_input.json`)
  were not run, so the end-to-end remesh is covered by unit tests only.
- `scripts/check-examples.sh` and the MSRV lane were not run locally
  (examples were not changed; clippy `--all-targets` compiled them).
