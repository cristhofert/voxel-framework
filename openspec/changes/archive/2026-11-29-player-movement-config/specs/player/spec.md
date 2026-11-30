# Player — delta for `player-movement-config`

Adds two requirements to the accepted player spec. Existing requirements are
unchanged.

### Requirement: Configurable acceleration and deceleration
`PlayerPlugin` MUST initialize a `PlayerMovementConfig` resource whose defaults reproduce the previous built-in behavior (acceleration 12, deceleration 7). `player_move` MUST ease velocity toward its target with `acceleration` while a movement key is held and toward zero with `deceleration` otherwise, in every player mode; in grounded mode the surface friction MUST still scale the deceleration. A negative or non-finite rate MUST fall back to its default. Without the resource `player_move` MUST behave as with the defaults.

#### Scenario: Slower acceleration
- GIVEN acceleration 1.0 and a player at rest
- WHEN forward is held for one 0.1 s step
- THEN the speed MUST be one tenth of the player's full speed

#### Scenario: Slower deceleration
- GIVEN deceleration 1.0 and a player moving at speed 1 with no input
- WHEN one 0.1 s step runs
- THEN the speed MUST be 0.9

#### Scenario: Defaults and bad values
- GIVEN no resource, or a resource with a NaN acceleration and a negative deceleration
- WHEN the same steps run
- THEN the speeds MUST equal those of the default configuration

### Requirement: Impact message
`PlayerPlugin` MUST register `PlayerImpact`. `player_resolve_collision` MUST write one `PlayerImpact` when the player's speed into the surface it is pushed out of rises above `PlayerMovementConfig::impact_speed_threshold`, with `normal` pointing away from the surface, `speed` equal to the velocity component into the surface, and `position` equal to the resolved player position. It MUST NOT repeat the message while that speed stays above the threshold, and MUST report again after the speed dropped below it or contact ended. Velocity parallel to the surface MUST NOT count. A threshold of `f32::INFINITY` MUST disable the message. Collision resolution MUST work when the message is not registered. The player's velocity MUST NOT be changed by reporting an impact.

#### Scenario: Flying into terrain
- GIVEN a free-flight player sunk slightly into the top of solid terrain, moving down at 5 units per second
- WHEN collision resolution runs
- THEN exactly one impact MUST be written with normal +Y and speed 5

#### Scenario: Continued contact, then a new hit
- GIVEN the previous impact was reported and the player is still pressed into the surface
- WHEN collision resolution runs again
- THEN no impact MUST be written; after contact ends and the player hits again, one impact MUST be written

#### Scenario: Grazing and thresholds
- GIVEN a player moving fast along a surface and slowly into it, or a threshold above the speed into the surface, or an infinite threshold
- WHEN collision resolution runs
- THEN no impact MUST be written
