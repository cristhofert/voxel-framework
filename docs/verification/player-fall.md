# A real fall on terrain — verification

Issue #116. Source: `openspec/changes/archive/2026-12-06-player-death/archive-report.md`,
"Never verified": the lethal fall and the hard landing of `PlayerPlugin` were
tested only with a landing speed set by hand, never through a real fall on
terrain in a window.

Date: 2026-12-08. Code: `dev` at `ffd4d2f` (0.13.10) plus the `minetest`
changes of this pull request, which add no framework code.

## Result

| Check | Seen | Expected |
|---|---|---|
| First landing after start, 39.6 units | No damage, no respawn | Spawn landing is immune |
| Hard landing, 5.5 units | Damage 10.6, health 9.4/20, no respawn | About 9.7 (impact 14.8 m/s) |
| Lethal fall, 15.0 units | Damage 29.5, then respawn | About 29.0 |
| Lethal fall, 15.6 units | Damage 28.9, then respawn | About 30.0 |
| Respawn position | `[8.0, 60.0, 8.0]` both times, the spawn point | `PlayerHealth::spawn_position` |
| Health after the respawn | 20.0/20.0 both times | `max_health` |
| `PlayerRespawned` | Once per death, `died_at` `[8.6, 20.4, 8.6]`, `respawn_at` `[8.0, 60.0, 8.0]` | One message, place of death and spawn point |
| Landing after a respawn, about 40 units | No damage | Immune |

The death, the respawn and the hard landing work as specified through a real
fall. The damage differs from the formula by less than one point: the speed
is integrated once per frame, at 12 to 21 frames per second in this run.

**Not as expected:** both landings after a respawn moved the player
sideways. See "Sideways push on a fast landing" below.

## How it was run

`minetest` is the example whose player walks with gravity
(`PlayerMode::Grounded { gravity: 20.0, jump_speed: 8.0 }`, default
`PlayerHealth`: 20 health, `fall_safe_speed` 10). This pull request gives it
the `--automation` / `--automation-remote` flags of `basic_world` and a log
line for every `PlayerDamaged` and `PlayerRespawned`, with the health read
after `PlayerSystems`.

```sh
cargo run --example minetest --features automation -- --automation-remote 15716
```

A script cannot make the player fall: gravity waits for a focused window with
a captured cursor, and the automation plugin does not fake either. On this
X11 machine the window was given real focus and a real click with `xdotool`
(`windowactivate`, then `mousedown`/`mouseup` in the window). Bevy's
`world.query` on `CursorOptions` confirmed `grab_mode: Locked`. The player was
then lifted with `voxel.run` `camera_teleport`, and its position read from the
F3 overlay through `voxel.ui_list`.

Sequence, with the position of the F3 overlay:

1. Start: the player waits at the spawn point `8.0 / 60.0 / 8.0` until the
   click captures the cursor, then falls to `8.0 / 20.4 / 8.0`. No log line.
2. Teleport to `8.0 / 25.9 / 8.0`. Lands at `8.6 / 20.4 / 8.6`.
   Log: `player damaged: 10.6 (health 9.4/20.0)`.
3. Teleport to `8.6 / 35.4 / 8.6`. Log:
   `player damaged: 29.5 (health 20.0/20.0)` and
   `player respawned: died at [8.6, 20.4, 8.6], respawned at [8.0, 60.0, 8.0] (health 20.0/20.0)`.
   Half a second later the overlay reads `8.0 / 60.0 / 8.0`; the screenshot
   shows the view of the start again, from 59.9. The player then falls
   without damage and stops at `12.6 / 19.4 / 8.6`.
4. Teleport to `8.0 / 36.0 / 8.0`. The cursor had been released in the
   meantime, so nothing moved until a second click captured it again. Log:
   `player damaged: 28.9 (health 20.0/20.0)` and the same respawn line. The
   player falls from the spawn point without damage.

Screenshots taken (in the git-ignored `automation/` directory, not
committed): the start, the first landing, the hard landing, the view right
after the death (back at the spawn point), the landing after the first
respawn and the position after the second.

## Sideways push on a fast landing

After each respawn the player fell about 40 units and did not stop where it
fell:

- First time: it stopped at `12.6 / 19.4 / 8.6`, 4.6 units from where it
  fell and one block lower than the surface it had stood on.
- Second time, sampled every 0.2 s: `8.0 / 24.2 / 8.0`, then
  `29.6 / 16.4 / 8.6`, `32.6 / 16.4 / 29.6`, `40.6 / 18.4 / 32.6`,
  `56.6 / 18.4 / 32.6`, `72.6 / 18.4 / 32.6`, `88.6 / 18.4 / 32.6`, and it
  stayed at `91.6 / 18.4 / 32.6`: more than 80 units from the spawn column,
  in steps of 16. No key was pressed.

The two lethal falls also ended 0.6 units off in x and z (`8.6 / 20.4 / 8.6`),
which may be the same thing at a smaller scale.

Not investigated here; this issue is a verification. A likely cause, from
reading `player_resolve_collision`: there is no swept test, so at 28 m/s and
12 frames per second the capsule moves about 2.3 units in one frame, ends
deep inside the ground, and the push-out of each solid voxel may push it
sideways into the next one. The first fall from the same height, at the
start, ended where it began; that run had a higher frame rate. The cause
needs its own issue and a test that drops the capsule at that speed.

## Limits

- One run, one machine (X11, the native GPU), a debug build with optimized
  dependencies, while other cargo jobs were running: 12 to 21 frames per
  second. A faster machine may not show the sideways push.
- The health was read from the example's log, not from the screen:
  `minetest` draws no health bar.
- A death by other damage, `DeathDropsPlugin` and the drops were not part of
  this run; the archive report already records a death with drops.
- The run needs a desktop session and `xdotool`; it cannot run in CI.
