# UI — delta for `issue-40-pickup-notification-options`

New capability spec. It covers only the pickup notification options added by
this change; the rest of `src/ui/` has no accepted spec yet.

### Requirement: Pickup notification defaults
`PickupNotificationPlugin<I>` MUST initialize `PickupNotificationFilter`, `PickupNotificationLayout` and `PickupNotificationSeen<I>` without replacing resources the game inserted earlier, and MUST register `ShowPickupNotification<I>`. With the defaults (`Every`; top-right anchor, offset `[16, 16]`, no background, padding, accent bar or label) the notification container and each notification entity MUST be the same as before this change: a single text entity per pickup, child of an absolutely positioned column at `top: 16`, `right: 16`.

#### Scenario: Defaults
- GIVEN the plugin and no option resource inserted by the game
- WHEN a frame runs and an item is picked up
- THEN the filter MUST be `Every`, the layout MUST equal its documented default, the container node MUST equal the previous fixed node, and the notification MUST be one childless text entity with the `+N name` line, size 18, the configured text color and no background

#### Scenario: Resources inserted by the game
- GIVEN a filter and a layout inserted before the plugin is added
- WHEN the app starts
- THEN both resources MUST keep the game's values

### Requirement: Pickup notification filter
The filter MUST be read each time pickups are processed. Under `Every`, each `ItemPickedUp<I>` MUST produce a notification and the seen record MUST NOT be written. Under `FirstPerItemType`, a pickup MUST produce a notification only if its item type is not in `PickupNotificationSeen<I>` and was not already queued in the same frame; the type MUST be recorded when, and only when, its notification is spawned. Under `OnRequest`, no `ItemPickedUp<I>` MUST produce a notification.

#### Scenario: Every pickup
- GIVEN the `Every` filter
- WHEN the same item type is picked up in two frames
- THEN two notifications MUST be shown and the seen record MUST stay empty

#### Scenario: First time per item type
- GIVEN the `FirstPerItemType` filter
- WHEN an item type is picked up twice and then a different type once
- THEN the first pickup of each type MUST notify, the repeated one MUST NOT, and both types MUST be recorded as seen

#### Scenario: Same type twice in one frame
- GIVEN the `FirstPerItemType` filter
- WHEN two pickups of one unseen type arrive in the same frame
- THEN exactly one notification MUST be shown, for the first of them

#### Scenario: Seen record restored and cleared
- GIVEN the `FirstPerItemType` filter and a type inserted into the seen record by the game
- WHEN that type is picked up, the record is cleared, and it is picked up again
- THEN the first pickup MUST NOT notify and the second MUST

#### Scenario: Pickup that cannot be shown
- GIVEN the `FirstPerItemType` filter and `max_notifications` of zero
- WHEN an item is picked up, the limit is raised, and the item is picked up again
- THEN the first pickup MUST NOT be recorded as seen and the second MUST notify

### Requirement: Explicit notification requests
Each `ShowPickupNotification<I>` MUST produce a notification formatted like a pickup's under every filter, subject to `PickupNotificationConfig::visible` and `max_notifications`, and MUST NOT read or write the seen record.

#### Scenario: Game-defined rule
- GIVEN the `OnRequest` filter
- WHEN an item is picked up and then a request for another item is written
- THEN the pickup MUST NOT notify and the request MUST

#### Scenario: Request under another filter
- GIVEN the `FirstPerItemType` filter and one type already seen
- WHEN requests for the seen type and for an unseen type are written
- THEN both MUST be shown and the seen record MUST be unchanged

### Requirement: Pickup notification placement
The container MUST be positioned from `PickupNotificationLayout::anchor` and `offset`, at startup and whenever the resource changes. On an axis anchored to an edge only that edge MUST be set, to the offset component; on a centered axis both edges MUST be set, to the component and its negation, and content MUST be centered. Notifications MUST be aligned to the anchor's horizontal side. Non-finite offset components MUST count as zero.

#### Scenario: Corner anchor
- GIVEN a layout anchored bottom-left with offset `[24, 40]`
- WHEN the app starts
- THEN the container MUST have `left: 24`, `bottom: 40`, no `top` or `right`, and start-aligned items

#### Scenario: Centered anchor
- GIVEN a layout anchored at the center with offset `[10, -20]`
- WHEN the app starts
- THEN the container MUST have `left: 10`, `right: -10`, `top: -20`, `bottom: 20` and centered items and content

#### Scenario: Layout changed at runtime
- GIVEN a running app with the default layout
- WHEN the layout is replaced by a top-left one with a non-finite vertical offset
- THEN after one frame the container MUST be anchored left and top, with the non-finite component as zero and no `right`

### Requirement: Pickup notification decoration
When the layout has a background, positive padding, an accent bar with a finite positive width, or a label, a notification MUST be a row carrying the background, with the accent bar (if any) first and then a column holding the label line (if any) above the item line, padded by `padding`. Decoration MUST be read when the notification is spawned. The label MUST use the same font size as the item line. An accent bar whose width is not finite and positive MUST NOT be spawned.

#### Scenario: Background, accent bar and label
- GIVEN a layout with background, padding, accent bar and label
- WHEN an item is picked up
- THEN the notification root MUST carry the background and no text, its children MUST be the bar (configured width and color) and the body (configured padding), and the body's children MUST be the label (configured text and color) and the item line

#### Scenario: Background only
- GIVEN a layout with a background and an accent bar of width zero
- WHEN an item is picked up
- THEN the notification MUST have a body with only the item line, and no bar or label entity MUST exist
