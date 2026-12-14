# UI — delta for `gameplay-input-paused`

Adds two requirements. No existing requirement changes.

### Requirement: Gameplay input set
The framework MUST provide a public system set `GameplayInputSystems`, available with every feature combination. The `Update` systems added by `MiningInputPlugin`, `PlacementInputPlugin` and `HotbarPlugin` MUST belong to it. Without a run condition configured by the game or by `PauseMenuPlugin`, the set MUST run every frame.

#### Scenario: No pause menu
- GIVEN the input adapters without `PauseMenuPlugin`
- WHEN the left button is held at a voxel, the right button is pressed at a voxel, or a digit key is pressed
- THEN the voxel MUST be mined, a voxel MUST be placed, and the hotbar selection MUST change, as before

#### Scenario: Condition of the game
- GIVEN a game that configures `GameplayInputSystems` with a run condition that is false
- WHEN a digit key is pressed
- THEN the hotbar selection MUST NOT change

### Requirement: Gameplay input stops while the pause menu is open
`PauseMenuPlugin` MUST run `GameplayInputSystems` only while `PauseMenuState` is `Playing`. When the state becomes `Playing`, it MUST release every mouse button of `ButtonInput<MouseButton>`, so a button pressed while a menu was open is not held for gameplay afterwards.

#### Scenario: Menu open
- GIVEN `PauseMenuPlugin` and the input adapters, with the state `Paused` or `Settings`
- WHEN the right button is pressed at a voxel, the wheel turns, a digit key is pressed, and the left button is held at a voxel long enough to break it
- THEN no voxel MUST be placed or broken and the hotbar selection MUST NOT change

#### Scenario: Back to playing
- GIVEN the menu closed after being open
- WHEN the right button is pressed at a voxel or a digit key is pressed
- THEN a voxel MUST be placed and the hotbar selection MUST change

#### Scenario: Button held through Resume
- GIVEN the left button pressed while the state is `Paused` and still held
- WHEN the state becomes `Playing` and frames run long enough to break a voxel
- THEN no voxel MUST be broken until the button is released and pressed again
