# Archive — 2026-12-14

Issue #173, released in 0.15.0 (PR #226).

Delta specs applied to `openspec/specs/`:

- `items/spec.md`: 2 requirements; "Per-voxel patch tool eligibility" was replaced by the two requirements.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- `AreaMiningPlugin` in a window: no example adds it. The `App` tests cover it.
- Mining across a chunk border with an area: `break_voxel` is unchanged there,
  and no new test covers it.
