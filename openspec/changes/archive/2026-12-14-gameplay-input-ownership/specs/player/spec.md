# Player — delta for `gameplay-input-ownership`

Adds one requirement. No existing requirement changes.

### Requirement: Gameplay input follows input ownership
`PlayerPlugin` MUST run `GameplayInputSystems` only while `player_input_active` is true: the primary window is focused and its cursor is captured, or there is no primary window. Conditions configured on the set by the game or by `PauseMenuPlugin` MUST still apply.

#### Scenario: Cursor free
- GIVEN `PlayerPlugin` and the input adapters, and a focused primary window with a free cursor
- WHEN a digit key is pressed
- THEN the hotbar selection MUST NOT change

#### Scenario: Cursor captured
- GIVEN the same app with the cursor captured
- WHEN a digit key is pressed
- THEN the hotbar selection MUST change

#### Scenario: No primary window
- GIVEN `PlayerPlugin` and the input adapters with no primary window
- WHEN a digit key is pressed
- THEN the hotbar selection MUST change
