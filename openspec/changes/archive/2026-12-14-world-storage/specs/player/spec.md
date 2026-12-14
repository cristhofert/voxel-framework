# Player — delta for `world-storage`

Adds requirements for where the player's data is stored to the `player`
capability. Existing requirements are unchanged.

### Requirement: Player data follows the world storage
`PlayerPlugin` MUST read and write `player_data.json` in
`WorldStorage::world_dir()`. At startup a saved spawn position MUST be applied
to `PlayerConfig::spawn_position` and `PlayerSpawnPoint`; without a file the
configured spawn MUST be written. On `AppExit` the `PlayerSpawnPoint` MUST be
written. With `WorldStorage::disabled()` the plugin MUST NOT read or write any
file and the player MUST spawn at `PlayerConfig::spawn_position`.

#### Scenario: First run under a chosen root
- GIVEN `WorldStorage::new(temp, "w")` and no `player_data.json`
- WHEN startup runs
- THEN `temp/w/player_data.json` MUST hold the configured spawn

#### Scenario: Saved spawn under a chosen root
- GIVEN `temp/w/player_data.json` holding a spawn `P`
- WHEN startup runs with `WorldStorage::new(temp, "w")`
- THEN `PlayerSpawnPoint` MUST equal `P`

#### Scenario: Running without storage
- GIVEN `WorldStorage::disabled()`
- WHEN startup runs and the app exits
- THEN `PlayerSpawnPoint` MUST equal `PlayerConfig::spawn_position` and no `player_data.json` MUST be written
