# Pickup notification options: filter, placement and decoration

Request #40: `PickupNotificationConfig` controls visibility, duration, text
color and count, but every pickup produces a notification, in a fixed place
and style. A game wants to notify only the first time an item type is
collected, and to place and style the notification to match its interface,
without the framework deciding any of the values.

Scope:

- `PickupNotificationFilter` resource: `Every` (default), `FirstPerItemType`,
  `OnRequest`.
- `PickupNotificationSeen<I>` resource: the item types already announced under
  `FirstPerItemType`, readable and writable by the game.
- `ShowPickupNotification<I>` message: an explicit request for one
  notification; with `OnRequest` it carries a game-defined rule.
- `PickupNotificationLayout` resource: `anchor`, `offset`, optional
  `background`, `padding`, optional `accent_bar` and optional `label` line,
  with `PickupNotificationAccentBar` and `PickupNotificationLabel`.
- Out of scope: fonts and font sizes (request #37), per-item or per-request
  label text, animation, stacking direction, persistence of the seen record,
  the existing behavior when the list is full.

Consumer impact: additive. `PickupNotificationConfig` and
`PickupNotificationPlugin<I>` are unchanged, and with the new resources at
their defaults the container node and each notification entity are the same as
before. A notification with decoration is a small tree instead of a single
text entity. The plugin now also registers `ShowPickupNotification<I>`.

Affected modules: `src/ui/mod.rs`, `src/prelude.rs`.

Rollback: revert the change, or leave the new resources at their defaults.

Substantial because it adds public types. SDD files are maintained directly
because the referenced SDD skills are not installed in this environment.
