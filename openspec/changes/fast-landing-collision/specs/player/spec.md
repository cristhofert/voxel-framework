# Player — delta for `fast-landing-collision`

Adds one requirement to the `player` capability.

### Requirement: Fast movement is resolved along its path
When `player_move` moved the player in a frame by more than half of `PLAYER_RADIUS`, `player_resolve_collision` MUST resolve the collision along that movement, from the position the frame started at, in steps no longer than half of `PLAYER_RADIUS` (at most 64 steps), so the capsule stops at the first solid surface on its path. In `PlayerMode::Grounded`, once the player lands within the frame the rest of the downward movement of the frame MUST NOT be applied, and the horizontal movement MUST be. Within each step, contacts with voxel faces MUST be resolved before contacts with voxel edges and corners. A movement no longer than one step MUST be resolved once, where it ends. A position change made by any other system MUST NOT be swept.

#### Scenario: Fast landing in a long frame
- GIVEN a grounded player 0.1 units above flat solid terrain, falling at 28 units per second (a 40-unit fall under gravity 20)
- WHEN a frame of 83 ms runs `player_move` and then `player_resolve_collision`
- THEN the player MUST rest on the top face, with x and z unchanged, `on_ground` true and vertical velocity 0
- AND the impact speed MUST be the speed of the fall including the gravity of the frame

#### Scenario: Landing while moving sideways
- GIVEN the same fall with a horizontal velocity of 6 units per second along +X
- WHEN the same frame runs
- THEN the player MUST rest on the top face, moved along X by its velocity times the frame time, with z unchanged

#### Scenario: Fast flight into a wall
- GIVEN a free-flight player in front of a solid wall, moving at 40 units per second toward it
- WHEN a frame of 100 ms runs
- THEN the player MUST stop touching the wall, with the other two coordinates unchanged
