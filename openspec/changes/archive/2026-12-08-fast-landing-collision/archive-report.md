# Archive — 2026-12-08

Issue #141, released in 0.13.11. The 1 requirement of the delta ("Fast movement is resolved along its path", 3 scenarios) was appended to `openspec/specs/player/spec.md`. No existing requirement was modified or removed. `README.md` and `CHANGELOG.md` already described the change when it was released; this archive changes no code and no public document.

Never verified, from `verify-report.md`:

- The exact conditions of the issue (frame time spikes on a loaded
  machine); the landing depth depends on where in the fall a frame ends.
- Where a lethal teleported fall lands before the respawn (not logged).
- Free-flight collisions at high speed in a window; covered by
  `a_fast_flight_into_a_wall_in_a_long_frame_stops_at_the_wall`.
- Mobs, which use their own collision.
