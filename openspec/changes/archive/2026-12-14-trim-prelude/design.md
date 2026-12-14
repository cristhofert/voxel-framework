# Design — `trim-prelude`

## What stays in the prelude

The rule: a name is in the prelude when a game names it in ordinary code
without having chosen a low-level module.

- Every plugin, and the resources, components, messages, system sets and
  traits a game reads, writes, queries or orders against.
- Constants a game uses (`CHUNK_SIZE`, `INTERACTION_REACH`,
  `DROP_LIFETIME_SECS`, ...).
- Free functions that are the documented game-facing API: `tick_mining`,
  `stop_mining`, `try_place_voxel`, `tick_placement`, `raycast`,
  `get_voxel_at` / `set_voxel_at` / `get_state_at` / `set_state_at`,
  `record_voxel_edit`, `face_to_state`, the stat, effect and HUD helpers,
  `can_craft` / `try_craft`, `spawn_player`, `spawn_mob*`,
  `spawn_dropped_item`, `build_texture_array`, `placed_light_voxel`, the four
  chunk coordinate helpers.
- The player systems that the README and `player` rustdoc document for
  registering the player without `PlayerPlugin`: `player_look`,
  `player_move`, `player_resolve_collision`, `player_cursor_system`,
  `player_input_active`, `player_sync_viewer`, `camera_response_apply`,
  `camera_response_restore`.

## Removed from the prelude (51 names)

All stay `pub` at the module path shown.

| Module path | Names |
|---|---|
| `chunk::persistence` | `chunk_filename`, `load_chunk`, `save_chunk` |
| `noise` | `fbm`, `hash3`, `value_noise` |
| `mesh` | `ATTRIBUTE_FACE_EXPOSED`, `ATTRIBUTE_TEXTURE_LAYER`, `ChunkNeighbors`, `generate_chunk_material_meshes`, `generate_chunk_material_meshes_with_config`, `generate_chunk_mesh`, `generate_chunk_mesh_with_neighbors` |
| `generator` | `ChunkTask` |
| `generator::asteroid` | `DEFAULT_MINERAL_NOISE_FREQUENCY` |
| `world` | `is_chunk_occluded`, `capsule_overlaps_voxels`, `resolve_capsule_collision`, `resolve_sphere_collision`, `sphere_overlaps_voxels`, `mining_input_system`, `placement_input_system` (`items`), `mining_overlay_stage`, `mining_overlay_transform`, `update_mining_overlay` |
| `render` | `chunk_aabb` |
| `particles` | `ambient_particle_size`, `ambient_particle_state` |
| `skybox` | `generate_sky_layer`, `generate_sky_layout`, `pick_weighted_index`, `sky_brightness`, `sky_diamond_mesh`, `sky_twinkle_timing` |
| `lighting` | `light_rotation`, `placed_light_chunk`, `select_active_lights` |
| `items` (`items`) | `load_inventory`, `save_inventory` |
| `ui` | `crosshair_target_system` |
| `player` | `default_health_stat`, `health_system`, `player_chunks_loaded`, `player_rest_while_paused`, `respawn_system` |
| `player::persistence` | `load_spawn_position`, `save_spawn_position` |
| `settings` | `load_settings_system`, `save_settings_system`, `RENDER_DISTANCE_STEP`, `RENDER_DISTANCE_UNLOAD_MARGIN` |

## Decisions

- **Module path, not `pub(crate)`.** The issue allows either. Most helpers
  carry a public doctest or a README mention as a pure function a game may
  call for previews or tests (`sky_brightness`, `ambient_particle_state`,
  `mining_overlay_stage`). Making them crate-private would remove API rather
  than tidy the glob, and would turn doctests into unit tests. Removing them
  from the prelude only is the smaller break with the same effect on the
  glob.
- **`record_voxel_edit` stays.** #208 replaces the edit paths; touching it
  here would conflict with that work.
- **`PendingChunkMeshes` and `ChunkMeshBudget` stay.** The README tells games
  to read `PendingChunkMeshes::len()` and to insert `ChunkMeshBudget`.
- **`profile_span!` is `#[doc(hidden)]`, still `#[macro_export]`.** The
  crate's own modules call it through `crate::profile_span!`, which needs the
  export. Its `#[cfg(feature = "tracing")]` is evaluated in the calling crate,
  so it was never useful downstream; hiding it is enough.
- **Guard test.** `tests/prelude_surface.rs` scans `src/prelude.rs` for the
  removed names, imports each by its module path, and imports a sample of
  the kept API through the prelude.

No system, schedule or plugin wiring changes. No generic-type implications.
