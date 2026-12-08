# UI — delta for `crosshair-behind-menu`

Adds one requirement to the `ui` capability. Existing requirements are
unchanged.

### Requirement: Crosshair hidden while the pause menu is open
When `PauseMenuState` exists, `CrosshairPlugin` MUST set the crosshair root to `Visibility::Hidden` in the frame the state becomes `Paused` or `Settings`, and to `Visibility::Inherited` in the frame it becomes `Playing`. A crosshair redrawn while the menu is open MUST stay hidden. The plugin MUST NOT write the visibility of the crosshair in a frame where the state did not change, and MUST NOT write it at all when `PauseMenuState` does not exist.

#### Scenario: Menu opened and closed
- GIVEN `PauseMenuState` and `CrosshairPlugin`
- WHEN the state goes `Paused`, `Settings`, `Paused`, `Playing`
- THEN the crosshair root MUST be hidden, hidden, hidden and then inherited, and the five crosshair nodes MUST still exist

#### Scenario: Redraw while the menu is open
- GIVEN an idle dot, a targeting diamond and the menu open
- WHEN `CrosshairTarget` becomes `Targeting`
- THEN the crosshair root MUST stay hidden, and MUST be inherited after the state returns to `Playing`

#### Scenario: No pause menu
- GIVEN `CrosshairPlugin` without `PauseMenuState`, and a game that hides the crosshair root
- WHEN frames run
- THEN the root MUST stay hidden

#### Scenario: Game visibility while playing
- GIVEN `PauseMenuState` in `Playing`, and a game that hides the crosshair root
- WHEN frames run without a state change
- THEN the root MUST stay hidden
