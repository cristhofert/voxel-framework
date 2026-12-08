# Stable automation names for the built-in UI

Issue #128. Automation scripts find the framework's own buttons by their
visible text (`"Resume"`, `"Settings"`, `"< Back"`). A relabeled button breaks
the script, and the arrows of the settings rows cannot be named at all: every
row shows the same `◀` and `▶`, so only the entity number from `ui_list`
tells them apart, and that number is not stable between runs.

When the automation plugin was designed, the UI modules were left untouched on
purpose ("path A") and tagging them was kept as a later, separate decision.
This change takes that decision ("path B"): the built-in screens carry an
`AutomationId` with a documented, stable name.

Scope:

- Pause menu: the overlay and its three buttons.
- Settings screen: the overlay, the back button, and for every row (the four
  built-in ones and every option the game registered) its two arrows and its
  value text.
- Hotbar: the root and every slot; with the item content, the selected-item
  name and the symbol and count of every slot.
- Loading screen: the overlay, the heading, the status line, the bar and its
  fill.
- `examples/automation/pause_menu.json` uses the ids instead of the text.
- Out of scope: the retained HUD (its elements are author-defined; the game
  names them), the crosshair, the pickup notifications and the debug overlay.
  Nothing changes in the automation plugin itself.

Consumer impact:

- No API change: `AutomationId` already exists, is always compiled and does
  nothing by itself. No feature gate is involved.
- The names become a contract: renaming one breaks the scripts of games that
  use it, so they are listed in `docs/automation.md` and changed only with a
  changelog entry.
- Visible only to automation: `ui_list` now reports the tagged nodes that have
  no text and are not buttons (hotbar slots, overlays, the loading bar), and
  every tagged element carries its id instead of `null`.
- A game query on `AutomationId` sees the framework's elements too.

Affected modules: `src/ui/pause_menu.rs`, `src/ui/mod.rs` (loading screen),
`src/ui/hotbar.rs`, `src/ui/hotbar/content.rs`; `docs/automation.md`,
`README.md`, `CHANGELOG.md`, the example script.

Rollback: nothing is saved. Reverting the change removes the components;
scripts that use the ids would then need text targets again.
