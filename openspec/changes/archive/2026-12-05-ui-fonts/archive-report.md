# Archive — 2026-12-05

Request #37, released in 0.13.0. The 5 requirements of the delta were appended to `openspec/specs/ui/spec.md`. `README.md` and `CHANGELOG.md` already described the change when it was released; this archive changes no code and no public document.

Archived after release, together with the other changes of the 0.13 line that were still under `openspec/changes/`. SDD files are maintained by hand because the `/sdd-*` skills are not installed in Claude Code.

No `verify-report.md` was written for this change, and `tasks.md` keeps its verification task unchecked for that reason:

> 5. Local checks (`cargo fmt --check`, tests, doctests, `--no-default-features`), a look at real fonts in a window, `verify-report.md`.

What is known: the change is part of release 0.13.0, and the local suite (916 library tests, 21 integration tests) passed on the commit of this archive. What is not recorded anywhere: which checks were run locally when the change was written, and whether its result was looked at in a window.
