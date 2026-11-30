# Configurable player acceleration and an impact message

Request #31: `player_move` eases velocity with the private constants `ACCEL`
and `DECEL`, and collision resolution is silent. A game wants to tune how long
the player takes to reach speed and to stop, and to react (for example with a
sound scaled by speed) when the player flies into terrain.

Scope:

- `PlayerMovementConfig { acceleration, deceleration, impact_speed_threshold }`,
  a resource initialized by `PlayerPlugin` with the current constants.
- `PlayerImpact { position, normal, speed }`, a message written by
  `player_resolve_collision`.
- Out of scope: changing the player's velocity on collision (it still is not
  cancelled), per-mode rates, impact reports for anything but the player.

Consumer impact: additive. The request suggested new fields on `PlayerConfig`;
that struct has public fields and is built with struct literals, so new fields
would break code that lists every field. A separate resource avoids that and
keeps this a patch release. `player_move` and `player_resolve_collision` gain
optional system parameters and keep working without the new resource or
message. Default behavior is unchanged.

Affected modules: `src/player/mod.rs`, `src/prelude.rs`.

Rollback: revert the change, or leave the resource at its default.

Substantial because it adds public types. SDD files are maintained directly
because the referenced SDD skills are not installed in this environment.
