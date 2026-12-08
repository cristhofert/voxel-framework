# Player Capability — Movement, Look & Roll Modes (v5)

This spec defines the player look-and-roll behavior spanning `Player` (`src/player/mod.rs`),
`PlayerConfig` (`src/player/mod.rs`), and re-exports in `src/prelude.rs`. It locks
the continuous-roll default, the opt-in snap-roll mode with easing animation
targeting world-aligned up candidates, the world-aligned lattice definition, the
lattice-aware cancel-and-restart semantics, configurable duration/easing,
grounded-mode roll suppression, and the opt-in anchored look mode (world-axis
FPS camera with Q/E anchor switching, in which `RollMode` is inert). Behavior
described here MUST hold for any player spawned via `spawn_player`. It also
covers death and respawn: one respawn for every `PlayerDied`, the
`PlayerRespawned` message and fall damage, and the collision of a movement
that is long for one frame.

Source of truth: this file. Last updated by archive of `fast-landing-collision` on 2026-12-08.

## Requirements

### Requirement: Continuous Roll Is Default and Preserved

`Player::default()` MUST set `mode` to `FreeFlightSixDof { roll_mode: RollMode::Continuous }`. When
`RollMode::Continuous` is active in `PlayerMode::FreeFlightSixDof`, holding `KeyCode::KeyQ`
or `KeyCode::KeyE` SHALL rotate the player around local Z at `Player::roll_speed`
rad/s, scaled by frame delta (frame-rate independent). The continuous-mode code
path MUST be byte-for-byte unchanged so existing consumers observe no delta.

#### Scenario: Default mode is continuous

- GIVEN `let p = Player::default();`
- WHEN `p.mode` is read
- THEN it MUST equal `PlayerMode::FreeFlightSixDof { roll_mode: RollMode::Continuous }`

#### Scenario: Holding Q rolls continuously in free flight

- GIVEN a `Player` in `PlayerMode::FreeFlightSixDof` with `roll_speed = 1.5` and `RollMode::Continuous`
- WHEN `KeyCode::KeyQ` is held for `0.1s` of accumulated `time.delta_secs()`
- THEN local Z rotation MUST advance by `0.15` radians (`1.5 * 0.1`)
- AND no `SnapRollAnim` SHALL be created on `Player::snap_anim`

### Requirement: World-Aligned Lattice Definition

At Q/E `just_pressed` in snap mode, the system MUST build the candidate up set as
the 6 signed world axes (`±X, ±Y, ±Z`) projected onto the plane perpendicular to the
player's local Z (roll axis), normalized. Axes lying within ~45° of local Z
(projection length² below ~0.5) MUST be excluded — the axis family the player is
roughly looking along never yields up candidates, so a mostly-axis-aligned view
produces exactly 4 stops. At least 4 candidates SHALL always survive: the exact
threshold constant is implementation-defined but MUST keep the exact-45° tie
inclusive (float rounding at an edge-on 45° view must not exclude both axis
families). For each candidate `c`, the signed roll angle from current up `u` MUST
use the `rotate_local_z` convention: `δ = atan2(cross(u, c) · z, u · c)`.

The target MUST be the next candidate in the press direction — Q = smallest positive
δ (counterclockwise around forward), E = largest negative δ (clockwise) — wrapping
past ±π when no candidate remains ahead.

EPS_ON RULE: if `u` already lies on a candidate within floating-point tolerance,
that candidate MUST be skipped and the next one in the press direction selected —
a press SHALL always produce visible motion. The tolerance is an implementation
constant, not fixed by this spec.

The target MUST be fixed at press time and MUST NOT re-resolve mid-animation.

#### Scenario: Forward on a world axis yields a perfect 4-lattice

- GIVEN local Z parallel to a world axis (e.g. looking straight down)
- WHEN candidates are built
- THEN that axis pair is excluded, exactly 4 candidates remain at exactly 90° spacing

#### Scenario: Near-axis forward still yields a 4-lattice

- GIVEN local Z drifted a few degrees off a world axis (typical mouse-look drift)
- WHEN candidates are built
- THEN the near-forward axis pair is excluded and exactly 4 candidates remain
- AND no press can target a stop derived from the near-forward axis
(Playtest regression: with a pure epsilon guard the drifted ±Z pair survived as
two perceptually arbitrary stops — 6 positions where the player expects 4.)

#### Scenario: Generic diagonal forward yields 6 candidates with non-90° steps

- GIVEN forward `(1,1,1)/√3` (all components nonzero)
- WHEN candidates are built and Q is pressed repeatedly from a candidate
- THEN 6 candidates exist ~60° apart, each step is non-90°
- AND six presses cycle back to the starting candidate

#### Scenario: EPS_ON skip on an exact candidate

- GIVEN `transform.up()` exactly on a candidate (within tolerance)
- WHEN Q is pressed
- THEN the target MUST be the next candidate beyond it, never a ~0° no-op

### Requirement: Snap Mode Is Opt-In via PlayerConfig

Setting `PlayerConfig::mode = PlayerMode::FreeFlightSixDof { roll_mode: RollMode::Snap }` before `spawn_player` SHALL make
the spawned `Player` use snap mode. In `PlayerMode::FreeFlightSixDof`, `KeyCode::KeyQ`
`just_pressed` SHALL start an animation rotating local Z by the signed angle to the
next world-aligned up candidate counterclockwise around forward; `KeyCode::KeyE`
`just_pressed` SHALL do the same clockwise (per World-Aligned Lattice Definition).
Duration and easing follow the existing configurable requirement. While the animation
runs, `keys.pressed` (held) MUST NOT trigger additional rotations — only
`just_pressed` events count.
(Previously: fixed `±PI/2` relative to orientation at press time.)

#### Scenario: Q press from a world-aligned orientation targets +90°

- GIVEN a snap-mode `Player` in FreeFlight with `local_z = Vec3::Z`, `up = Vec3::Y`
- WHEN `KeyCode::KeyQ` `just_pressed` fires
- THEN `snap_anim` target MUST equal `+PI/2` (reproduces prior behavior)

#### Scenario: Q press from a drifted orientation travels the residual

- GIVEN a snap-mode `Player` whose up is rolled 10° off the nearest candidate
- WHEN `KeyCode::KeyQ` `just_pressed` fires
- THEN the target MUST be the next candidate CCW (≈ +80°), not `+PI/2`
- AND on `finished`, `transform.up()` lands within ε of that candidate (absent mouse motion)

#### Scenario: Held key does not stack rotations

- GIVEN a snap-mode `Player` with an in-progress `snap_anim`
- WHEN the key is reported by `keys.pressed` (held) but NOT `just_pressed`
- THEN no new animation SHALL start and the target SHALL remain unchanged

### Requirement: Cancel-and-Restart Is Lattice-Aware

All presses SHALL resolve via one primitive: "next candidate in direction `d` from a
reference up" (with the EPS_ON rule). Fresh press: reference = current
`transform.up()`. Same-direction press mid-animation: reference = the in-flight
target up; the animation SHALL retarget one candidate further, resuming from the
current applied angle. Opposite-direction press mid-animation: reference = current
`transform.up()` in the new direction (nearest stop behind). Once `finished == true`,
`transform.up()` MUST be within ε of a lattice candidate, provided no mouse motion
occurred during the animation.
(Previously: lattice = multiples of `PI/2` from the press-time anchor.)

#### Scenario: Same-direction press extends one candidate further

- GIVEN a world-aligned start, `snap_anim` at `applied = 0.40 rad` toward `PI/2`
- WHEN `KeyCode::KeyQ` `just_pressed` fires again
- THEN the new target MUST be the next candidate past `PI/2` (here `PI`)
- AND the animation MUST resume from `0.40 rad`, not restart

#### Scenario: Opposite-direction press reverses to nearest stop behind

- GIVEN a world-aligned start, `snap_anim` at `applied ≈ 0.47 rad` toward `PI/2`
- WHEN `KeyCode::KeyE` `just_pressed` fires
- THEN the animation MUST retarget the next candidate clockwise from current up (here `0.0`)
- AND on `finished`, `transform.up()` MUST be within ε of that candidate

### Requirement: Easing and Duration Are Configurable

`PlayerConfig::snap_roll_duration_secs` (`f32`, default `0.5`) SHALL control the
animation duration in seconds. `PlayerConfig::snap_roll_easing` (`SnapRollEasing`:
`EaseOutCubic`, `EaseOutQuart`, `Smoothstep`, `Linear`; default `EaseOutCubic`)
SHALL control the curve. Both SHALL be copied from `PlayerConfig` to `Player`
during `spawn_player` and SHALL be readable from `player_look` without an
additional `Res<PlayerConfig>`. The default `0.5s` SHOULD feel snappy yet smooth;
values outside `(0.0, 1.0)` MAY be supported but stability is unspecified.

#### Scenario: Defaults are documented values

- GIVEN `let cfg = PlayerConfig::default();`
- WHEN `cfg.snap_roll_duration_secs` and `cfg.snap_roll_easing` are read
- THEN they MUST equal `0.5` and `SnapRollEasing::EaseOutCubic` respectively

#### Scenario: Spawn copies easing config onto Player

- GIVEN `PlayerConfig { snap_roll_easing: SnapRollEasing::Smoothstep, snap_roll_duration_secs: 0.3, ..default() }`
- WHEN `spawn_player` produces a `Player` component
- THEN `Player::snap_roll_easing == SnapRollEasing::Smoothstep`
- AND `Player::snap_roll_duration == 0.3`

### Requirement: Roll Is Disabled in Grounded Mode

When `Player::mode == PlayerMode::Grounded`, neither `RollMode::Continuous` nor
`RollMode::Snap` SHALL produce any roll rotation, regardless of `KeyCode::KeyQ` or
`KeyCode::KeyE` input. This preserves parity with the current Grounded-mode
behavior at `src/player/mod.rs:585`.

#### Scenario: Grounded continuous ignores Q/E

- GIVEN a `Player` with `mode = PlayerMode::Grounded`
- WHEN `KeyCode::KeyQ` is held for any duration
- THEN local Z rotation MUST NOT change

#### Scenario: Grounded snap ignores Q/E

- GIVEN a `Player` with `mode = PlayerMode::Grounded`
- WHEN `KeyCode::KeyQ` `just_pressed` fires
- THEN `Player::snap_anim` MUST remain `None`
- AND local Z rotation MUST NOT change

### Requirement: Explicit Free-Flight Modes

`PlayerMode` SHALL expose complete movement experiences: `FreeFlightSixDof { roll_mode }`, `FreeFlightAnchored`, and `Grounded { gravity, jump_speed }`. A separate look-mode configuration SHALL NOT exist. `FreeFlightSixDof` is the default and owns its Q/E `RollMode`; `FreeFlightAnchored` uses Q/E for anchor switching.

#### Scenario: Default selects six-degree-of-freedom flight

- GIVEN `PlayerConfig::default()`
- WHEN a player is spawned
- THEN its mode MUST be `PlayerMode::FreeFlightSixDof { roll_mode: RollMode::Continuous }`

#### Scenario: Grounded has no look-mode cross configuration

- GIVEN `PlayerConfig { mode: PlayerMode::Grounded { gravity: 20.0, jump_speed: 8.0 }, ..default() }`
- WHEN a player is spawned
- THEN no look-mode setting is required or consulted

### Requirement: Anchored FPS Look in FreeFlight

In `PlayerMode::FreeFlightAnchored`: yaw MUST be a world-space
rotation around `Player::anchor_up`; pitch MUST be a local-X rotation whose delta
is clamped so `asin(forward · anchor_up)` stays within [−89°, +89°]; free roll
MUST NOT occur — screen-up is the projection of `anchor_up` ⊥ forward by
construction, giving zero horizon drift.

#### Scenario: Pitch clamps at the +89° pole

- GIVEN Anchored FreeFlight with forward elevated +88° toward `anchor_up`
- WHEN a mouse delta requesting +5° more pitch arrives
- THEN the applied delta is clamped so final elevation equals +89°, never beyond

#### Scenario: Pitch clamps at the −89° pole

- GIVEN forward at −88° elevation
- WHEN a delta requesting −5° arrives
- THEN final elevation equals −89°
- AND a subsequent delta AWAY from the pole passes through unclamped

#### Scenario: Horizon stays level under diagonal input

- GIVEN violent simultaneous yaw+pitch mouse deltas over many frames
- WHEN they accumulate
- THEN `camera_right · anchor_up == 0` within ε every frame (no roll accumulates)

### Requirement: Manual Anchor Switching via Q/E

In Anchored FreeFlight, `KeyQ`/`KeyE` `just_pressed` SHALL target the next lattice
candidate CCW/CW from current up per the unmodified World-Aligned Lattice
Definition (45° dominance rule, EPS_ON). The switch MUST animate via the existing
snap machinery, honoring `snap_roll_duration_secs`/`snap_roll_easing`. The
candidate's SOURCE signed world axis MUST be stored in `Player::pending_anchor`
and committed to `anchor_up` only when the animation finishes; until then mouse
look MUST stay active on the OLD anchor. Mid-animation presses follow
Cancel-and-Restart Is Lattice-Aware (extend/reverse), updating `pending_anchor`
to the new target's source axis. At spawn, `anchor_up` MUST initialize to the
nearest signed world axis to the spawn up, with deterministic tie-breaking.

#### Scenario: Q switches anchor 90° from an axial view

- GIVEN Anchored, `forward = -Z`, `anchor_up = +Y`, no animation running
- WHEN `KeyQ` `just_pressed` fires
- THEN an animation starts toward the next candidate CCW
- AND `pending_anchor` holds that candidate's source axis (a pure signed axis)
- AND on `finished`, `anchor_up == pending_anchor` and yaw now orbits it

#### Scenario: Mid-animation extend retargets pending anchor

- GIVEN an in-flight anchor-switch animation with `pending_anchor = A`
- WHEN the same key fires `just_pressed` again
- THEN the animation retargets one candidate further (per Cancel-and-Restart)
- AND `pending_anchor` becomes the new target's source axis, not `A`

#### Scenario: Mouse look during animation uses old anchor

- GIVEN an in-flight anchor-switch animation
- WHEN mouse deltas arrive
- THEN yaw rotates around the OLD `anchor_up`, not `pending_anchor`

#### Scenario: Repeated switches never denormalize the anchor

- GIVEN any sequence of completed Q/E switches
- WHEN `anchor_up` is read after each `finished`
- THEN it is always exactly one of the 6 signed world axes

### Requirement: Anchored Mode Owns Anchor Switching

When `PlayerMode::FreeFlightAnchored` is active, Q/E MUST mean anchor switching;
no roll configuration exists for this mode.

#### Scenario: Continuous roll suppressed in Anchored

- GIVEN a `Player` in `PlayerMode::FreeFlightAnchored`
- WHEN `KeyQ` is held across frames
- THEN no continuous roll occurs
- AND only the initial `just_pressed` starts one anchor switch

#### Scenario: Grounded ignores PlayerMode

- GIVEN `mode = PlayerMode::Grounded`
- WHEN look and Q/E input arrive
- THEN behavior is identical to spec v2 Grounded (Y-anchored look, no roll)

### Requirement: Explicit focused capture
Spawning a player MUST NOT capture or hide the cursor. The primary window MUST be focused before a left click can capture it. Unfocused clicks and Escape MUST NOT capture or close a window. Losing focus MUST release and show the cursor. Regaining focus alone MUST NOT recapture it. Native keyboard focus and desktop global shortcuts remain platform-owned.

#### Scenario: Unfocused startup
- GIVEN an unfocused primary window
- WHEN a player spawns and input updates run
- THEN its cursor remains free and visible, and player input is inactive

#### Scenario: Capture and focus loss
- GIVEN a focused primary window with a free cursor
- WHEN the user clicks it, then it loses focus
- THEN capture becomes active only after the click, and is released on focus loss
- AND a later focus gain alone leaves control inactive

### Requirement: Input ownership
Player look and movement MUST ignore input unless the primary window is focused and captured. Ignored mouse deltas MUST be drained rather than replayed. Inactive movement MUST clear residual velocity. Callers without a primary window MAY use synthetic input for headless simulations. Collision and viewer synchronization MUST remain independently schedulable.

#### Scenario: Inactive look and movement
- GIVEN pending mouse motion, held movement/roll keys and residual velocity
- WHEN the primary window is unfocused or released
- THEN look and movement do not change the transform, and velocity becomes zero
- AND recapturing does not replay the ignored motion

#### Scenario: Headless compatibility
- GIVEN no primary window and synthetic input
- WHEN the existing player systems run
- THEN the existing movement and horizon tests continue to pass

### Requirement: Pause menu coexistence
`player_cursor_system` and `PlayerPlugin` MUST be usable together with `PauseMenuPlugin`. When `PauseMenuState` exists, `player_cursor_system` MUST NOT react to Escape: it MUST NOT release the cursor and MUST NOT close the window. While the state is `Playing` it MUST keep capturing on a focused left click and releasing on focus loss. While the state is `Paused` or `Settings` a click MUST NOT capture the cursor, even when the system is registered without a run condition. Focus loss MUST release the cursor in any state and MUST NOT change the pause state. Without `PauseMenuState` the two-stage Escape behavior (release, then close the focused window) MUST be unchanged.

The pause menu MUST release and capture only the primary window's cursor, and resuming MUST NOT capture the cursor of an unfocused window.

#### Scenario: Escape before the first click
- GIVEN both plugins' systems, state `Playing`, and a focused primary window with a free cursor
- WHEN Escape is pressed
- THEN the state becomes `Paused`, the window still exists and the cursor stays free

#### Scenario: Resume, focus loss and recapture
- GIVEN the menu is open
- WHEN Escape is pressed again, then the window loses and regains focus, then the user clicks
- THEN resuming captures the cursor, focus loss releases it without pausing, regaining focus alone leaves it free, and the click captures it

#### Scenario: Menu clicks
- GIVEN state `Paused` or `Settings` and `player_cursor_system` registered without a run condition
- WHEN the left button is pressed in the focused window
- THEN the cursor stays free

#### Scenario: Resume without focus
- GIVEN the menu is open and the primary window is unfocused
- WHEN the game resumes
- THEN the cursor stays free

#### Scenario: No pause menu
- GIVEN no `PauseMenuState` and a focused window with a captured cursor
- WHEN Escape is pressed twice
- THEN the first press releases the cursor and the second closes the window

### Requirement: Player system set
Every `Update` system added by `PlayerPlugin` MUST belong to the public `PlayerSystems` set, so a run condition or ordering configured on the set applies to all of them. Conditions on the set MUST combine with the plugin's own pause gating.

#### Scenario: Game-owned condition
- GIVEN `PlayerPlugin` and `PlayerSystems` configured with a condition that is false
- WHEN `Update` runs with a click pending in a focused window
- THEN the cursor is not captured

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
