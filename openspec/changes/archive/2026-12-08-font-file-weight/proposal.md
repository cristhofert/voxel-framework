# Framework text is drawn in the face of its file

Issue #115. With `UiFonts::new(DejaVu Serif Bold, DejaVu Sans Mono)` the text
spawned with the bold serif handle was drawn in the mono face. The menus
spawn the right handle; the face is picked elsewhere.

## Cause

Bevy 0.18 (`bevy_text::pipeline`) turns a `TextFont` into cosmic-text
attributes with the family, style and stretch of the file, but with the
weight of `TextFont::weight`, which is `FontWeight::NORMAL` (400) unless the
spawner sets it. The framework never sets it. cosmic-text 0.16
(`font/fallback/mod.rs`) only takes a face of the requested family when its
weight is exactly the requested one. A bold file (700) is therefore skipped
as the primary face, and cosmic-text walks its fallback lists. On Linux the
common list names `Noto Sans`, `DejaVu Sans`, `DejaVu Sans Mono` and others;
the first of them that Bevy already loaded at weight 400 draws the text. The
font database of Bevy only holds the files some text has used, which is why
the result depends on the other fonts on screen: with a third font (sans
bold) used by the menu text instead of the mono one, no 400 face of a listed
family was loaded, cosmic-text fell through to its last list, and that one
starts with the face of the requested family.

Any file whose weight class is not 400 is affected (light, medium, bold,
black), not only a family with a single bold file.

## Scope

- Text spawned by the built-in UI plugins whose font a game can choose takes
  `TextFont::weight` from the file of its font, once that font is loaded:
  loading screen, retained HUD, hotbar content, pickup notifications, pause
  menu and settings screen.
- Text of the game is not touched. The README tells a game to set
  `TextFont::weight` to the weight of the file for its own text.
- Out of scope: the debug overlay and the crafting panel, which always use
  the engine default font (weight 400); a fix in Bevy or cosmic-text.

## Consumer impact

- No API changes.
- Visible, intended: framework text with a font whose weight is not 400 is
  drawn in that font instead of a fallback face. Text with 400 fonts, and
  with the engine default font, is drawn as before.
- New direct dependency: `ttf-parser` 0.25, already in the tree through
  `fontdb`; nothing new is compiled.

Affected modules: `src/ui/fonts.rs` (new system), `src/ui/mod.rs`,
`src/ui/hud.rs`, `src/ui/hotbar/content.rs`, `src/ui/pause_menu.rs` (marker
on the spawned text), `Cargo.toml`.

Rollback: nothing is saved. Reverting restores the weight 400 on every
framework text.
