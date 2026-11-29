# Design

## A separate resource instead of `PlayerConfig` fields

The request proposed `PlayerConfig::acceleration` and `::deceleration`.
`PlayerConfig` has public fields and no `#[non_exhaustive]`, so adding fields
breaks any code that builds it without `..default()`. `PlayerMovementConfig`
is a new resource, which is purely additive.

It is a resource and not per-`Player` state for the same reason: `Player` is a
public component with public fields. The cost is that the values are global,
which matches the single-player assumption the player systems already make
(`single_mut`).

`player_move` and `player_resolve_collision` take
`Option<Res<PlayerMovementConfig>>` and fall back to the defaults, so games
that register the systems by hand keep working.

Rates that would break the easing (negative or non-finite) fall back to the
default instead of being clamped silently to zero, because a zero rate is a
valid choice ("never accelerates") and a NaN is always a mistake.

## What counts as an impact

Collision resolution only moves the player out of terrain; it does not touch
velocity. The total push-out of the frame gives a direction away from the
surface. The speed into the surface is the incoming velocity projected on that
direction. In grounded mode the incoming velocity includes the vertical
velocity, captured before landing zeroes it, so a landing is an impact too.

Because velocity is not cancelled, a player holding a key against a wall keeps
a high speed into it on every frame. The message is therefore edge-triggered:
it is written when the speed into the surface rises above the threshold and
not again until it has dropped below it or the player left the surface. The
state is a `Local<bool>`, which is enough for the single player the system
handles.

Standing on the ground in grounded mode produces a small speed into the floor
each frame (one frame of gravity), well below the default threshold of 1.0.

`position` is the resolved player position, not the contact point: the
resolver works voxel by voxel and has no single contact point to report.

The message is written through `Option<ResMut<Messages<PlayerImpact>>>` so the
system does not panic when a game registers it without `PlayerPlugin`.

## Known limits

- One player. A second `Player` entity is ignored by these systems, as before.
- The normal is the direction of the whole push-out; hitting a corner gives a
  blended direction.
- Sliding along a floor while hitting a wall is reported only if the speed
  into the combined push direction rises above the threshold.
- Not verified in a real window; a sound hooked to the message was not tried.
