# Archive — 2026-11-29

Implemented and locally verified request #31: `PlayerMovementConfig` makes the
player's acceleration and deceleration configurable, and
`player_resolve_collision` writes a `PlayerImpact` message when the player hits
terrain above a configurable speed. The requirements "Configurable
acceleration and deceleration" and "Impact message" were appended to
`openspec/specs/player/spec.md`. `README.md` and `CHANGELOG.md` describe them.

Prepared as version 0.12.2 in the same change. Publication is a separate,
maintainer-approved step and had not happened at archive time.

The change was authored by hand because the `/sdd-*` skills are not installed
in Claude Code.

Not verified at archive time: behavior in a real window, and the CI-only lanes
listed in `verify-report.md`.
