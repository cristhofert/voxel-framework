# Player — delta for `stat-thresholds`

Adds one requirement to the `player` capability. Existing requirements are
unchanged.

### Requirement: A public ordering point for death
`PlayerPlugin` MUST put `health_system` and `respawn_system` in the public system set `PlayerRespawnSystems`. A `PlayerDied` or `PlayerDamaged` message sent by a system ordered `.before(PlayerRespawnSystems)` MUST be answered by the respawn in the same frame.

#### Scenario: Death from a stat of the game
- GIVEN an app with `PlayerPlugin` and a game system ordered `.before(PlayerRespawnSystems)` that drains `oxygen` to its minimum and sends `PlayerDied` when `StatChanged::reached_min()` is true
- WHEN one frame runs
- THEN the player MUST be at `PlayerSpawnPoint` and one `PlayerRespawned` MUST be sent in that frame
