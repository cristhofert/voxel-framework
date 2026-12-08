# Archive — 2026-12-08

Issue #128, released in 0.13.11. The 1 requirement of the delta ("Automation names of the built-in UI", 4 scenarios) was appended to `openspec/specs/ui/spec.md`. No existing requirement was modified or removed. `README.md` and `CHANGELOG.md` already described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- The hotbar item content ids in a window: `basic_world` does not add the
  item content, so `hotbar.selected_name` and the symbol and count ids are
  covered by the unit test only.
- `loading.heading` in a window (no example sets a heading); unit test only.
- Options registered by a game in a window; unit test only (`chamfer`,
  `scale`).
