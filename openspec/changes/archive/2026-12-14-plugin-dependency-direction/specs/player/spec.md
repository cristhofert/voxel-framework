# Player — delta for `plugin-dependency-direction`

Modifies "Pause menu coexistence" and "Lean toward sideways movement": they
read `PauseState` (module `pause`) instead of `PauseMenuState`. Behavior is
otherwise unchanged.

### Requirement: Player pauses on the engine pause state
`PlayerPlugin` MUST run look, movement and collision only while `PauseState`
is `Playing` when the state exists, and every frame when it does not. When
`PauseState` exists, `player_cursor_system` MUST NOT react to Escape, and a
click while `Paused` MUST NOT capture the cursor. `camera_response_apply`
MUST treat `Paused` like `enabled == false`. The `player` module MUST NOT
use the `ui` module.

#### Scenario: Paused by the game
- GIVEN `PlayerPlugin` and `PausePlugin` without `PauseMenuPlugin`
- WHEN the game sets `PauseState::Paused` while the player moves
- THEN the player MUST come to rest and MUST NOT move until the state is `Playing`

#### Scenario: Escape with the pause state
- GIVEN `PauseState` in `Playing` and a captured cursor
- WHEN Escape is pressed
- THEN `player_cursor_system` MUST leave the cursor captured and the window open
