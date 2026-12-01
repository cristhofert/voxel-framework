# Archive — 2026-11-30

Implemented and locally verified request #40: `PickupNotificationFilter`
(`Every`, `FirstPerItemType`, `OnRequest`), the `ShowPickupNotification<I>`
request message, the `PickupNotificationSeen<I>` record, and
`PickupNotificationLayout` (anchor, offset, background, padding, accent bar,
label). All are new resources or messages next to the unchanged
`PickupNotificationConfig`; their defaults keep the previous behavior. The
requirements were appended to `openspec/specs/ui/spec.md`. `README.md` and
`CHANGELOG.md` describe them.

Prepared as version 0.12.4 in the same change. Publication is a separate,
maintainer-approved step and had not happened at archive time.

The implementation was written by an agent that could not compile; it was
compiled, tested and verified afterwards. SDD files are maintained by hand
because the `/sdd-*` skills are not installed in Claude Code.

Not verified at archive time: notifications in a real window, and the CI-only
lanes listed in `verify-report.md`.
