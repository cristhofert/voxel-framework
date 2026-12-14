# Content — delta for `place-held-item`

Adds two requirements to the `content` capability.

### Requirement: Voxel placed by an item
An `ItemDefinition` MAY name the voxel the item places (`places`). `ItemRegistry::voxel_for` MUST return that voxel for the item, and MUST return nothing for an item without a definition, for a definition without a voxel, and for a definition that names air.

#### Scenario: Placeable and plain items
- GIVEN dirt defined as placing the dirt voxel and coal defined without a voxel
- WHEN `voxel_for` is asked for dirt, coal and an undefined item
- THEN it MUST return the dirt voxel, nothing, and nothing

### Requirement: The placement adapter places the held item
On a right-button press, `PlacementInputPlugin<V, I>` MUST place the voxel of the item in the selected hotbar slot of the `PrimaryContainer` at the free voxel in front of the face the camera ray hits within `INTERACTION_REACH` (6 world units), and MUST remove one unit of that slot when the placement succeeds. It MUST place nothing and consume nothing when the slot is empty, when the item places no voxel, during the cooldown, or when the placement fails.

#### Scenario: Place the held item
- GIVEN three dirt in the selected slot, registered as placing the dirt voxel
- WHEN the player presses the right button facing a wall within reach, after the cooldown
- THEN a dirt voxel MUST appear in front of the wall and the slot MUST hold two dirt

#### Scenario: The last unit empties the slot
- GIVEN one dirt in the selected slot
- WHEN it is placed
- THEN the slot MUST be empty

#### Scenario: Nothing to place
- GIVEN an empty selected slot, or coal (no voxel) in it
- WHEN the player presses the right button
- THEN no voxel MUST be placed and the inventory MUST not change

#### Scenario: Cooldown
- GIVEN dirt in the selected slot and a placement in the previous frame
- WHEN the player presses the right button before the cooldown ends
- THEN no voxel MUST be placed and the slot MUST keep its count

#### Scenario: Reach
- GIVEN a wall farther than `INTERACTION_REACH` (6 world units)
- WHEN the player presses the right button
- THEN nothing MUST be placed
