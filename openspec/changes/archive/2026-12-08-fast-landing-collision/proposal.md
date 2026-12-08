# A fast landing ends where the player fell

Issue #141, seen while verifying #116 (`docs/verification/player-fall.md`).
In `minetest` at 12–15 FPS, a grounded player falling about 40 units landed
4.6 units to the side and one voxel lower, or slid more than 80 units across
chunks in steps of 16. No key was pressed.

## Cause

`player_resolve_collision` ran once per frame, where `player_move` had left
the capsule, and pushed it out of each overlapping solid voxel by the
shortest way. At about 28 m/s and 12 FPS the capsule moves about 2.3 units
in a frame, so it ends more than a voxel deep. The shortest way out of a
voxel the spine is inside of is then often sideways, into the next solid
voxel, which pushes sideways again. Edge and corner contacts with the
neighbors of the voxel under the player also pushed along the surface,
depending on the order the voxels were visited.

## Scope

- `player_resolve_collision` resolves the movement `player_move` made in the
  frame in sub-steps of at most half of `PLAYER_RADIUS` (at most 64), from
  where the frame started, so the capsule stops at the first surface on its
  path.
- In `PlayerMode::Grounded`, after the landing the rest of the fall of the
  frame is not applied; the horizontal movement of the frame is.
- Within each step, face contacts are resolved before edge and corner
  contacts.
- A movement shorter than one sub-step (0.3 units) is resolved once, where
  it ends, as before.
- Out of scope: a teleport or any movement made by a system other than
  `player_move` is not swept; mob collision; a continuous (analytic) sweep.

## Consumer impact

- No API changes. `Player` gets a private field (`frame_motion`); `Player`
  has private fields already, so games cannot build it with a literal.
- Visible, intended: the player lands under the place it fell from and stops
  at a wall it flies into, at any speed and frame rate. Slow movement is
  unchanged.
- `player_resolve_collision` does up to 64 times the voxel work in a frame
  where the player moves 19 units or more; at normal walking speeds it runs
  once, as before.

Affected modules: `src/player/mod.rs` (`player_move`,
`player_resolve_collision`, push helper), `CHANGELOG.md`.

Rollback: nothing is saved. Reverting restores the single push-out per frame.
