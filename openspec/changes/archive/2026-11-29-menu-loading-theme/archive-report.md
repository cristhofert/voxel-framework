# Archive — 2026-11-29

Implemented and locally verified request #41: `PauseMenuTheme` (with
`ButtonColors`) themes the pause menu and its settings submenu, and
`LoadingScreenTheme` sets the loading bar's fill and track colors. Both are
new resources with defaults equal to the constants they replace. The
requirements were merged into `openspec/specs/ui/spec.md`, the first accepted
spec for the `ui` capability. `README.md` and `CHANGELOG.md` describe them.

The request left open whether a game supplies these values through a resource
pack or through code; code configuration was chosen, consistent with the rest
of the crate (see `design.md`).

Prepared as version 0.12.3 in the same change. Publication is a separate,
maintainer-approved step and had not happened at archive time.

The implementation was written by an agent that could not compile; it was
compiled, tested and verified afterwards. SDD files are maintained by hand
because the `/sdd-*` skills are not installed in Claude Code.

Not verified at archive time: the menus in a real window, and the CI-only
lanes listed in `verify-report.md`.
