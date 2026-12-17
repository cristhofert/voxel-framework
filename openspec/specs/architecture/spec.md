# Architecture Specification

## Purpose

Define the dependencies between the top-level modules of the crate: which module
owns shared state such as the pause, and which dependencies are not allowed.

Source of truth: this file. Last updated by archive of `plugin-dependency-direction` on 2026-12-14.

## Requirements

### Requirement: Engine pause state
The crate MUST provide an Engine module `pause` with a Bevy state
`PauseState { Playing, Paused }` (default `Playing`) and a `PausePlugin` that
registers it. `PausePlugin` MUST run `GameplayInputSystems` only while the
state is `Playing`, and MUST release every mouse button when the state
becomes `Playing`. Adding `PausePlugin` more than once through other plugins
MUST NOT fail. No convenience bundle MUST add it.

#### Scenario: Game pause without the menu
- GIVEN `PausePlugin` and the hotbar input adapter, without `PauseMenuPlugin`
- WHEN the game sets `PauseState::Paused` and a digit key is pressed
- THEN the hotbar selection MUST NOT change

#### Scenario: Button held through resume
- GIVEN the left button held while `Paused`
- WHEN the state becomes `Playing`
- THEN `ButtonInput<MouseButton>` MUST report the button as not pressed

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

### Requirement: Generic UI bundle names no item type
`UiPlugin` MUST NOT add a plugin that is generic over an item type.

#### Scenario: Own item type
- GIVEN an app with `UiPlugin` and the `items` feature
- WHEN it is built
- THEN `ShowPickupNotification<DefaultItem>` MUST NOT be registered
