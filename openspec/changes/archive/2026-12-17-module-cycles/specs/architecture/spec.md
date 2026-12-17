# Architecture — delta for `module-cycles`

Modifies the requirement "No new module cycles": the baseline of known
cycle edges is now empty, so the test fails on every cycle. Renamed to
"No module cycles". The scenarios "New cycle" and "The cycles of the issue"
are kept; one scenario is added.

### Requirement: No module cycles
An integration test MUST compute the dependency graph of the top-level
modules of `src/` from `crate::<module>` paths in non-comment code outside
`#[cfg(test)]` modules, and MUST fail when an edge lies on a cycle. The
graph MUST have no cycle: the baseline of known cycle edges MUST be empty.
The edges `player` → `ui`, `settings` → `ui`, `mobs` → `lighting` and
`world` → `crafting` MUST NOT come back, and `pause` MUST NOT depend on
`ui`, `player` or `settings`.

A type moved to break a cycle MUST stay reachable at every public path it
had, as the same type.

#### Scenario: New cycle
- GIVEN a module `a` that depends on `b`
- WHEN code in `b` starts using `crate::a`
- THEN the test MUST fail and name the edge `b -> a`

#### Scenario: The cycles of the issue
- GIVEN the sources of this change
- WHEN the test computes the graph
- THEN `player` MUST NOT reach `ui` through a direct edge and `settings` MUST NOT depend on `ui`

#### Scenario: Moved types keep their paths
- GIVEN a game that imports `voxel_framework::audio::SfxRequest`,
  `voxel_framework::items::inventory::ItemType`,
  `voxel_framework::interaction::VoxelBroken`,
  `voxel_framework::generator::GeneratorSystems`,
  `voxel_framework::mesh::{MeshSystems, PendingChunkMeshes, ATTRIBUTE_TEXTURE_LAYER}`
- WHEN it is compiled against this change
- THEN it MUST compile unchanged
