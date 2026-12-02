# Tasks

- [x] 1. `src/ui/fonts.rs`: `UiFonts`, the private `UiFontRole` and `apply_ui_fonts`, `register_ui_fonts`; tests for defaults, constructors, single registration and runtime change on tagged and untagged text.
- [x] 2. Loading screen title (`display`), pickup notification lines and hotbar name, symbols and counts (`text`); tests for the default font, the configured font and a change at runtime.
- [x] 3. Retained HUD: `UiFonts::text` in the resolved style, `HudElementDefinition::font` and `font_override`; tests for precedence, runtime change, definition replacement and serialization.
- [x] 4. Prelude export; rustdoc, `README.md`, `CHANGELOG.md`, `docs/hud.md`, `docs/hotbar.md`.
- [ ] 5. Local checks (`cargo fmt --check`, tests, doctests, `--no-default-features`), a look at real fonts in a window, `verify-report.md`.
