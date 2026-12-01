# Items — delta for `issue-39-hotbar-borders-pulse`

Adds two requirements next to "Inventory-backed hotbar icons", which is
unchanged: the slot-only `HotbarUiPlugin` MUST still work without content or
an inventory, and content updates MUST NOT mutate inventory or selection.

### Requirement: Configurable hotbar slot borders
`HotbarUiPlugin` MUST initialize a `HotbarSlotStyle` resource without replacing one the game inserted earlier. Its default MUST be a 2 px border of sRGB `[0.6, 0.6, 0.6, 0.6]` for both normal and selected slots and an `empty_slot_alpha` of 1, and with it slots MUST render as they did before this change. The selected slot MUST use `selected_border_width` and `selected_border_color`; every other slot MUST use `border_width` and `border_color`. Changes to the resource or to the selection MUST apply on the next frame.

A border width that is negative or not finite MUST be treated as 0. A border MUST NOT exceed half of the fitted slot size. If the resource is absent the defaults MUST be used and the hotbar systems MUST NOT fail.

`empty_slot_alpha` MUST multiply the alpha of the fill and of the border of slots that are empty according to `HotbarContentPlugin<I>` and are not selected. It MUST be clamped to 0..=1, and a non-finite value MUST fade nothing. Without `HotbarContentPlugin<I>` slots MUST NOT be faded.

#### Scenario: Default style
- GIVEN `HotbarUiPlugin` and no `HotbarSlotStyle` inserted by the game
- WHEN frames run
- THEN the resource MUST equal its documented default and every slot MUST have a 2 px border of `[0.6, 0.6, 0.6, 0.6]` and the fill it had before

#### Scenario: Normal and selected borders
- GIVEN a style with different widths and colors for normal and selected slots
- WHEN the hotbar is rendered, the selection moves, and the style is edited
- THEN only the selected slot MUST carry the selected width and color, the previous one MUST return to the normal ones, and the edit MUST apply on the next frame

#### Scenario: Invalid border widths
- GIVEN widths that are NaN, infinite or negative
- WHEN the hotbar is spawned and styled
- THEN every slot MUST have a border of 0

#### Scenario: Borders in small slots
- GIVEN widths larger than the slot and a window that shrinks the slots
- WHEN the row is fitted
- THEN each border MUST equal half of the fitted slot size, and half of the preferred size once the window is wide

#### Scenario: Style resource removed
- GIVEN the style resource was removed before startup
- WHEN frames run and a style is inserted later
- THEN slots MUST use the defaults without a failure, and then the inserted style

#### Scenario: Slot-only hotbar
- GIVEN `HotbarUiPlugin` without `HotbarContentPlugin<I>` and an `empty_slot_alpha` below 1
- WHEN frames run
- THEN slots MUST NOT be faded

#### Scenario: Empty slots
- GIVEN the content plugin, a container with occupied and empty slots and an `empty_slot_alpha` of 0.25
- WHEN the hotbar is rendered, an empty slot is selected, a slot is emptied, and the container is removed
- THEN empty unselected slots MUST have fill and border alpha multiplied by 0.25, occupied slots and the selected slot MUST keep full alpha, and all unselected slots MUST be faded once there is no container

#### Scenario: Invalid empty-slot alpha
- GIVEN alphas that are NaN, infinite, above 1 and negative
- WHEN an empty slot is styled
- THEN NaN, infinite and above-1 values MUST leave it unfaded and a negative value MUST make it fully transparent

### Requirement: Optional pickup reaction on hotbar slots
`HotbarContentPlugin<I>` MUST initialize a `HotbarPickupPulse` resource without replacing one the game inserted earlier, and MUST register the `ItemPickedUp<I>` message. The default MUST be disabled. A pulse is enabled when its duration is finite and positive and its scale is finite, positive and different from 1.

When the pulse is enabled and an `ItemPickedUp<I>` message is read, every hotbar slot that holds that item and whose quantity of it grew since the previous frame MUST start a pulse; other slots MUST NOT. A pulse MUST start at rest, reach the configured scale at half its duration, and be back at rest with no pulse state once the duration has elapsed. It MUST be applied through the slot's `UiTransform` scale only and MUST NOT change layout, inventory or selection. A new pickup on a pulsing slot MUST restart it. Disabling the pulse MUST return pulsing slots to rest. The scale of a slot at rest MUST NOT be written. A missing `HotbarPickupPulse` or `Time` resource MUST NOT make a system fail.

#### Scenario: Pulse on the receiving slot
- GIVEN an enabled pulse and the same item stacked in two hotbar slots
- WHEN a pickup adds to the first stack and time advances to half and then past the duration, and then a pickup opens a new stack
- THEN only the first slot MUST pulse, starting at scale 1, reaching the configured scale at the midpoint and ending at scale 1 with no pulse; and the new stack's slot MUST pulse

#### Scenario: Restart
- GIVEN a slot most of the way through its pulse
- WHEN it receives another pickup
- THEN the pulse MUST start over and still be running after a time that would have ended the first one

#### Scenario: Pickup outside the hotbar
- GIVEN a container larger than the hotbar whose hotbar slots hold other items
- WHEN a pickup lands beyond the last hotbar slot, or a message arrives with no slot that grew
- THEN slots MUST NOT pulse and every scale MUST stay 1

#### Scenario: Default, invalid or missing configuration
- GIVEN the default pulse, pulses with NaN, infinite, zero or negative scale or duration or a scale of 1, or no pulse resource
- WHEN an item is picked up and time advances
- THEN slots MUST NOT pulse and the systems MUST NOT fail

#### Scenario: Pulse disabled while running
- GIVEN a slot in the middle of a pulse
- WHEN the configuration is set back to its default and a frame runs
- THEN the slot MUST be at scale 1 with no pulse

#### Scenario: Game-owned scale at rest
- GIVEN an enabled pulse and slots whose scale the game set itself
- WHEN frames run without pickups
- THEN those scales MUST be unchanged

#### Scenario: No time resource
- GIVEN an enabled pulse and an app without `Time`
- WHEN an item is picked up and frames run
- THEN the systems MUST NOT fail and the slot MUST stay at scale 1
