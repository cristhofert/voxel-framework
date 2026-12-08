# Menus follow the shared fonts

Request #102. A game names its two typefaces in `UiFonts`: `display` for
titles and `text` for running text. The HUD, the hotbar, the notifications and
the loading screen follow it. The pause menu and the settings screen do not:
they have one font for everything, `PauseMenuConfig::font`, so their titles
(`PAUSED`, `SETTINGS`) cannot use the display face, and a game has to
configure its fonts in two places.

The first design was a resource for the title font alone. The owner of the
project rejected it: the game decides the typography, and there are two faces,
a primary and a secondary one, so there must be one configuration. That
configuration exists; the menus have to read it.

Scope:

- The titles of the two menus use `UiFonts::display`; every other text uses
  `UiFonts::text`.
- A field of `UiFonts` left at its default handle is not used, because the
  menus fall back to the embedded NotoSans and not to the engine default.
- A `PauseMenuConfig::font` set by the game stays the font of the menu text.
- Out of scope: sizes, colors and wording; the symbol font of the arrows;
  updating a menu that is already open; initializing `UiFonts` from
  `PauseMenuPlugin`.

Consumer impact:

- No API changes. Nothing changes for a game without `UiFonts`, or with
  default handles in it.
- Visible, intended: a game that set `UiFonts::display` gets it on the two
  menu titles, which used `PauseMenuConfig::font`.
- Visible: a game that set `UiFonts::text` and did not set
  `PauseMenuConfig::font` gets `UiFonts::text` in the menus instead of the
  embedded NotoSans. A text face without the glyphs of the menu labels would
  show missing glyphs; the labels are plain ASCII and the degree sign.
- A game that set `PauseMenuConfig::font` keeps it for the menu text.

Affected modules: `src/ui/pause_menu.rs`; documentation of `src/ui/fonts.rs`.

Rollback: nothing is saved. Reverting the change restores the single font. A
game that wants the old look after the change sets `PauseMenuConfig::font`
and leaves `UiFonts::display` out, or sets both `UiFonts` fields to the same
handle.
