# Archive — 2026-12-14

Issue #188, released in 0.15.0 (PR #190).

Delta specs applied to `openspec/specs/`:

- `automation/spec.md`: 3 requirements; the requirement "Isolation" was replaced in place by the modified text.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- A second run of the script after the rebase on `dev` (only the clippy
  cleanup of #184 came in; `src/automation/` did not change).
- Systems that read `AccumulatedMouseScroll`: documented as not seeing
  automation scrolls; there is none in the framework.
- `back` / `forward` / `middle` buttons in a window: no framework system reads
  them; covered by `mouse_button_names` only.
- Windows and macOS.
