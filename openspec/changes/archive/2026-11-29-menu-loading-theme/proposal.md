# Theme for the pause menu and the loading screen

Request #41: the pause menu's button and overlay colors are constants, its
layout is fixed, and the loading bar's colors are hardcoded. A game whose menus
are a light card with dark text over a dimmed scene cannot get that look
without replacing both plugins.

Scope:

- `PauseMenuTheme { overlay, panel, header, text, label, button,
  secondary_button, corner_radius, panel_width, panel_padding }`, a resource
  initialized by `PauseMenuPlugin`, applied to the pause menu and its settings
  submenu.
- `ButtonColors { normal, hovered, pressed, text }` and
  `ButtonColors::background(Interaction)`.
- `LoadingScreenTheme { bar_color, bar_background }`, a resource initialized by
  `LoadingScreenPlugin`.
- Every default equals the constant it replaces.
- Out of scope: fonts (request #37), button and font sizes, the order or
  wording of the controls, the loading screen's background and text colors
  (already in `LoadingScreenConfig`), a rounded loading bar, themes loaded
  from data files.

Consumer impact: additive. `PauseMenuConfig` and `LoadingScreenConfig` are
unchanged, so code that builds them with struct literals still compiles.
Without the new resources both screens look as before. One structural change:
the title and controls of each menu are now children of a panel entity placed
between them and the full-screen overlay. The menu's marker components are
private, so only code that walks the UI tree by position can notice.

Affected modules: `src/ui/pause_menu.rs`, `src/ui/mod.rs`, `src/prelude.rs`.

Rollback: revert the change, or leave the resources at their defaults.

Substantial because it adds public types. SDD files are maintained directly
because the referenced SDD skills are not installed in this environment.
