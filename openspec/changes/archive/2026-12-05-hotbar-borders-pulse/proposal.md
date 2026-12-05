# Configurable hotbar borders and a pickup reaction

Request #39: `HotbarUiConfig` exposes slot size, gap and fill colors, but the
border width and color of the slots are hardcoded and slots do not react when
they receive an item. A game wants thin outlined slots, a thicker outline on
the selected slot, nearly invisible empty slots and a brief pulse on the slot
that received an item, without the framework deciding any of the values.

Scope:

- `HotbarSlotStyle { border_width, border_color, selected_border_width,
  selected_border_color, empty_slot_alpha }`, a resource initialized by
  `HotbarUiPlugin`. Its defaults are the values that are hardcoded today.
- `HotbarPickupPulse { scale, duration }`, a resource initialized by
  `HotbarContentPlugin<I>`, disabled by default, driven by `ItemPickedUp<I>`.
- Out of scope: fonts (request #37), per-slot or per-item styles, rounded
  corners, images, other easing curves or reactions (color flash, sound),
  fading the selected slot, a slot index on `ItemPickedUp`.

Consumer impact: additive. With the default resources the hotbar renders
exactly as before. The request suggested new fields on `HotbarUiConfig`; that
struct is built with struct literals by consumers, so new fields would break
them, and the values live in separate resources instead.
`HotbarContentPlugin<I>` now registers the `ItemPickedUp<I>` message (it was
already registered by `DropsPlugin<I>` and `PickupNotificationPlugin<I>`) and
keeps the previous frame's item and quantity per hotbar slot.

Affected modules: `src/ui/hotbar.rs`, `src/ui/hotbar/content.rs`,
`src/ui/mod.rs`, `src/prelude.rs`.

Rollback: revert the change, or leave both resources at their defaults.

Substantial because it adds public types. SDD files are maintained directly
because the referenced SDD skills are not installed in this environment.
