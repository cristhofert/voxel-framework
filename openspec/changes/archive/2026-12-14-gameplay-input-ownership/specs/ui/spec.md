# UI — delta for `gameplay-input-ownership`

Adds one requirement. No existing requirement changes.

### Requirement: Mining progress is discarded while gameplay input is stopped
In every `Update` in which `GameplayInputSystems` does not run the mining system of `MiningInputPlugin`, the plugin MUST reset `MiningState` as `stop_mining` does, whatever condition stopped the set.

#### Scenario: Condition becomes false while mining
- GIVEN `MiningInputPlugin`, the left button held at a voxel, and progress above zero
- WHEN a run condition on `GameplayInputSystems` becomes false and `Update` runs
- THEN `MiningState` MUST have no target and zero progress, and the voxel MUST still be solid

#### Scenario: Mining resumes from zero
- GIVEN the progress was discarded that way
- WHEN the condition becomes true again and the button is still held at the same voxel
- THEN the progress MUST start again from zero
