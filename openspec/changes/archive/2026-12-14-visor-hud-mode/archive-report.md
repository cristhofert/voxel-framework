# Archive — 2026-12-14

Issue #194, released in 0.15.0 (PR #221).

Delta specs applied to `openspec/specs/`:

- `hud/spec.md`: 5 requirements.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- Mouse clicks on slots: the slots have no click handling (owner's
  decision). Hit-testing is checked by the unit test with Bevy's
  `ComputedNode::contains_point`, not with a real pointer.
- Other resolutions and scale factors, and motion: one frame per run.
- CI: see the pull request.
