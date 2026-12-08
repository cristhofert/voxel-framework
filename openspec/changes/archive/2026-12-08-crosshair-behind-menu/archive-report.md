# Archive — 2026-12-08

Issue #126, released in 0.13.11. The 1 requirement of the delta ("Crosshair hidden while the pause menu is open", 4 scenarios) was appended to `openspec/specs/ui/spec.md`. No existing requirement was modified or removed. `README.md` and `CHANGELOG.md` already described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- `minetest` and games with a theme that has an opaque panel; the change does
  not depend on the theme.
- A game that sets the visibility of the crosshair root itself, in a window;
  covered by the two tests above.
- The MSRV lane and `--all-features`; left to CI.
