# Archive — 2026-12-14

Issue #179, released in 0.15.0 (PR #207).

Delta specs applied to `openspec/specs/`:

- `player/spec.md`: 4 requirements; in "One respawn for every death", "Respawn message", "Fall damage is taken once" and "Respawn in an app composed by hand", `PlayerHealth::health` / `max_health` became the health stat, `PlayerHealth::spawn_position` became `PlayerSpawnPoint` and damage resistance became `PlayerModifiers::damage_taken`; their scenarios are otherwise unchanged.

`README.md` and `CHANGELOG.md` described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- Regeneration and poison changing the health in a window: no HUD shows
  the health in `minetest`; the arithmetic is example code.
- Movement under the speed and jump multipliers in a window.
