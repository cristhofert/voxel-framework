# Archive — 2026-12-07

Request #102, released in 0.13.9. The 1 requirement of the delta ("Menu fonts follow the shared fonts", 8 scenarios) was appended to `openspec/specs/ui/spec.md`. No existing requirement was modified or removed: "Font per role" still describes the other plugins, as the delta says. `README.md` and `CHANGELOG.md` already described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- The settings screen with shared fonts alone was looked at only in the run with the bold serif file, the one that shows the problem below.
- A text face without the glyphs of the menu labels.
- Three of the nine tests describe what must not change and were never seen failing.

Found and not explained, from `verify-report.md`: with `UiFonts::new(DejaVu Serif Bold, DejaVu Sans Mono)` and no other font, the text spawned with the bold serif handle was drawn in the mono face. The handle was the right one, so the menus are not the cause; it looks like the way the text engine picks a face when the only file of a family is a bold one. It was not investigated and would affect any text of the framework that uses such a font.

Since the release, the fix for request #105 changed the layout of the settings rows (a bug fix without an SDD change, merged in PR #111 and not yet released on the day of this archive): the values of the rows are still spawned with the font of the menu text, so the requirement holds as written.
