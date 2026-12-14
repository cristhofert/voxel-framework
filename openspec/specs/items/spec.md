# Items Capability — Tool/Material Contract (v1)

This spec defines the tool/material contract spanning `VoxelType` (`src/voxel.rs`),
`ItemType` (`src/items/inventory.rs`), `DropTable` (`src/items/drops.rs`), and the
mining engine (`src/world/mining.rs`). It locks the per-variant break-time formula,
mining-level gating, tool-speed scaling, drop-table resolution, and the
`DefaultVoxel` material overrides. Behavior described here MUST hold for any
voxel type implementing `VoxelType` and any item type implementing `ItemType`.
It also covers drops made by the game (`spawn_dropped_item`), the drops a
dead player leaves (`DeathDropsPlugin`) and how long drops stay
(`DropLifetime`).

Source of truth: this file. Last updated by archive of `fixed-hotbar-layout`, `neutral-defaults`, `single-voxel-mining` on 2026-12-14.

## Requirements

### Requirement: Hardness Multiplier

The system MUST treat `VoxelType::hardness()` as a non-negative multiplier on `MiningConfig::break_time`. The default trait implementation MUST return `1.0`.

#### Scenario: Standard hardness scales break time

- GIVEN `MiningConfig::break_time = 1.5` and a voxel whose `hardness() == 3.0`
- WHEN `tick_mining` first targets that voxel
- THEN `MiningState::effective_break_time` MUST equal `4.5`
- AND `progress` reaches `1.0` only after at least `4.5` seconds of accumulated `delta_secs`

#### Scenario: Hardness 0.0 is unbreakable

- GIVEN a voxel whose `hardness() == 0.0`
- WHEN `tick_mining` targets it for any finite duration
- THEN `effective_break_time` MUST be set to `f32::MAX`
- AND no `VoxelBroken` message SHALL be emitted

### Requirement: Mining-Level Gating

The system MUST refuse to make mining progress when the active tool's level is strictly less than the voxel's `mining_level()`. The default trait implementation of `mining_level()` MUST return `0` (breakable by bare hands).

#### Scenario: Tool level below voxel mining level blocks progress

- GIVEN a voxel with `mining_level() == 2` and `ToolStats { tool_level: 1, .. }`
- WHEN `mining_input_system` raycasts onto the voxel with the mine button held
- THEN it MUST call `stop_mining` instead of `tick_mining`
- AND no `MiningProgress` or `VoxelBroken` message SHALL be emitted for that voxel

#### Scenario: Tool level meets or exceeds requirement

- GIVEN a voxel with `mining_level() == 1` and `ToolStats { tool_level: 1, tool_speed: 1.0 }`
- WHEN the mine button is held and the ray hits the voxel
- THEN `tick_mining` MUST be invoked and progress accumulates normally

### Requirement: Tool Speed Multiplier

The system MUST scale the per-frame mining delta by `ToolStats::tool_speed`. `tool_speed` MUST default to `1.0` when no tool is held or the active slot is empty.

#### Scenario: Faster tool reduces effective break time

- GIVEN `break_time = 1.5`, `voxel.hardness() == 1.0`, and `ToolStats { tool_speed: 2.0, tool_level: 0 }`
- WHEN `mining_input_system` runs each frame with `time.delta_secs() = 0.1`
- THEN the per-call delta passed to `tick_mining` MUST equal `0.2`
- AND `progress` reaches `1.0` after roughly `0.75` real seconds (half the nominal time)

### Requirement: Drop Table Resolution

The system MUST resolve drops from `DropTable<I>` using the broken voxel's `to_byte()` value. Explicit registrations MUST take precedence; if absent, the system MUST attempt the identity fallback `I::from_byte(voxel_byte)`. A resolved item whose `to_byte() == 0` MUST yield no drop.

#### Scenario: Explicit registration wins

- GIVEN `table.register(1, DefaultItem::RockFragment, 1, 3)` and a broken voxel with `to_byte() == 1`
- WHEN `get_drop(1, seed)` is called
- THEN it MUST return `Some((DefaultItem::RockFragment, n))` with `1 <= n <= 3`

#### Scenario: Identity fallback for unregistered byte

- GIVEN no entry registered for `voxel_byte = 2` and `DefaultItem::from_byte(2)` returning a non-empty variant
- WHEN `get_drop(2, seed)` is called
- THEN it MUST return `Some((that_variant, 1))`

#### Scenario: Empty fallback yields no drop

- GIVEN no registration for `voxel_byte = 99` and `I::from_byte(99).to_byte() == 0`
- WHEN `get_drop(99, seed)` is called
- THEN it MUST return `None`

### Requirement: DefaultVoxel Material Overrides

`DefaultVoxel` MUST override `hardness()` and `mining_level()` so that variants do not all share trait defaults. `Air` MUST return `hardness() == 0.0` (unbreakable). The non-air variants MUST return distinct, finite, positive hardness values and `mining_level()` values in the range `0..=2`.

#### Scenario: Air is unbreakable

- GIVEN `voxel = DefaultVoxel::Air`
- WHEN `voxel.hardness()` is called
- THEN it MUST return `0.0`

#### Scenario: Iron ore requires level-2 tool

- GIVEN `voxel = DefaultVoxel::IronOre`
- WHEN `voxel.mining_level()` is called
- THEN it MUST return `2`
- AND a `ToolStats { tool_level: 1, .. }` MUST NOT be able to break it (per "Mining-Level Gating")

### Requirement: Compatible Atomic Exchange

Containers MUST expose optional `try_exchange_atomic(remove, add)` returning `Option<Result<(), ContainerExchangeError>>`, defaulting to `None`, without new bounds or mandatory methods. Public non-exhaustive errors MUST be `InvalidRequest`, `InvalidContainer`, `InsufficientItems`, and `CapacityExceeded`; items and the prelude MUST re-export them. `None` and `Err` MUST NOT mutate; `Ok` MUST complete. Built-ins MUST use post-consumption capacity, and `Component` MUST delegate. Direct requests MUST normalize duplicates by equality and first occurrence, ignore zero, allow empty lists, and reject checked-sum overflow or a positive default/`is_empty` sentinel as `InvalidRequest`.

#### Scenario: Freed capacity

- GIVEN one slot containing A1
- WHEN exchanging A1 for B1+B2
- THEN B3 MUST replace A
- AND any failed exchange MUST preserve slots and capacity

### Requirement: Representational Integrity

A capacity/length mismatch MUST NOT be constructible, because the fields of `Inventory` are private. Built-ins MUST reject zero or sentinel live stacks, or per-item totals above `u32::MAX`. `add` MUST bound accepted quantities by representational headroom, return every leftover, and reject malformed source or a positive sentinel without mutation. `count_of` MUST defensively saturate; no author stack limit SHALL be added.

#### Scenario: Numeric ceiling

- GIVEN A at `u32::MAX`, or a malformed source
- WHEN adding A1 or counting A
- THEN `add` MUST return all unaccepted items without wrap
- AND the count MUST NOT overflow

### Requirement: The mining adapter breaks one voxel
When the voxel hit by the camera ray within `MiningConfig::reach` breaks,
`mining_input_system` MUST break that voxel only, unless an
`AreaMiningConfig` resource is present. `MiningConfig::reach` MUST default
to `6.0`.

#### Scenario: One voxel by default
- GIVEN a wall of breakable voxels in front of the camera and no `AreaMiningPlugin`
- WHEN the player holds the mine button until the hit voxel breaks
- THEN exactly that voxel MUST become air and exactly one `VoxelBroken` MUST be sent

#### Scenario: Reach comes from the configuration
- GIVEN a breakable voxel 3.5 world units in front of the camera
- WHEN `MiningConfig::reach` is `3.0`
- THEN the voxel MUST NOT break
- AND with the default reach it MUST break

### Requirement: Opt-in area mining
With `AreaMiningPlugin::new(size)`, when the primary voxel breaks the adapter
MUST also break the other voxels of a `size × size` square on the struck
face, in the plane of that face. An odd size MUST be centered on the primary
voxel; an even size MUST extend from it toward the quadrant of the face the
ray hit. A size of `0` or `1` MUST break only the primary voxel. Each extra
voxel MUST independently require `tool_level >= mining_level`, MUST NOT
break when its hardness is `0.0`, and MUST send `VoxelBroken` and
`ChunkModified` when it breaks. Ineligible voxels MUST remain intact and
MUST NOT send `VoxelBroken` or create drops.

#### Scenario: 2×2 area
- GIVEN `AreaMiningPlugin::new(2)` and a wall of breakable voxels
- WHEN the ray hits the upper-right quadrant of a voxel's face and the voxel breaks
- THEN that voxel and its right, upper and upper-right neighbors MUST break, and four `VoxelBroken` MUST be sent

#### Scenario: 3×3 area
- GIVEN `AreaMiningPlugin::new(3)` and a wall of breakable voxels
- WHEN the hit voxel breaks
- THEN the nine voxels of the square centered on it MUST break and nothing outside it

#### Scenario: Neighbor above the tool level
- GIVEN `AreaMiningPlugin::new(2)`, bare hands, and a level-two ore inside the square
- WHEN the primary voxel breaks
- THEN the ore MUST remain without a `VoxelBroken` or drop, and the other voxels MUST break

#### Scenario: Unbreakable neighbor
- GIVEN `AreaMiningPlugin::new(2)` and a voxel of hardness `0.0` inside the square
- WHEN the primary voxel breaks
- THEN that voxel MUST remain

### Requirement: Lossless partial drop collection
DropsPlugin MUST add only accepted quantities to the primary inventory, emit
ItemPickedUp only when a positive quantity was accepted, and report exactly that
quantity. The same drop entity MUST retain the unaccepted remainder. Fully
collected drops MUST despawn and MUST NOT produce duplicate pickup messages.

#### Scenario: One unit fits from a three-unit drop
- GIVEN a three-unit drop in pickup range and an inventory with room for one
- WHEN pickup runs
- THEN the inventory MUST gain one, one ItemPickedUp MUST report count 1,
  and the drop MUST retain two.
- WHEN room for two is freed and pickup runs again
- THEN the inventory MUST gain those two, one ItemPickedUp MUST report count 2,
  and the drop MUST disappear.
- WHEN further frames run
- THEN quantities and pickup messages MUST not be duplicated.

#### Scenario: Inventory accepts nothing
- GIVEN a three-unit drop and a full inventory
- WHEN pickup is attempted repeatedly
- THEN the drop MUST retain three and no successful pickup MUST be reported.
- WHEN capacity becomes available before expiry
- THEN the retained drop MUST be collectible exactly once.

## Drop lifecycle and default presentation

Added by `drop-lifecycle-visuals`, archived 2026-11-13.

### Requirement: Collector-independent expiration
The framework MUST decrement drop lifetime and despawn expired drops on every Update independently of collector count and Transform presence. Missing or ambiguous collectors MUST NOT generate pickup events.

#### Scenario: No collector or multiple collectors
- GIVEN drops with and without Transform, and zero or two collectors
- WHEN elapsed time reaches their remaining lifetime
- THEN all expired drops MUST despawn without pickup messages.

### Requirement: Explicit reusable drop visuals
An items-gated DropVisualPlugin<I> MUST be available via items and prelude as Default Implementation. It MUST attach a small cube with the item's color to positioned drops, using shared assets and no external assets or lights. It MUST NOT move drops, modify quantities, or install gameplay plugins. Existing custom Mesh3d or material components MUST be preserved.

#### Scenario: Spawn and lifetime
- GIVEN DropsPlugin<I>, DropVisualPlugin<I>, asset stores, and a mapped VoxelBroken
- WHEN one frame runs
- THEN the resulting positioned drop MUST have mesh, material, and visibility components.
- WHEN the drop is fully collected or expires
- THEN its render entity MUST disappear with it.

#### Scenario: Partial collection and asset reuse
- GIVEN two drops of the same item and limited inventory space
- WHEN one is partially collected
- THEN its visible remainder MUST persist with the same render handles.
- AND repeated spawns MUST reuse the mesh and item material.

#### Scenario: Opt-in and custom presentation
- GIVEN only DropsPlugin<I>
- WHEN a drop is spawned
- THEN no mesh or material MUST be added.
- GIVEN a custom mesh or material on a drop
- WHEN DropVisualPlugin<I> runs
- THEN the custom presentation MUST be left intact.

#### Scenario: Moving and replacing a rendered drop
- GIVEN a drop with default visual components
- WHEN attraction or game code changes its Transform
- THEN its GlobalTransform MUST reflect the current position in the same frame.
- WHEN the game replaces the mesh, material, or visibility
- THEN subsequent visual updates MUST preserve those components.

### Requirement: Optional idle motion for drop visuals
`DropVisualPlugin<I>` MUST initialize a `DropVisualConfig` resource without replacing one the game inserted earlier. Its default MUST produce no motion and MUST leave the default visual on the drop entity. A configuration produces motion when its spin is finite and non-zero, or when its bob amplitude is finite and non-zero and its bob period is finite and positive.

When motion is enabled at the time a drop's default visual is attached, the mesh and material MUST be placed on a single child entity marked `DropVisual`, using the same shared assets, and only that child's local transform MUST be animated. The drop's own `Transform` MUST NOT be written. The child MUST be despawned with its drop. Drops with their own `Mesh3d` or material MUST be left intact and MUST NOT get a child. Distinct drops SHOULD NOT move in unison. Setting the configuration back to no motion MUST return existing children to rest.

#### Scenario: Default configuration
- GIVEN `DropVisualPlugin<I>` and no `DropVisualConfig` inserted by the game
- WHEN a positioned drop is rendered and time advances
- THEN the mesh MUST be on the drop entity, the drop MUST have no `DropVisual` child, and its `Transform` MUST be unchanged

#### Scenario: Spin and bob
- GIVEN a configuration with spin and bob and a positioned drop
- WHEN frames run and time advances
- THEN exactly one `DropVisual` child MUST carry the mesh and material, its local rotation and Y offset MUST change, the offset MUST stay within the amplitude, and the drop's `Transform` MUST equal its initial value

#### Scenario: Shared assets and custom presentation
- GIVEN motion enabled, two drops of one item and a drop with its own mesh
- WHEN their visuals are attached
- THEN the two children MUST share mesh and material handles and have different phases, and the custom drop MUST keep its mesh and have no child

#### Scenario: Lifetime
- GIVEN a drop with an animated child
- WHEN the drop expires or is fully collected
- THEN no render entity for it MUST remain

#### Scenario: Motion disabled later
- GIVEN a drop with an animated child that has moved
- WHEN the configuration is set back to its default and a frame runs
- THEN the child's local transform MUST be the identity

## Inventory-backed hotbar icons

- ItemIconPalette<I> MUST explicitly associate an item with RGBA or a voxel's
  color; equality MUST NOT depend on shared item/voxel byte ids.
- Occupied slots MUST render a padded square or '?' fallback and every count,
  including one. Slot n MUST read container slot n without compacting empties.
- The selected item name MUST appear above the bar; empty, missing, or ambiguous
  content MUST display "Empty hands". Content/selection updates MUST NOT mutate
  inventory and MUST clear stale UI when a container disappears or is replaced.
- Legacy HotbarUiPlugin MUST still work without content or an inventory.
- Fourteen slots MUST fit one bottom-centered row, at most 50px per slot with
  default 4px gaps and at least 16px screen margins. Resize MUST update layout.
- Keys 1-9 and wheel wraparound MUST retain existing behavior across all slots.
- Native verification MUST cover 800x600, 1280x720, 1920x1080; checks and actual
  limitations MUST be recorded before requesting release authorization.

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

### Requirement: One definition of an ordinary drop
`DroppedItem::new(item, count)` MUST return a drop with velocity `DROP_SPAWN_VELOCITY` and lifetime `DROP_LIFETIME_SECS`. `spawn_dropped_item(commands, item, count, position)` MUST spawn that drop with a `Transform` at `position` and return its entity. While a `DropLifetime` resource exists, the lifetime of that spawned drop is the one of the requirement "One lifetime for every drop the framework makes". The drops of a broken voxel MUST be made the same way, so both have the same velocity and lifetime. `DROP_SPAWN_VELOCITY` MUST be `(0, 2, 0)` and `DROP_LIFETIME_SECS` MUST be `60`, the values used before this change.

#### Scenario: A drop made by the game
- GIVEN a game system that calls `spawn_dropped_item` at position P
- WHEN the commands are applied
- THEN one entity MUST exist with a `DroppedItem` of that item and count, the ordinary velocity and lifetime, and a `Transform` at P

#### Scenario: Same as a voxel drop
- GIVEN a drop from a broken voxel and a drop from `spawn_dropped_item`
- WHEN their velocity and lifetime are compared at spawn
- THEN they MUST be equal

#### Scenario: Collected like any other
- GIVEN a drop made with `spawn_dropped_item` next to the collector
- WHEN the magnet system runs
- THEN the item MUST enter the primary container and `ItemPickedUp` MUST be sent

### Requirement: Opt-in drops on death
`DeathDropsPlugin<I>` MUST NOT be part of any bundle. It MUST initialize `DeathDropsConfig` without replacing one the game inserted. For each `PlayerRespawned` it MUST turn every occupied slot of the `ContainerComponent<I>` on the `PrimaryContainer` entity into one drop at `died_at`, with the item and count of the slot and the lifetime and velocity of `DeathDropsConfig` (the lifetime of `DropLifetime` instead, while that resource exists), and MUST leave every slot empty and the capacity unchanged. The default `DeathDropsConfig` MUST equal the ordinary drop values. Without a primary container, or with an empty one, it MUST do nothing. Without the plugin a death MUST NOT change the inventory.

#### Scenario: Everything stays where the player died
- GIVEN a player carrying 5 of one item and 2 of another, and the plugin
- WHEN it dies at position P
- THEN two drops MUST exist at P with those items and counts, and the container MUST be empty with its capacity unchanged

#### Scenario: Nothing is collected back at once
- GIVEN the player carries the `ItemCollector` and dies far from its spawn point
- WHEN the frame of the death ends
- THEN the drops MUST still exist and the container MUST be empty

#### Scenario: Configured lifetime
- GIVEN `DeathDropsConfig` with a lifetime of 600 and zero velocity
- WHEN the player dies
- THEN each drop MUST have that lifetime and velocity

#### Scenario: Without the plugin
- GIVEN an app without `DeathDropsPlugin`
- WHEN the player dies
- THEN the container MUST keep its items and no drop MUST be spawned

### Requirement: One lifetime for every drop the framework makes
No plugin MUST insert `DropLifetime`. `DropLifetime::default()` MUST hold `DROP_LIFETIME_SECS`. While a `DropLifetime` resource exists, a drop spawned by the drops of a broken voxel, by `spawn_dropped_item` or by `DeathDropsPlugin<I>` MUST start with a lifetime of `DropLifetime::secs`, and `DeathDropsConfig::lifetime` MUST NOT be used; the velocity of a death drop MUST still come from `DeathDropsConfig`. While the resource does not exist, those drops MUST start with `DROP_LIFETIME_SECS`, and the drops of a death with `DeathDropsConfig::lifetime`.

The resource MUST be read when the drop is spawned. Inserting, changing or removing it MUST NOT change the lifetime of a drop that already exists. A `DroppedItem` component the caller inserts on the entity returned by `spawn_dropped_item`, after that call, MUST replace the lifetime. `DropLifetime::forever()` MUST hold `f32::INFINITY`, and a drop with that lifetime MUST NOT be despawned by expiry.

#### Scenario: The drop of a broken voxel
- GIVEN `DropLifetime::new(300.0)` and a drop table entry for a voxel
- WHEN that voxel is broken
- THEN its drop MUST start with a lifetime of 300 seconds

#### Scenario: A drop made by the game
- GIVEN `DropLifetime::new(15.0)`
- WHEN a system calls `spawn_dropped_item`
- THEN the drop MUST start with a lifetime of 15 seconds

#### Scenario: The drops of a death
- GIVEN `DropLifetime::new(900.0)`, `DeathDropsPlugin` and a `DeathDropsConfig` with lifetime 600 and zero velocity
- WHEN the player dies carrying items
- THEN each drop MUST start with a lifetime of 900 seconds and zero velocity

#### Scenario: All alike
- GIVEN `DropLifetime::new(900.0)`
- WHEN a voxel is broken and the player dies in the same frame
- THEN the drop of the voxel and the drop of the death MUST have the same lifetime

#### Scenario: No resource
- GIVEN an app where the game never inserted `DropLifetime`
- WHEN drops are spawned
- THEN the resource MUST NOT exist and each drop MUST last what it lasted before this change

#### Scenario: A change applies to later drops
- GIVEN a drop spawned without the resource
- WHEN `DropLifetime::new(300.0)` is inserted, a second drop is spawned, the resource is removed and a third drop is spawned
- THEN the lifetimes MUST be 60, 300 and 60 seconds

#### Scenario: A lifetime set by the caller
- GIVEN `DropLifetime::new(300.0)`
- WHEN a system calls `spawn_dropped_item` and then inserts a `DroppedItem` with lifetime 5 on that entity
- THEN the drop MUST have a lifetime of 5 seconds

#### Scenario: Forever
- GIVEN `DropLifetime::forever()` and a drop
- WHEN a long time passes
- THEN the drop MUST still exist

### Requirement: Fixed hotbar size
`HOTBAR_SLOTS` MUST be 9. `HotbarState::default()` MUST have 9 slots and
select slot 0. `HotbarState` MUST NOT expose a public constructor that takes
a size or a writable slot count. `selected()` MUST always be lower than
`slot_count()`: `select` clamps and `scroll` wraps.

#### Scenario: Default hotbar
- GIVEN an app with `HotbarPlugin` and no layout plugin
- WHEN the app starts
- THEN `HotbarState::slot_count()` MUST be 9 and `selected()` MUST be 0

#### Scenario: Out-of-range selection
- GIVEN a 9-slot hotbar
- WHEN `select(100)` is called
- THEN `selected()` MUST be 8

### Requirement: Dedicated layout plugin
`HotbarLayoutPlugin::new(slots)` MUST be the only public way to obtain a
`HotbarLayout` whose size is not `HOTBAR_SLOTS`. It MUST insert that layout
and a `HotbarState` of the same size whatever the order it is added in
relative to `HotbarPlugin`. A size of 0 MUST panic in `new`. No bundle MUST
add it.

#### Scenario: Larger hotbar through the plugin
- GIVEN an app with `HotbarPlugin` and `HotbarLayoutPlugin::new(14)`, in either order
- WHEN the app starts
- THEN `HotbarState::slot_count()` and `HotbarLayout::hotbar_slots()` MUST be 14

### Requirement: Player inventory
`PlayerInventory<I>` MUST be a component with private fields that holds
the hotbar slots and one equipment slot. `new()` and `default()` MUST give
`HOTBAR_SLOTS` empty hotbar slots and an empty equipment slot;
`with_layout(&layout)` MUST give `layout.hotbar_slots()` hotbar slots. Its
number of hotbar slots MUST NOT change after construction. Hotbar slot *i*
MUST be inventory hotbar slot *i*. `add`, `remove`, `count_of`, `is_full`
and the `Container<I>` implementation MUST work on the hotbar slots only;
the equipment slot MUST change only through the equipment methods.

#### Scenario: Pickup never fills the equipment slot
- GIVEN a player inventory whose 9 hotbar slots hold 9 distinct items and whose equipment slot is empty
- WHEN `add` is called with a new item
- THEN `add` MUST return the whole count and the equipment slot MUST stay empty

#### Scenario: Swap with the equipment slot
- GIVEN a player inventory with a stack in hotbar slot 2 and another in the equipment slot
- WHEN `swap_equipment_with_hotbar(2)` is called
- THEN the two stacks MUST have traded places and no item MUST be created or lost

### Requirement: Checked slot writes
`Inventory<I>` MUST keep its fields private. `set_slot`, the player
inventory's slot setters and `set_equipment` MUST reject an index out of
range, a zero count, a default or `is_empty` item, and a stack that would
take an item's total above `u32::MAX`, returning an error and changing
nothing. `remove_from_slot(index, n)` MUST take at most `n` from that slot
only and clear it at zero.

#### Scenario: Invalid stack rejected
- GIVEN an empty inventory of 9 slots
- WHEN `set_slot(3, Some(stack with count 0))` is called
- THEN it MUST return an error and slot 3 MUST stay empty

### Requirement: Framework systems read the player inventory
Pickup, tool stats, the placement adapter, crafting, death drops and the
hotbar content MUST read the unique `PlayerInventory<I>` entity; with none
or several they MUST do nothing, as before. Death drops MUST drop every
hotbar stack and the equipment stack.

#### Scenario: Death drops include the equipment
- GIVEN `DeathDropsPlugin<I>` and a player inventory with a stack in hotbar slot 0 and one in the equipment slot
- WHEN the player dies
- THEN two drops MUST be spawned and the player inventory MUST be empty

### Requirement: Neutral demo items
`DefaultItem` MUST hold only neutral demo items: the block items of the
default palette, coal, iron ingot, log, snowball and the wooden, stone and
iron pickaxes. It MUST NOT have asteroid items. Bytes 20, 21 and 22 MUST
decode to `DefaultItem::Empty`; every other byte keeps its meaning.

#### Scenario: Removed bytes
- GIVEN the bytes 20, 21 and 22
- WHEN each is decoded with `DefaultItem::from_byte`
- THEN each MUST give `DefaultItem::Empty`
