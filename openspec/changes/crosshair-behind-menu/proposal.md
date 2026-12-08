# The crosshair hides while the pause menu is open

Issue #126. The screenshots of `examples/automation/pause_menu.json` show the
crosshair in the middle of the screen while the pause menu or the settings
screen is open. The default menu theme has no opaque panel, so the crosshair
is drawn among the settings rows. Nobody chose this; the crosshair simply
never looks at the menu.

A crosshair is an aim for gameplay. While a menu is open there is no aiming:
gameplay is gated on `PauseMenuState::Playing`, and the cursor is free and
visible. The crosshair should not be drawn then.

Scope:

- `CrosshairPlugin` hides the crosshair while `PauseMenuState` exists and is
  `Paused` or `Settings`, and shows it again when it returns to `Playing`.
- Without `PauseMenuState` (no `PauseMenuPlugin`) nothing changes.
- The crosshair is only touched when the menu state changes, so a visibility
  the game sets on the crosshair while playing is not overwritten every frame.
- Out of scope: an option to keep the crosshair over the menu; other overlays
  (HUD, hotbar) behind the menu.

Consumer impact:

- No API changes.
- Visible, intended: with `PauseMenuPlugin` and `CrosshairPlugin`, the
  crosshair disappears while the menu is open.
- A game without `PauseMenuPlugin` sees no difference.

Affected modules: `src/ui/crosshair.rs`.

Rollback: nothing is saved. Reverting the change restores the crosshair over
the menu.
