# Player — delta for `issue-32-camera-response`

Adds three requirements to the accepted player spec. Existing requirements are
unchanged.

### Requirement: Neutral default camera response
`PlayerPlugin` MUST initialize a `CameraResponseConfig` resource with `enabled = true`, `fov_boost_degrees = 0`, `lean_degrees = 0`, `smoothing_seconds = 0` and `reference_speed = None`. With that value, or without the resource, the camera response systems MUST NOT write the player's `Transform` or `Projection` and MUST NOT insert a component. Non-finite amounts MUST count as zero.

#### Scenario: Default configuration
- GIVEN the default configuration, or no resource, and a player moving sideways at full speed
- WHEN the camera response systems run
- THEN the field of view and the rotation MUST be unchanged and the player MUST have no `CameraResponse` component

### Requirement: Speed-based field of view
With a non-zero `fov_boost_degrees`, `camera_response_apply` MUST set the perspective field of view to the base field of view plus the boost scaled by the player's speed divided by the reference speed, limited to `[0, 1]`. The reference speed MUST be `reference_speed` when it is positive and finite, otherwise `Player::speed`. The base MUST be the value found on the `Projection`; a value written there by anything else MUST become the new base. The boost MUST NOT accumulate across frames and the resulting field of view MUST stay between 1° and 179°. Both effects MUST follow their targets with the time constant `smoothing_seconds`, independent of frame rate, and instantly when it is zero, negative or non-finite.

#### Scenario: Full and half speed
- GIVEN a boost of 10°, a base field of view of 1.5 rad and a player speed of 4
- WHEN the player moves at 4, then at 2, then stops
- THEN the field of view MUST be 1.5 rad + 10°, then 1.5 rad + 5°, then exactly 1.5 rad

#### Scenario: Reference speed
- GIVEN a boost of 10° and `reference_speed = Some(8.0)`
- WHEN the player moves at 4
- THEN the field of view MUST be the base plus 5°

#### Scenario: Settings change the base
- GIVEN an active boost of 10°
- WHEN another system writes a field of view of 1.2 rad to the projection
- THEN the next frame's field of view MUST be 1.2 rad + 10° and the reported base MUST be 1.2 rad

#### Scenario: Smoothing
- GIVEN a boost of 10° and `smoothing_seconds = 0.5`
- WHEN the player has moved at full speed for 0.5 s
- THEN the applied boost MUST be 10° × (1 − 1/e)

### Requirement: Lean toward sideways movement
With a non-zero `lean_degrees`, `camera_response_apply` MUST roll the camera around its view direction by `lean_degrees` scaled by the sideways velocity divided by the reference speed, limited to `[-1, 1]`, toward the direction of movement. The view direction MUST NOT change. `camera_response_restore` MUST remove the applied lean before `player_look` runs, so look, movement and collision use the unleaned orientation; removing an unchanged lean MUST restore the previous rotation exactly. The lean MUST be limited to ±89°. When `enabled` is false, or while `PauseMenuState` is registered and not `Playing`, the camera MUST be back at its base field of view and unleaned rotation after the next run of `camera_response_apply`, without smoothing.

#### Scenario: Strafing
- GIVEN a lean of 5° and an unrotated player
- WHEN the player moves right at full speed
- THEN the camera's up vector MUST tilt 5° toward +X and its forward vector MUST still be −Z
- AND moving left instead MUST tilt it 5° toward −X

#### Scenario: Stopping
- GIVEN a lean applied for many frames
- WHEN the player stops
- THEN the rotation MUST equal the rotation before any lean, bit for bit

#### Scenario: Accessibility switch and pause
- GIVEN an active boost and lean, with or without smoothing
- WHEN `enabled` is set to false, or the pause menu opens
- THEN after one frame the field of view MUST equal the base and the rotation MUST be unleaned
- AND after resuming, the response MUST return
