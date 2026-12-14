# Archive — 2026-12-14

Issue #182, released in 0.15.0 (PR #224).

Delta specs applied to `openspec/specs/`:

- `persistence/spec.md`: 3 requirements.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- Windows: `fs::rename` replacing an existing file is relied on from std's
  documented behavior (`MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`); it
  runs only in the Windows CI lane, not locally.
- A real power cut: the directory is not fsynced after the rename, so the
  rename itself may be lost on power loss (the old file then remains, never
  a truncated one).
- Log output was not looked at in a running game; nothing drawn changed,
  so no screenshots.
