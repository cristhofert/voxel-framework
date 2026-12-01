# Design

## Separate resources instead of new `HotbarUiConfig` fields

The request suggested adding the border fields and an `Option<Pulse>` to
`HotbarUiConfig`. That struct has public fields and no constructor, so
consumers build it with struct literals; a literal without
`..Default::default()` stops compiling when a field is added. The values
therefore live in two new resources, each owned by the plugin that can act on
it:

- `HotbarSlotStyle` belongs to `HotbarUiPlugin`, which owns the slot nodes.
- `HotbarPickupPulse` belongs to `HotbarContentPlugin<I>`, the only hotbar
  plugin that is generic over the item type and can read `ItemPickedUp<I>`
  and the container.

Both plugins initialize their resource, and both systems take it as
`Option<Res<_>>`: a game that removes the resource gets the defaults (style) or
no reaction (pulse) instead of a failed system. A disabled pulse is expressed
by its default values rather than by `Option`, like `DropVisualConfig`.

Rejected: marking `HotbarUiConfig` `#[non_exhaustive]` (breaks every literal),
and one combined resource (the pulse needs the content plugin, the borders do
not).

## One system owns the slot's look

`update_hotbar_selection` already wrote the fill each frame. It now also writes
border color and border width, and runs after `fit_hotbar` (chained) and after
the content extension published emptiness. `fit_hotbar` used to write
`min(2, size / 2)` when the size changed; that limit is kept, generalized to
the configured width, and applied only once the slot has a fitted size, which
is what happened before. Values are compared before being written, so nothing
is marked changed at rest.

Widths that are negative or non-finite become 0, the same way `slot_size` and
`slot_gap` are sanitized. Colors are passed through like the existing fills.

## What "empty" means

`HotbarUiPlugin` knows nothing about inventories. `HotbarContentPlugin<I>` adds
a private `SlotContent { empty }` component to each slot and updates it in
`publish_content`, using the same rule as the icons (no stack, zero count or
the empty sentinel). A slot without that component is not known to be empty and
is never faded, so the slot-only hotbar is unchanged whatever the alpha.

The alpha multiplies the fill and border alpha of empty slots that are not
selected. Fading the selected slot too would make the selection disappear on
an empty slot with the low alphas this option exists for. Rejected: a second
alpha for the selected slot, until a game needs it.

## Which slot received the item

`ItemPickedUp<I>` carries the item and count but no slot, and it is built with
struct literals, so it cannot gain a field. Pulsing every slot that holds the
item would pulse the wrong stack when an item is spread over several. The
system keeps last frame's `(item, count)` per hotbar slot in a `Local` and
pulses the slots that hold the picked item and grew (or were empty or held
something else). The snapshot is updated every frame, also while the pulse is
disabled, so enabling it later does not misfire.

## The pulse itself

A private `SlotPulse { elapsed }` component on each slot holds the progress.
The scale is `1 + (scale - 1) * sin(pi * elapsed / duration)`: it starts and
ends at rest, so there is no jump when it ends. It is written to the slot's
`UiTransform`, which Bevy applies after layout and propagates to children: the
row does not reflow and the icon and count scale with the slot. Rejected:
animating `Node::width`, which pushes the neighbors around.

`UiTransform::scale` is written only while a pulse runs or on the frame it
ends, so a game that sets its own scale on resting slots is not overwritten.
`Time` is optional; without it a pulse does not advance. Invalid values (zero,
negative or non-finite duration; non-finite, non-positive or unit scale)
disable the reaction instead of producing NaN transforms.

## Known limits

- A pickup whose slot did not grow within the frame (the game removed as much
  as was added, or wrote the message in a later frame than the change) does
  not pulse. A change made after the hotbar systems in `PostUpdate` is seen on
  the next frame, when the message has already been read.
- Slots beyond `HotbarState::slots` never pulse; there is no "inventory"
  indicator for them.
- A game-owned scale on a slot is replaced by the pulse while it runs and is
  1 when it ends.
- Not verified in a window: borders and the pulse have only been checked
  through component values in headless tests.
