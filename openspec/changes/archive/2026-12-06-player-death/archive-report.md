# Archive — 2026-12-06

Request #95, released in 0.13.6. The 2 requirements of the items delta were appended to `openspec/specs/items/spec.md` and the 4 of the player delta to `openspec/specs/player/spec.md`. No existing requirement was modified or removed. `README.md` and `CHANGELOG.md` already described the change when it was released; this archive changes no code and no public document.

The 0.13.8 release adds `DropLifetime` (change `drop-lifetime`, not archived yet). Until that delta is appended, the requirements "One definition of an ordinary drop" and "Opt-in drops on death" describe an app without that resource.

Never verified, from `verify-report.md`:

- A real fall on terrain was not seen in a window.
- The lethal fall and the hard landing are tested with a landing speed set by hand, not through a real fall on terrain.
- No test fails if the system order of `PlayerPlugin` is removed and the scheduler happens to pick the same one.
- Damage resistance on fall damage has no test of its own.

Looked at on the day of the archive, on the code of 0.13.8, with the `minetest` example and temporary code that is in no commit (`DeathDropsPlugin`, `DropVisualPlugin`, a key that sends `PlayerDied`, the collector moved to the player entity): after the death the player was at its spawn point, the hotbar was empty and one drop was drawn at the place of death, ten units away.
