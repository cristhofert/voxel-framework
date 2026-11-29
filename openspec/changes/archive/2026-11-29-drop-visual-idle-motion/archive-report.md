# Archive — 2026-11-29

Implemented and locally verified request #34: `DropVisualConfig` gives the
default drop visuals an optional spin and bob, applied to a `DropVisual` child
entity so the drop's own transform is never written. The requirement "Optional
idle motion for drop visuals" was added to `openspec/specs/items/spec.md` next
to the unchanged "Explicit reusable drop visuals". `README.md`,
`docs/drops.md` and `CHANGELOG.md` describe it.

Prepared as version 0.12.1 in the same change (package version and dated
changelog section). Publication is a separate, maintainer-approved step and
had not happened at archive time.

The change was authored by hand because the `/sdd-*` skills are not installed
in Claude Code.

Not verified at archive time: the motion in a real window, and the CI-only
lanes listed in `verify-report.md`.
