# Archive — 2026-12-01

Implemented and verified: the optional `automation` feature with
`AutomationPlugin` (scripted steps, screenshots, UI inspection and a
loopback-only remote endpoint) and the always-available `AutomationId` label.
The requirements were merged into `openspec/specs/automation/spec.md`, the
first accepted spec for the `automation` capability. `docs/automation.md`,
`AGENTS.md`, `CONTRIBUTING.md` ("Verifying visual changes yourself"),
`README.md` and `CHANGELOG.md` describe it.

The maintainer set the constraints: off by default behind a cargo feature and
an explicit constructor, no argument or environment parsing in the framework,
localhost only, and the plugin isolated from the rest of the crate. The
framework's own UI is not tagged with `AutomationId`; that was deferred as a
separate change.

Prepared as version 0.13.0 in the same change. Publication is a separate,
maintainer-approved step and had not happened at archive time.

Demonstrated in a real window with the bundled example; see `verify-report.md`
for what was seen and what was not verified. SDD files are maintained by hand
because the `/sdd-*` skills are not installed in Claude Code.
