//! The prelude holds the game-facing surface; helpers stay reachable by
//! module path (issue #183).

/// Names removed from `voxel_framework::prelude` in 0.15. Each one stays
/// public at the module path checked in `removed_names_stay_reachable`.
const REMOVED_FROM_PRELUDE: &[&str] = &[
    // chunk files
    "chunk_filename",
    "load_chunk",
    "save_chunk",
    // noise
    "fbm",
    "hash3",
    "value_noise",
    // mesh generation
    "ATTRIBUTE_FACE_EXPOSED",
    "ATTRIBUTE_TEXTURE_LAYER",
    "ChunkNeighbors",
    "generate_chunk_material_meshes",
    "generate_chunk_material_meshes_with_config",
    "generate_chunk_mesh",
    "generate_chunk_mesh_with_neighbors",
    // generator internals
    "ChunkTask",
    "DEFAULT_MINERAL_NOISE_FREQUENCY",
    // world internals
    "is_chunk_occluded",
    "capsule_overlaps_voxels",
    "resolve_capsule_collision",
    "resolve_sphere_collision",
    "sphere_overlaps_voxels",
    "mining_input_system",
    "placement_input_system",
    "mining_overlay_stage",
    "mining_overlay_transform",
    "update_mining_overlay",
    // render
    "chunk_aabb",
    // particles
    "ambient_particle_size",
    "ambient_particle_state",
    // skybox
    "generate_sky_layer",
    "generate_sky_layout",
    "pick_weighted_index",
    "sky_brightness",
    "sky_diamond_mesh",
    "sky_twinkle_timing",
    // lighting
    "light_rotation",
    "placed_light_chunk",
    "select_active_lights",
    // items persistence
    "load_inventory",
    "save_inventory",
    // ui
    "crosshair_target_system",
    // player internals
    "default_health_stat",
    "health_system",
    "player_chunks_loaded",
    "player_rest_while_paused",
    "respawn_system",
    "load_spawn_position",
    "save_spawn_position",
    // settings internals
    "load_settings_system",
    "save_settings_system",
    "RENDER_DISTANCE_STEP",
    "RENDER_DISTANCE_UNLOAD_MARGIN",
];

/// Identifiers of the `pub use` items of `src/prelude.rs`, comments removed.
fn prelude_identifiers() -> Vec<String> {
    let source = include_str!("../../src/prelude.rs");
    let code: String = source
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    code.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

#[test]
fn prelude_does_not_reexport_internal_helpers() {
    let identifiers = prelude_identifiers();
    let leaked: Vec<&str> = REMOVED_FROM_PRELUDE
        .iter()
        .copied()
        .filter(|name| identifiers.iter().any(|id| id == name))
        .collect();
    assert!(leaked.is_empty(), "still in the prelude: {leaked:?}");
}

#[test]
#[allow(unused_imports)]
fn prelude_keeps_the_game_facing_api() {
    #[cfg(feature = "ui")]
    use voxel_framework::prelude::set_hud_value;
    use voxel_framework::prelude::{
        CHUNK_SIZE, ChunkManager, INTERACTION_REACH, PendingChunkMeshes, ViewerPosition,
        apply_effect, build_texture_array, get_voxel_at, placed_light_voxel, player_cursor_system,
        player_input_active, player_look, player_sync_viewer, raycast, set_stat, set_voxel_at,
        stop_mining, tick_mining, tick_placement, try_place_voxel, world_to_chunk_coord,
    };
}

#[test]
#[allow(unused_imports)]
fn removed_names_stay_reachable() {
    use voxel_framework::chunk::persistence::{chunk_filename, load_chunk, save_chunk};
    use voxel_framework::generator::ChunkTask;
    #[cfg(feature = "asteroid")]
    use voxel_framework::generator::asteroid::DEFAULT_MINERAL_NOISE_FREQUENCY;
    #[cfg(feature = "items")]
    use voxel_framework::interaction::placement_input_system;
    use voxel_framework::interaction::{
        mining_input_system, mining_overlay_stage, mining_overlay_transform, update_mining_overlay,
    };
    #[cfg(feature = "items")]
    use voxel_framework::items::{load_inventory, save_inventory};
    use voxel_framework::lighting::{light_rotation, placed_light_chunk, select_active_lights};
    use voxel_framework::mesh::{
        ATTRIBUTE_FACE_EXPOSED, ATTRIBUTE_TEXTURE_LAYER, ChunkNeighbors,
        generate_chunk_material_meshes, generate_chunk_material_meshes_with_config,
        generate_chunk_mesh, generate_chunk_mesh_with_neighbors,
    };
    use voxel_framework::noise::{fbm, hash3, value_noise};
    use voxel_framework::particles::{ambient_particle_size, ambient_particle_state};
    use voxel_framework::player::persistence::{load_spawn_position, save_spawn_position};
    use voxel_framework::player::{
        default_health_stat, health_system, player_chunks_loaded, player_rest_while_paused,
        respawn_system,
    };
    use voxel_framework::render::chunk_aabb;
    use voxel_framework::settings::{
        RENDER_DISTANCE_STEP, RENDER_DISTANCE_UNLOAD_MARGIN, load_settings_system,
        save_settings_system,
    };
    use voxel_framework::skybox::{
        generate_sky_layer, generate_sky_layout, pick_weighted_index, sky_brightness,
        sky_diamond_mesh, sky_twinkle_timing,
    };
    #[cfg(feature = "ui")]
    use voxel_framework::ui::crosshair_target_system;
    use voxel_framework::world::{
        capsule_overlaps_voxels, is_chunk_occluded, resolve_capsule_collision,
        resolve_sphere_collision, sphere_overlaps_voxels,
    };
}

/// Types moved to private modules to remove the module cycles (issue #234)
/// stay reachable at every public path they had, as the same type.
#[test]
fn types_moved_to_break_cycles_keep_their_paths() {
    use std::any::TypeId;

    let _: voxel_framework::generator::GeneratorSystems =
        voxel_framework::generator::GeneratorSystems;
    assert_eq!(
        TypeId::of::<voxel_framework::mesh::MeshSystems>(),
        TypeId::of::<voxel_framework::prelude::MeshSystems>()
    );
    assert_eq!(
        TypeId::of::<voxel_framework::mesh::PendingChunkMeshes>(),
        TypeId::of::<voxel_framework::mesh::systems::PendingChunkMeshes>()
    );
    assert_eq!(
        voxel_framework::mesh::ATTRIBUTE_TEXTURE_LAYER.id,
        voxel_framework::render::material::ATTRIBUTE_TEXTURE_LAYER.id
    );
    assert_eq!(
        TypeId::of::<voxel_framework::audio::SfxEvent>(),
        TypeId::of::<voxel_framework::prelude::SfxEvent>()
    );
    assert_eq!(
        TypeId::of::<voxel_framework::audio::SfxRequest>(),
        TypeId::of::<voxel_framework::prelude::SfxRequest>()
    );
    assert_eq!(
        TypeId::of::<voxel_framework::audio::PitchedSfxRequest>(),
        TypeId::of::<voxel_framework::prelude::PitchedSfxRequest>()
    );
    assert_eq!(
        TypeId::of::<voxel_framework::interaction::VoxelBroken>(),
        TypeId::of::<voxel_framework::interaction::mining::VoxelBroken>()
    );
    assert_eq!(
        TypeId::of::<voxel_framework::interaction::VoxelPlaced>(),
        TypeId::of::<voxel_framework::interaction::placement::VoxelPlaced>()
    );
    #[cfg(feature = "items")]
    {
        use voxel_framework::items::inventory::ItemType as InventoryItemType;
        fn is_item_type<I: voxel_framework::items::ItemType + InventoryItemType>() {}
        is_item_type::<voxel_framework::items::DefaultItem>();
        assert_eq!(
            TypeId::of::<voxel_framework::items::DefaultItem>(),
            TypeId::of::<voxel_framework::items::inventory::DefaultItem>()
        );
    }
}
