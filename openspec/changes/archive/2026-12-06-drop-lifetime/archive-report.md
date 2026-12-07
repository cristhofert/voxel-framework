# Archive — 2026-12-06

Request #101, released in 0.13.8. The 1 requirement of the delta was appended to `openspec/specs/items/spec.md`. Two existing requirements were modified in place, each with one clause that points to the new one: "One definition of an ordinary drop" and "Opt-in drops on death" said that those drops last `DROP_LIFETIME_SECS` and `DeathDropsConfig::lifetime` without exception, which is no longer true while a `DropLifetime` resource exists. Nothing was removed. `README.md` and `CHANGELOG.md` already described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- A drop that lasts the chosen time was not watched in a window; the lifetime was checked through the `lifetime` field and the expiry of the magnet system in tests. The day of the archive the `minetest` example ran with `DropLifetime::new(600.0)` and temporary code that is in no commit, and the drop of a death was drawn at the place of death, but the run was too short to see a drop outlive 60 seconds.
- A zero or negative `secs` is documented from reading `magnet_system`; no test covers it.
