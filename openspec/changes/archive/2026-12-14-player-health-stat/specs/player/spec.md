# Player — delta for `player-health-stat`

The requirements below replace "One respawn for every death", "Respawn
message", "Fall damage is taken once" and "Respawn in an app composed by
hand": `PlayerHealth::health` and `max_health` become the health stat,
`PlayerHealth::spawn_position` becomes `PlayerSpawnPoint`, and damage
resistance becomes `PlayerModifiers::damage_taken`. Their scenarios are
unchanged except for those names.

### Requirement: Health is a stat of the player
The `Player` component MUST require a `StatSet` component. The player's health MUST be the stat whose id is `PlayerConfig::health_stat` (default `"health"`) in that `StatSet`, and its maximum MUST be the stat's upper bound. `PlayerPlugin` MUST register `StatDefinition::new(id, 20.0).bounds(0.0, 20.0)` when `StatRegistry` has no stat of that id, and MUST keep a definition the game registered.

#### Scenario: Default health
- GIVEN an app with `PlayerPlugin` and no stat definitions of the game
- WHEN the player exists
- THEN its health MUST be 20 with a maximum of 20

#### Scenario: Health defined by the game
- GIVEN the game registered `"health"` with bounds `0..=40` and default 40
- WHEN the player takes 5 points of damage
- THEN its health MUST be 35

### Requirement: Damage and death read the health stat
`health_system` MUST take from the health stat each `PlayerDamaged::amount` multiplied by `PlayerModifiers::damage_taken` (a missing resource counts as `1.0`, a negative value as `0.0`) and MUST send `StatChanged` when the value changes. When the health is at the stat's minimum, from that damage or because a game system set it, it MUST send `PlayerDied` and fill the health to its maximum. `respawn_system` MUST fill the health to its maximum and move the player to `PlayerSpawnPoint`.

#### Scenario: Damage taken halved
- GIVEN `PlayerModifiers::damage_taken` of `0.5` and a landing worth 8 points of damage
- WHEN the frame runs
- THEN the `PlayerDamaged` message MUST carry 8 and the health MUST be 4 points lower

### Requirement: The game owns effects
The framework MUST NOT change the player's health over time by itself. `player_move` MUST multiply the horizontal speed by `PlayerModifiers::speed`, the jump impulse by `jump` and the gravity by `gravity`; `hotbar_to_tool_system` MUST multiply the tool speed by `mining_speed`. Without the resource every multiplier MUST be `1.0`.

#### Scenario: Faster mining from the game
- GIVEN a held tool of speed 2 and `PlayerModifiers::mining_speed` of `1.5`
- WHEN `hotbar_to_tool_system` runs
- THEN `ToolStats::tool_speed` MUST be 3

### Requirement: Mobs hurt through damage messages
A mob attack MUST send `PlayerDamaged` with the mob's attack damage instead of changing the health.

#### Scenario: A mob attack
- GIVEN an attacking mob within range and off cooldown
- WHEN the attack system runs
- THEN one `PlayerDamaged` with the attack damage MUST be sent
