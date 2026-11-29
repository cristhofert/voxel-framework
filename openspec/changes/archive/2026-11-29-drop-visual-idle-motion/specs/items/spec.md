# Items — delta for `drop-visual-idle-motion`

Adds one requirement next to "Explicit reusable drop visuals", which is
unchanged: the plugin still MUST NOT move drops.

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
