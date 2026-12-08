# Archive — 2026-12-08

Issue #115, released in 0.13.11. The 1 requirement of the delta ("Framework text uses the weight of its font file", 4 scenarios) was appended to `openspec/specs/ui/spec.md`. No existing requirement was modified or removed. `README.md` and `CHANGELOG.md` already described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- The loading screen, the HUD, the hotbar text and the pickup notifications
  with a bold font in a window. They carry the same marker and run the same
  system, covered by the tests above.
- macOS and Windows, where the fallback lists differ; the fix does not
  depend on them, since the face is found before any fallback.
- A variable font and a font collection with different weights per face;
  the weight is read the way `fontdb` reads it for the face Bevy uses.
