# Player — delta for `neutral-defaults`

Modifies the requirements **Continuous Roll Is Default and Preserved** and
**Explicit Free-Flight Modes**: the default mode is no longer
`FreeFlightSixDof`. The continuous roll stays the default `RollMode` of
`FreeFlightSixDof`, and the free-flight behavior is unchanged when chosen.

### Requirement: Grounded player by default
`PlayerMode::default()`, and therefore `Player::default()` and
`PlayerConfig::default()`, MUST be `PlayerMode::Grounded { gravity: 20.0,
jump_speed: 8.0 }`. `FreeFlightSixDof { roll_mode }` and
`FreeFlightAnchored` MUST be opt-in through `PlayerConfig::mode`, and
`RollMode::default()` MUST remain `Continuous`.

#### Scenario: Default mode
- GIVEN `PlayerConfig::default()`
- WHEN its `mode` is read
- THEN it MUST equal `PlayerMode::Grounded { gravity: 20.0, jump_speed: 8.0 }`

#### Scenario: Free flight chosen
- GIVEN `PlayerConfig { mode: PlayerMode::FreeFlightSixDof { roll_mode: RollMode::Continuous }, ..default() }`
- WHEN the player is spawned
- THEN the player MUST move in six degrees of freedom without gravity, as before
