# Archive — 2026-12-05

Request #32, released in 0.13.0. The 3 requirements of the delta were appended to `openspec/specs/player/spec.md`. `README.md` and `CHANGELOG.md` already described the change when it was released; this archive changes no code and no public document.

Archived after release, together with the other changes of the 0.13 line that were still under `openspec/changes/`. SDD files are maintained by hand because the `/sdd-*` skills are not installed in Claude Code.

No `verify-report.md` was written for this change, and `tasks.md` keeps its verification task unchecked for that reason:

> 4. Compile, run the tests, `verify-report.md` (left to the coordinator: cargo was not run).
> 5. Look at it in a window (FOV at speed, lean while strafing, settings FOV after pausing at speed).

What is known: the change is part of release 0.13.0, and the local suite (916 library tests, 21 integration tests) passed on the commit of this archive. What is not recorded anywhere: which checks were run locally when the change was written, and whether its result was looked at in a window.
