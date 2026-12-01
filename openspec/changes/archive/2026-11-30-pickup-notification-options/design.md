# Design

## New resources instead of new config fields

The request suggests `filter`, `anchor` and the rest as fields of
`PickupNotificationConfig`. That struct has public fields and no constructor,
so a game may build it with a full struct literal; a new field would break
that code. The options therefore live in separate resources,
`PickupNotificationFilter` and `PickupNotificationLayout`, which the plugin
initializes next to the config. The split also follows what changes together:
the filter is a rule, the layout is presentation.

## A game-defined rule is a message, not a predicate

The request offers "a predicate system" as the third filter. Three shapes were
considered:

- A boxed closure in the resource (`Box<dyn Fn(&I, u32) -> bool + Send + Sync>`).
  It makes the filter generic over `I`, not `Clone`/`Debug`/`PartialEq`, and
  the closure cannot read the game's world state, which is what a real rule
  needs (inventory, progress, settings).
- A stored Bevy system (`SystemId` with `In<ItemPickedUp<I>>` returning
  `bool`). It can read the world, but the notification system would have to
  run it with exclusive world access or through commands and wait a frame, and
  the id must be registered before the resource exists.
- `PickupNotificationFilter::OnRequest` plus a `ShowPickupNotification<I>`
  message. The game's rule is an ordinary system that reads `ItemPickedUp<I>`
  with any parameters it wants and writes the request.

The third was chosen. The filter stays a plain non-generic `Copy` enum, the
plugin stays generic over `I` only where it already was, and nothing needs to
be `Send + Sync` beyond what messages already require. A request is honored
under every filter, so a game can also add notifications on top of `Every` or
`FirstPerItemType`. The cost is ordering: a request written after the
notification system ran in a frame is shown on the next one.

## The seen record is public and recorded on spawn

`FirstPerItemType` needs to remember item types. The set is its own resource,
`PickupNotificationSeen<I>`, with a small API, because "first time" usually has
to survive a restart and only the game knows where it saves; the framework
persists nothing here. A type is recorded when its notification is spawned,
not when the pickup is read, so a pickup dropped because the overlay is hidden
or full does not use up the type's only notification.

## Placement reuses `HudAnchor`

The nine screen anchors already exist as `HudAnchor` in the same module and in
the prelude; a second identical enum would add nothing. An edge-anchored axis
sets only that edge, which makes the default (`TopRight`, `[16, 16]`) produce
exactly the previous `top: 16`, `right: 16` node. A centered axis sets both
edges to `offset` and `-offset`, so the container spans the screen shifted by
the offset and centers its content. Placement is applied at startup and again
whenever the resource changes, because unlike the crosshair the container
lives for the whole session and a game may move it with its interface.

## Decoration changes the entity shape only when used

A plain notification stays a single text entity. A background, padding, accent
bar or label needs a wrapper, so only then the notification becomes a row
(root with the background) holding the bar and a column with the label and the
item line. Building the tree unconditionally would change the entities for
every existing user for no benefit to them. `padding` is not in the request; it
was added because a background drawn tight against the glyphs is not usable
and the game has no other way to set it.

## Known limits

- Both lines use the built-in font at size 18; fonts and sizes belong to
  request #37.
- The label is one fixed text for every notification, and the accent bar is
  always at the left edge.
- Decoration applies to notifications spawned after the change; those on
  screen keep theirs.
- The stack always grows downward in spawn order, also for bottom anchors.
- The existing capacity rule is untouched: when the list is full, the oldest
  notification is removed but the new one is not shown in that frame.
- While `visible` is `false` messages are not read, so the last frames'
  pickups can still notify when it is turned on, as before.
- Not verified in a window: placement and decoration have only been checked
  through the spawned nodes in tests.
