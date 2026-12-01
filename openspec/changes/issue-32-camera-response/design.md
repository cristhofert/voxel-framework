# Design

## The camera is the player

There is no separate camera entity: the player's `Transform` is both the view
and the player's orientation. `player_look` integrates rotation incrementally
(`rotate_local_*`), `player_move` derives its axes from it, the collision
capsule's spine is its local Y, and snap roll resolves world-aligned stops
from its up vector. A lean written permanently into the rotation would feed
back into all of these.

The lean is therefore applied between frames only:

```text
camera_response_restore → player_look → player_move → player_resolve_collision
    → player_fall_damage → player_footstep_system → camera_response_apply
```

`camera_response_apply` remembers the rotation before and after the lean.
`camera_response_restore` puts the stored base rotation back when the rotation
is still exactly what was written, so applying and removing every frame adds
no floating-point drift. If something else rotated the camera in between, the
lean angle is rotated back out around the current local Z instead; for a
relative edit that is exact, for an absolute one it leaves a one-time error of
at most the lean angle, which is the bounded failure of the two options.

The lean is a rotation around local Z, so `forward` is invariant: raycasts for
mining and placement that run outside the player systems are not affected.
Systems that read `up` or `right` outside that window see them tilted. This is
documented.

Rejected: a child camera entity (breaks "the camera entity IS the player",
which games and the pause menu rely on); writing `GlobalTransform` after
propagation (fights Bevy's transform propagation).

## Field of view: detect foreign writes instead of owning the value

`PlayerConfig::fov_degrees` is only read at spawn. At runtime the base field
of view lives on the `Projection`, and the settings menu reads and writes it
there. The response keeps `base_fov` and `written_fov`. Each frame: if the
projection still holds `written_fov`, the base stands; any other value was
written by something else and becomes the base. Then it writes `base + boost`
(only when different, to keep change detection quiet).

This needs no new source of truth and no change to the settings menu. The
limit: a *relative* edit made while a boost is applied (`fov += 5°`) is taken
as an absolute value that includes the boost. The built-in settings menu does
exactly that kind of edit, which is why the response is neutralized while the
menu is open (below).

## Pause, and the `enabled` switch

The player chain is gated by `gameplay_active`. `camera_response_restore` is
part of the chain. `camera_response_apply` is not gated: when
`PauseMenuState` exists and is not `Playing` it snaps to neutral (unleaned,
base field of view). The pause transition is applied at least one frame before
the settings screen can open, so the settings screen reads and steps the base
value. `apply` removes a still-applied lean itself, so it does not depend on
`restore` having run.

`enabled = false` takes the same path: neutral on the next frame, no
smoothing, because it is an accessibility switch.

A game that gates `PlayerSystems` with its own state stops both systems, and
the camera stays as it was on the last frame. Such a game should read
`CameraResponse::base_fov_radians()` rather than the projection if it shows
the field of view while gated. Not solved further here.

## State as a component, inserted lazily

The state has to be shared by two systems and follow the player entity, so it
is a component (`CameraResponse`), not a `Local` or a resource. It is inserted
by `camera_response_apply` the first time a non-neutral configuration is
active, which costs one frame and keeps `spawn_player` and manually spawned
players unchanged. With a neutral configuration nothing is inserted.

## Configuration

A separate resource, for the reason given in `player-movement-config`:
`PlayerConfig` has public fields and no `#[non_exhaustive]`.

- `smoothing_seconds` is a time constant (`1 − exp(−dt / τ)`), frame-rate
  independent. Zero means "no smoothing", so the all-zero default is neutral
  and a larger value is always smoother. Velocity is already eased by
  `PlayerMovementConfig`, so zero smoothing still looks continuous.
- `reference_speed: Option<f32>` because grounded sprinting exceeds
  `Player::speed`; a game can raise the reference to distinguish it.
- Speed is `|Player::velocity|`. In grounded mode that excludes the vertical
  velocity, so falling does not widen the view.
- `enabled` defaults to `true`: with zero amounts that is still neutral, and a
  game only has to set amounts.

## Known limits

- One player, as in every other player system.
- Orthographic and custom projections are left alone (lean still applies).
- The reported boost is the smoothed request; the 1°–179° limit is applied to
  the resulting field of view only.
- Not compiled or run when written (cargo was not allowed for the implementing
  agent); not verified in a real window.
