# UI — delta for `menu-fonts`

Adds one requirement to the `ui` capability. The requirement "Font per role"
keeps describing the other plugins; this one adds the pause menu and the
settings screen to the text that follows `UiFonts`.

### Requirement: Menu fonts follow the shared fonts
The pause menu and the settings screen MUST read `UiFonts` when they are spawned, and MUST be spawned as before when the resource does not exist. A field of `UiFonts` that holds the default handle MUST be treated as not chosen.

The font of the menu text (button labels, setting labels and values) MUST be `PauseMenuConfig::font` when the game set it, that is, when it is neither the default handle nor the embedded font that `PauseMenuPlugin` loaded into it. Otherwise it MUST be `UiFonts::text` when that field is chosen, and `PauseMenuConfig::font` when it is not.

The font of the titles (`PAUSED`, `SETTINGS`) MUST be `UiFonts::display` when that field is chosen, and the font of the menu text otherwise.

`UiFonts` MUST NOT change the font size or the color of any menu text, and MUST NOT change the font of the text spawned with `PauseMenuConfig::symbol_font`. `PauseMenuPlugin` MUST NOT initialize `UiFonts`.

#### Scenario: No shared fonts
- GIVEN a `PauseMenuConfig` with a font F and no `UiFonts`, or `UiFonts::default()`
- WHEN the pause menu and the settings screen are opened
- THEN the titles and the menu text MUST use F

#### Scenario: Shared fonts alone
- GIVEN `UiFonts::new(D, T)` and a `PauseMenuConfig` at its default
- WHEN the menus are opened
- THEN the titles MUST use D and the menu text MUST use T

#### Scenario: Embedded menu font
- GIVEN `UiFonts::new(D, T)` and a `PauseMenuConfig` whose font is the embedded font the plugin loaded
- WHEN the menus are opened
- THEN the titles MUST use D and the menu text MUST use T

#### Scenario: Menu font set by the game
- GIVEN `UiFonts::new(D, T)` and a `PauseMenuConfig` with a font F of the game
- WHEN the menus are opened
- THEN the titles MUST use D and the menu text MUST use F

#### Scenario: Only a text font
- GIVEN a `UiFonts` with `text = T` and a default `display`, and a default `PauseMenuConfig`
- WHEN the menus are opened
- THEN the titles and the menu text MUST use T

#### Scenario: Only a display font
- GIVEN a `UiFonts` with `display = D` and a default `text`, and a `PauseMenuConfig` with a font F
- WHEN the menus are opened
- THEN the titles MUST use D and the menu text MUST use F

#### Scenario: Size, color and symbols
- GIVEN `UiFonts::new(D, T)` and no theme
- WHEN the menus are opened
- THEN `PAUSED` MUST have size 52 and `SETTINGS` size 42, the title color MUST be the one of the theme, and the arrows of the settings rows MUST use `PauseMenuConfig::symbol_font`

#### Scenario: Removed between two openings
- GIVEN a pause menu opened with `UiFonts::new(D, T)` and a menu font F of the game
- WHEN the menu is closed, `UiFonts` is removed and the menu is opened again
- THEN `PAUSED` MUST use F
