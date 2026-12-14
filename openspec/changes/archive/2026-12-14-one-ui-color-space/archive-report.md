# Archive — 2026-12-14

Issue #200, released in 0.15.0 (PR #217).

Delta specs applied to `openspec/specs/`:

- `ui/spec.md`: 1 requirement.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- No before/after screenshot pair: no example draws a HUD color whose value
  differs between linear and sRGB (the only non-trivial default, the bar
  foreground, is not used by any example), so the visible change for games
  with custom HUD colors is covered by the tests only.
- The default bar foreground in a window; its equality with the old look is
  checked numerically (within 0.001 per channel).
