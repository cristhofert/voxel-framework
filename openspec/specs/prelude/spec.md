# Prelude Specification

## Purpose

Define what `voxel_framework::prelude` re-exports and how names left out of it
stay reachable.

Source of truth: this file. Last updated by archive of `trim-prelude` on 2026-12-14.

## Requirements

### Requirement: The prelude holds the game-facing surface
`voxel_framework::prelude` MUST re-export the plugins, the main resources,
components, messages, system sets and traits, and the free functions that are
the documented game-facing API. It MUST NOT re-export implementation helpers
used only inside their module, systems that only their plugin registers, or
low-level algorithms whose module path is their documented home (noise, mesh
generation, chunk files, collision primitives, occlusion).

#### Scenario: Internal helper is not in the prelude
- GIVEN a game that writes `use voxel_framework::prelude::*;`
- WHEN it names `sky_diamond_mesh`, `pick_weighted_index`, `chunk_aabb`,
  `light_rotation`, `select_active_lights` or any other name of the removal
  list in `design.md`
- THEN that name MUST NOT be in scope through the prelude

#### Scenario: Game-facing API is still in the prelude
- GIVEN a game that writes `use voxel_framework::prelude::*;`
- WHEN it names a plugin, `ChunkManager`, `ViewerPosition`, `tick_mining`,
  `try_place_voxel`, `raycast`, `set_stat` or `spawn_player`
- THEN the name MUST resolve without another import

### Requirement: Removed names stay reachable by module path
Every name removed from the prelude by this change MUST stay public at its
module path, with the same signature.

#### Scenario: Helper reached by module path
- GIVEN a game that needs `sky_brightness`
- WHEN it writes `use voxel_framework::skybox::sky_brightness;`
- THEN the import MUST compile

### Requirement: The profiling macro is not documented API
`profile_span!` MUST be `#[doc(hidden)]`. It SHOULD keep compiling where it
is used today.

#### Scenario: Crate documentation
- GIVEN `cargo doc` of the crate
- WHEN the crate root page is opened
- THEN `profile_span!` MUST NOT be listed
