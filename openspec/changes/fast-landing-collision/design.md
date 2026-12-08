# Design

## Sub-steps instead of an analytic sweep

The push-out of `capsule_push` is correct when the capsule overlaps a voxel
by less than its radius: the shortest way out is then back through the face
it came in by. Keeping every step at most half of `PLAYER_RADIUS` (0.3 units)
keeps the overlap small enough, so the existing push-out can be reused as is.
An analytic capsule-versus-voxel sweep would be exact at any speed, but needs
a time-of-impact search over every voxel on the path and a slide response;
it is more code for no visible difference at the speeds the player reaches.

The steps are capped at 64 per frame (19.2 units at full precision). Above
that the steps get longer, and the old behavior returns gradually; this
bounds the work of one frame after a stall.

## Where the movement comes from

`player_move` records `Player::frame_motion = translation − start` on each
path that moves the player, and zeroes it at the top, so a frame where input
is inactive or the movement is undone (chunks not loaded) records nothing.
`player_resolve_collision` takes the value with `std::mem::take`, so it is
used once. It starts from `translation − frame_motion` and adds one step at
a time. A translation set by another system (teleport, respawn) between two
frames is not part of `frame_motion`, so it is never swept.

Both systems stay independently schedulable: without `player_move`, the
motion is zero and the collision runs once, where the player is, as before.
No system order changes; `player_resolve_collision` already runs after
`player_move` in `PlayerSystems`.

## Faces before edges and corners

`capsule_push` now returns the push and whether the contact is a face (the
separation vector has one non-zero axis) or an edge/corner. Each step makes
two passes over the nearby voxels: faces only, then all of them. A capsule
resting on or leaning against a face is out of that face after the first
pass, and then no longer overlaps the edges of the face's neighbors, which
would otherwise push it along the surface. The test-only `push_capsule_out`
keeps the old signature on top of `capsule_push` for the existing tests.

## Landing

When a step sets `on_ground` for the first time in the frame, the vertical
part of the remaining steps is clamped to zero or above, so the rest of the
fall is not pushed into the ground and out again at every step. The
horizontal part of the steps is kept. `impact_speed` is recorded at the first
contact as before, so fall damage and `PlayerImpact` see the same speed.
