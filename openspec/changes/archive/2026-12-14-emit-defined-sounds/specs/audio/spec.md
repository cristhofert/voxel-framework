# Audio — delta for `emit-defined-sounds`

Adds three requirements to the `audio` capability.

### Requirement: Mining sound while a voxel is mined
`SfxPlugin` MUST write an `SfxRequest` with `SfxEvent::Mining` at the voxel's position on the first `MiningProgress` of a voxel, and then each time `SfxConfig::mining_interval` seconds of mining have elapsed since the last one. A `MiningProgress` for a different position, or with lower progress than the previous one, MUST count as a new voxel. It MUST NOT write `Mining` for a `MiningProgress` with progress `1.0`. A non-finite or non-positive interval MUST keep only the first request of each voxel. The default interval SHALL be `0.25` seconds.

#### Scenario: Start of mining
- GIVEN `SfxPlugin`
- WHEN the first `MiningProgress` of a voxel arrives
- THEN one `Mining` request at that voxel's position MUST be written

#### Scenario: Repeats at the interval
- GIVEN an interval of 0.25 s and mining of one voxel in frames of 0.1 s
- WHEN six frames of progress arrive
- THEN `Mining` MUST be written in the first and the fourth frame only

#### Scenario: Break frame
- GIVEN mining in progress
- WHEN a `MiningProgress` with progress `1.0` arrives
- THEN no `Mining` request MUST be written for it

#### Scenario: New voxel
- GIVEN a `Mining` request for one voxel in the previous frame
- WHEN progress arrives for another position, or restarts lower on the same one
- THEN a `Mining` request MUST be written immediately

#### Scenario: Invalid interval
- GIVEN `mining_interval` NaN, infinite, zero or negative
- WHEN a voxel is mined for several frames
- THEN only its first `Mining` request MUST be written

### Requirement: Hotbar sound on selection change
With the `items` feature, `SfxPlugin` MUST write one `SfxRequest` with `SfxEvent::HotbarScroll` and no position for each `HotbarSelectionChanged`.

#### Scenario: Slot change
- GIVEN `SfxPlugin`
- WHEN a `HotbarSelectionChanged` is written
- THEN one `HotbarScroll` request MUST be written

### Requirement: Pickup sound
`DropsPlugin<V, I>` MUST write one `SfxRequest` with `SfxEvent::ItemPickup` at the position of the drop each time it writes `ItemPickedUp<I>`, and none when nothing was added to the container.

#### Scenario: Drop collected
- GIVEN a drop next to the item collector and room in the primary container
- WHEN the drop is collected
- THEN one `ItemPickup` request at the drop's position MUST be written

#### Scenario: Full container
- GIVEN a full primary container
- WHEN the collector touches a drop
- THEN no `ItemPickup` request MUST be written
