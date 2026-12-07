# Design

## One helper decides the two fonts

```
PauseMenuConfig::font ──┐
EmbeddedMenuFont ───────┼─► menu_fonts ─► (title font, config with the text font)
UiFonts (optional) ─────┘
```

`spawn_pause_menu` and `spawn_settings_menu` call `menu_fonts` first and
shadow `config` with its result, so every existing `config.font.clone()` in
the two functions picks up the text font without being touched. Only the two
title spawns change, to the title font.

```
set_by_game = config.font is not the default handle
              and is not the handle recorded in EmbeddedMenuFont
text  = config.font         if set_by_game
        UiFonts::text       else if it is not the default handle
        config.font         otherwise
title = UiFonts::display    if it is not the default handle
        text                otherwise
```

## Why a default handle means "not chosen"

For the other plugins a default handle in `UiFonts` selects the engine
default font, which is also what they drew before `UiFonts` existed. The
menus never drew the engine default: they fall back to the embedded NotoSans.
Following a default handle literally would replace NotoSans with the engine
default font in every game that uses another UI plugin, since those plugins
initialize `UiFonts` with defaults. So in the menus a default handle is
skipped.

## Telling the embedded font from a choice of the game

`load_default_font` replaces a default `PauseMenuConfig::font` with the
embedded font at `Startup`, so at spawn time the field never holds the default
handle in a real app. The system now also inserts a private resource,
`EmbeddedMenuFont`, with the handle it wrote. `menu_fonts` compares against
it. A game that sets `PauseMenuConfig::font` later replaces the handle and is
seen as a choice again. A game that passes the embedded path itself gets the
same handle and is treated as not having chosen; that is the same face either
way.

## Precedence when the game set both

`PauseMenuConfig::font` wins over `UiFonts::text` for the menu text. The other
order would change the menu text of every game that configured both on a
patch upgrade, and would leave `PauseMenuConfig::font` with no effect while a
text face is set. The titles follow `UiFonts::display` in both cases: that is
the request, and before this change no setting could give the titles a face
of their own.

Alternative not taken: `PauseMenuTitleFont`, a resource for the title alone.
It changes nothing without being asked, but it is a second place to configure
fonts. Rejected by the owner of the project.

## When it is read

Both menus are spawned on `OnEnter` of their state and despawned on `OnExit`.
The fonts are read there; no system updates a menu that is on screen, unlike
`apply_ui_fonts` for the other plugins. `PauseMenuPlugin` does not call
`register_ui_fonts`: the menus need no runtime update system, and an
initialized default `UiFonts` would add nothing.

## System order and generics

No system is added and no order changes. `load_default_font` gains `Commands`.
