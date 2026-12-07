# Player — delta for `player-death`

Adds requirements for death and respawn to the `player` capability.
Existing requirements are unchanged.

### Requirement: One respawn for every death
`respawn_system` MUST handle every `PlayerDied` message, whichever system sent it. For a frame with at least one `PlayerDied` it MUST set `PlayerHealth::health` to `max_health`, move the `Player` entity to `PlayerHealth::spawn_position`, set `Player::velocity` and `Player::vertical_velocity` to zero, and set `ViewerPosition` to the same position. It MUST keep the orientation of the player. The player MUST be immune to fall damage on its next landing, and gravity MUST stay suppressed until the terrain under the spawn point is loaded. `player_fall_damage` MUST NOT move the player.

`PlayerPlugin` MUST run `health_system` after `player_fall_damage`, and `respawn_system` after `health_system` and before `player_sync_viewer`, whether or not gameplay is paused.

#### Scenario: Death by damage in free flight
- GIVEN a player in free flight with a velocity, far from the spawn point
- WHEN a `PlayerDamaged` message takes its health to zero
- THEN in the same frame the player MUST be at `PlayerHealth::spawn_position` with zero velocity and full health, and `ViewerPosition` MUST equal that position

#### Scenario: Death decided by the game
- GIVEN a player with full health
- WHEN a system of the game sends `PlayerDied`
- THEN the player MUST respawn as in any other death

#### Scenario: Health set to zero by the game
- GIVEN a system of the game that sets `PlayerHealth::health` to zero
- WHEN the frame runs
- THEN the player MUST respawn

#### Scenario: Respawn point moved at runtime
- GIVEN `PlayerHealth::spawn_position` changed by the game after the spawn
- WHEN the player dies
- THEN the player and the viewer MUST go to the new position, not to `PlayerConfig::spawn_position`

#### Scenario: Death while paused
- GIVEN the pause menu open
- WHEN the player's health reaches zero
- THEN the player MUST respawn without waiting for the menu to close

### Requirement: Respawn message
`PlayerPlugin` MUST register `PlayerRespawned`. `respawn_system` MUST send exactly one `PlayerRespawned` per frame in which it respawns the player, with `died_at` equal to the position of the player before the move and `respawn_at` equal to the position after it. Several `PlayerDied` messages in one frame MUST produce one respawn and one message. `PlayerDied` MUST keep its shape.

#### Scenario: Place of death
- GIVEN a player at position P
- WHEN it dies
- THEN `PlayerRespawned::died_at` MUST equal P and `respawn_at` MUST equal `PlayerHealth::spawn_position`

#### Scenario: Death by a fall
- GIVEN a grounded player that lands at position P with a lethal speed
- WHEN the frame runs
- THEN `died_at` MUST equal P

#### Scenario: Two deaths in one frame
- GIVEN two `PlayerDied` messages in the same frame
- WHEN the frame runs
- THEN exactly one `PlayerRespawned` MUST be sent, with the real place of death

### Requirement: Fall damage is taken once
`player_fall_damage` MUST NOT change `PlayerHealth`. For a landing above `fall_safe_speed` it MUST send one `PlayerDamaged` with the damage of the fall, and `health_system` MUST take that amount from the health once, reduced by damage resistance like any other damage. A lethal fall MUST produce one `PlayerDied`.

#### Scenario: A hard landing
- GIVEN a landing 2 units per second above the safe speed, which is 4 points of damage
- WHEN the frame runs
- THEN the health MUST be 4 points lower and one `PlayerDamaged` with amount 4 MUST have been sent

#### Scenario: A lethal fall
- GIVEN a landing with a lethal speed
- WHEN the frame runs
- THEN exactly one `PlayerDied` and one `PlayerRespawned` MUST be sent

### Requirement: Respawn in an app composed by hand
`respawn_system` MUST NOT require `PlayerHealth`, `ViewerPosition`, a `Player` entity or the `PlayerRespawned` message type. Without `PlayerHealth` it MUST use `PlayerConfig::spawn_position`, and without both, the origin. Without a `Player` entity it MUST move the viewer and report the previous viewer position as `died_at`.

#### Scenario: No player entity
- GIVEN an app with `ViewerPosition` and `PlayerHealth` and no `Player` entity
- WHEN `PlayerDied` is sent
- THEN the viewer MUST move to the spawn point and the system MUST NOT panic
