# Archive — 2026-12-06

Request #98, released in 0.13.7. The 3 requirements of the delta were appended to `openspec/specs/ui/spec.md`. No existing requirement was modified or removed. `README.md` and `CHANGELOG.md` already described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- The shadow on the text of a retained HUD element was not judged: the element looked at has a dark panel behind it.
- Hovered and pressed outlines were not looked at in a window.
- The loading screen was captured only at 100%.
- The settings screen with outlines was captured but not read.

Looked at on the day of the archive, on the code of 0.13.8, with the `minetest` example and temporary code that is in no commit: two runs, with and without `UiTextShadow::default()`, over bright sand. With the resource, the name of the selected item above the hotbar and the pickup notification show a dark copy one pixel down and to the right; without it they do not.

Looked at on 2026-12-08, on the code of 0.13.10, with the `ui_styling` example and `examples/automation/ui_styling.json` (#119): the loading screen at 43% and 97%, and the default shadow on a retained HUD text element without a panel over snow. See `docs/verification/loading-screen-and-hud-shadow.md`.
