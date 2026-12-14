//! Mesh generation system that responds to chunk modification events.
//!
//! [`chunk_mesh_system`] listens for [`ChunkModified`] messages, retrieves
//! the chunk entity from [`ChunkManager`], runs the greedy mesher at the
//! appropriate LOD level, and either updates an existing [`Mesh`] asset handle
//! or inserts the full set of render components (`Mesh3d`, `MeshMaterial3d`,
//! `Transform`, `Visibility`, AABB, [`ChunkLod`]).
//!
//! [`lod_update_system`] runs every frame, recomputes the LOD level for every
//! rendered chunk based on distance to the viewer, and emits [`ChunkModified`]
//! when the level changes so that `chunk_mesh_system` regenerates the mesh.

use bevy::camera::primitives::Aabb;
use bevy::prelude::*;

use crate::chunk::{CHUNK_SIZE, Chunk, ChunkCoord, ChunkCoordComp, ChunkLod};
use crate::render::material::{ChunkMaterial, ChunkMaterialHandle, ChunkRendered};
use crate::render::terrain::{ChunkMaterialSection, TerrainMaterials};
use crate::voxel::{TerrainMaterialId, VoxelType};
use crate::world::WorldStorage;
use crate::world::persistence::{PersistenceConfig, chunk_dir, save_chunk_to_dir};
use crate::world::{ChunkManager, ChunkModified, ChunkUnloadRequest, ViewerPosition};

use super::lod::{compute_lod, compute_lod_with_hysteresis, lod_to_step};
use super::neighbor::generate_chunk_material_meshes_with;
use super::{ChunkNeighbors, MeshConfig};

// ─── EmptyMesh ────────────────────────────────────────────────────────────────

/// Marker component attached to chunk entities whose last meshing pass produced
/// zero vertices (all faces were culled by loaded neighbors).
///
/// When a neighbor subsequently loads and triggers a re-mesh that produces
/// geometry, [`chunk_mesh_system`] removes this marker and propagates a
/// [`ChunkModified`] event to all six neighbors so they too can re-evaluate
/// their border faces.  This enables recursive multi-layer propagation: each
/// chunk that transitions from empty → non-empty signals its neighbors, which
/// may then transition themselves the following frame.
#[derive(Component)]
pub struct EmptyMesh;

// ─── PendingNeighborRemesh ────────────────────────────────────────────────────

/// Staging buffer for neighbor re-mesh requests emitted by [`chunk_mesh_system`].
///
/// `chunk_mesh_system` reads `MessageReader<ChunkModified>` (which requires
/// `Res` access to the message storage) and therefore cannot hold a
/// `MessageWriter<ChunkModified>` (which requires `ResMut`) in the same system
/// without triggering a Bevy B0002 access-conflict panic.
///
/// Instead, newly-rendered chunks push their six neighbor coords here, and
/// [`flush_neighbor_remesh_system`] drains the buffer and emits the
/// `ChunkModified` messages in a separate, sequentially-ordered system.
#[derive(Resource, Default)]
pub struct PendingNeighborRemesh(pub Vec<ChunkCoord>);

// ─── ChunkMeshBudget ──────────────────────────────────────────────────────────

/// Upper bound on how many chunks [`chunk_mesh_system`] meshes in one frame.
///
/// Building a mesh runs on the main thread. When a whole region finishes
/// loading at once (the initial load, or a fast move into unloaded terrain)
/// thousands of chunks ask for a mesh in the same frame; without a bound that
/// frame takes as long as all of them together. With the budget, the excess
/// waits in [`PendingChunkMeshes`] and is meshed on the following frames,
/// nearest to the viewer first.
///
/// [`MeshPlugin`](crate::mesh::MeshPlugin) inserts the default. Insert your own
/// value to trade load time against frame time:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
///     // Smoother frames, slower fill-in.
///     .insert_resource(ChunkMeshBudget::new(16));
/// ```
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChunkMeshBudget {
    /// Meshes built per frame at most. `0` is treated as `1`, so meshing
    /// always makes progress. Chunks that turn out to need no geometry (all
    /// air, or no longer loaded) do not count.
    pub max_chunks_per_frame: usize,
}

impl ChunkMeshBudget {
    /// Default number of chunks meshed per frame.
    pub const DEFAULT_MAX_CHUNKS_PER_FRAME: usize = 64;

    /// How many chunks without geometry to build (all air, unloaded, or not
    /// attached yet) may be visited for each unit of the budget. Those cost a
    /// small fraction of a real mesh.
    const CHEAP_CHUNKS_PER_MESH: usize = 16;

    /// No bound: every requested chunk is meshed in the frame it was
    /// requested, as before this budget existed.
    pub const UNLIMITED: Self = Self {
        max_chunks_per_frame: usize::MAX,
    };

    /// Meshes at most `max_chunks_per_frame` chunks per frame.
    pub const fn new(max_chunks_per_frame: usize) -> Self {
        Self {
            max_chunks_per_frame,
        }
    }
}

impl Default for ChunkMeshBudget {
    fn default() -> Self {
        Self::new(Self::DEFAULT_MAX_CHUNKS_PER_FRAME)
    }
}

// ─── PendingChunkMeshes ───────────────────────────────────────────────────────

/// Chunks waiting for [`chunk_mesh_system`] to (re)build their mesh.
///
/// Every [`ChunkModified`] coord enters this queue once (duplicates are
/// merged) and leaves it when the mesh system reaches it under
/// [`ChunkMeshBudget`]. Neighbour remeshes staged by the mesh system are
/// queued here as soon as they are flushed, so the queue is empty only when
/// meshing has caught up, which is what [`loading_progress_system`](crate::world::loading::loading_progress_system)
/// waits for before it reports the world ready.
#[derive(Resource, Debug, Default)]
pub struct PendingChunkMeshes {
    order: Vec<ChunkCoord>,
    queued: bevy::platform::collections::HashSet<ChunkCoord>,
    /// Set while the mesh system cannot build anything (no chunk material).
    stalled: bool,
}

impl PendingChunkMeshes {
    /// Number of chunks waiting for a mesh.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// `true` when no chunk is waiting for a mesh.
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// `true` while meshing cannot proceed because no chunk material exists
    /// (for example a headless app with [`MeshPlugin`](crate::mesh::MeshPlugin)
    /// but no render setup). Requests are kept, but nothing will consume them,
    /// so callers waiting for the queue to drain should not wait.
    pub fn is_stalled(&self) -> bool {
        self.stalled
    }

    /// `true` if `coord` is waiting for a mesh.
    pub fn contains(&self, coord: ChunkCoord) -> bool {
        self.queued.contains(&coord)
    }

    /// Queues `coord` unless it is already waiting.
    pub(crate) fn push(&mut self, coord: ChunkCoord) {
        if self.queued.insert(coord) {
            self.order.push(coord);
        }
    }

    /// Orders the backlog nearest to `viewer` first.
    ///
    /// Skipped while everything fits in one frame (`len() <= max`): then the
    /// chunks are processed in the order they were requested.
    fn prioritize(&mut self, max: usize, viewer: Vec3) {
        if self.order.len() <= max {
            return;
        }
        let chunk_size = CHUNK_SIZE as f32;
        let distance = |coord: &ChunkCoord| {
            let center = coord.as_vec3() * chunk_size + Vec3::splat(chunk_size * 0.5);
            center.distance_squared(viewer)
        };
        self.order
            .sort_unstable_by(|a, b| distance(a).total_cmp(&distance(b)));
    }

    /// Keeps only the queued chunks for which `keep` returns `true`.
    fn retain(&mut self, mut keep: impl FnMut(ChunkCoord) -> bool) {
        let queued = &mut self.queued;
        self.order.retain(|&coord| {
            let kept = keep(coord);
            if !kept {
                queued.remove(&coord);
            }
            kept
        });
    }

    /// Drops the first `count` chunks of the backlog: the ones just processed.
    fn finish(&mut self, count: usize) {
        for coord in self.order.drain(..count) {
            self.queued.remove(&coord);
        }
    }
}

// ─── chunk_mesh_system ────────────────────────────────────────────────────────

/// Regenerates the mesh for any chunk that received a [`ChunkModified`] message.
///
/// Requests are first merged into [`PendingChunkMeshes`]. Each frame at most
/// [`ChunkMeshBudget::max_chunks_per_frame`] of them are processed, nearest to
/// the viewer first; the rest wait for the following frames. This keeps a
/// frame short when a whole region asks for meshes at once. Without a
/// [`ChunkMeshBudget`] resource the default budget applies, and without a
/// [`PendingChunkMeshes`] resource the backlog is kept inside the system.
///
/// For each processed coord this system:
///
/// 1. Looks up the entity in [`ChunkManager`].
/// 2. Fetches its [`Chunk<V>`] component.
/// 3. Computes the LOD level from the viewer distance using [`compute_lod`].
/// 4. Builds a [`ChunkNeighbors`] struct from the six adjacent chunks.
/// 5. Runs the neighbor-aware greedy mesher
///    ([`generate_chunk_material_meshes`](super::generate_chunk_material_meshes)) at the step size for that LOD level.
/// 6. **Update path** — if the entity already has a `Mesh3d` handle, replaces
///    the mesh asset data in-place and updates the [`ChunkLod`] component.
/// 7. **First-time path** — otherwise, allocates a new handle and inserts
///    `Mesh3d`, `MeshMaterial3d<StandardMaterial>` or `MeshMaterial3d<ChunkMaterial>`,
///    `Transform`, `Visibility`, AABB, [`ChunkRendered`], and [`ChunkLod`].
///
/// If the chunk material has not been created yet, requests stay queued and
/// are processed once it exists. A request for a chunk that is no longer
/// loaded is dropped.
pub fn chunk_mesh_system<V: VoxelType>(
    mut commands: Commands,
    mut modified_reader: MessageReader<ChunkModified>,
    mut pending_neighbors: ResMut<PendingNeighborRemesh>,
    manager: Res<ChunkManager>,
    chunk_material: Res<ChunkMaterialHandle>,
    viewer: Res<ViewerPosition>,
    mut meshes: ResMut<Assets<Mesh>>,
    chunks: Query<(
        &Chunk<V>,
        Option<&Mesh3d>,
        Option<&ChunkLod>,
        Has<EmptyMesh>,
        Has<ChunkRendered>,
    )>,
    terrain: Option<Res<TerrainMaterials>>,
    mesh_config: Option<Res<MeshConfig>>,
    children: Query<&Children>,
    sections: Query<(&ChunkMaterialSection, &Mesh3d)>,
    budget: Option<Res<ChunkMeshBudget>>,
    shared_queue: Option<ResMut<PendingChunkMeshes>>,
    mut local_queue: Local<PendingChunkMeshes>,
) {
    crate::profile_span!("voxel::mesh::chunk_mesh");

    // Merge this frame's requests into the backlog before anything can return
    // early, so a request is never lost with its message.
    let mut shared_queue = shared_queue;
    let queue: &mut PendingChunkMeshes = match shared_queue.as_deref_mut() {
        Some(queue) => queue,
        None => &mut local_queue,
    };
    for &ChunkModified(coord) in modified_reader.read() {
        queue.push(coord);
    }

    // Determine which material path is active.
    // Custom (texture array) takes priority; fall back to StandardMaterial.
    let use_custom = chunk_material.custom.is_some();
    let has_material = chunk_material.custom.is_some() || chunk_material.standard.is_some();
    queue.stalled = !has_material;
    if !has_material {
        // Material not set up: keep the requests for later, but forget the
        // chunks that were unloaded meanwhile so the backlog stays bounded.
        queue.retain(|coord| manager.is_loaded(coord));
        return;
    }

    let chunk_size_f = CHUNK_SIZE as f32;
    let config = mesh_config.as_deref().copied().unwrap_or_default();

    // Face direction offsets: index matches ChunkNeighbors.faces convention.
    // [+Y, -Y, +X, -X, +Z, -Z]
    const NEIGHBOR_OFFSETS: [IVec3; 6] = [
        IVec3::new(0, 1, 0),  // 0: +Y
        IVec3::new(0, -1, 0), // 1: -Y
        IVec3::new(1, 0, 0),  // 2: +X
        IVec3::new(-1, 0, 0), // 3: -X
        IVec3::new(0, 0, 1),  // 4: +Z
        IVec3::new(0, 0, -1), // 5: -Z
    ];

    // For each face index i, the adjacent chunk's face that touches ours is
    // the opposite direction. The face convention pairs are (0,1), (2,3), (4,5),
    // so opposite = i ^ 1.

    let max_chunks = budget
        .map(|budget| budget.max_chunks_per_frame)
        .unwrap_or(ChunkMeshBudget::DEFAULT_MAX_CHUNKS_PER_FRAME)
        .max(1);

    // Chunks with nothing to mesh (unloaded, not attached yet, all air) cost
    // very little, so they get a much larger allowance than real meshes.
    let max_visited = max_chunks.saturating_mul(ChunkMeshBudget::CHEAP_CHUNKS_PER_MESH);

    queue.prioritize(max_chunks, viewer.position);
    let mut visited = 0;
    let mut meshed = 0;

    while visited < queue.order.len() && meshed < max_chunks && visited < max_visited {
        let coord = queue.order[visited];
        visited += 1;

        let Some(entity) = manager.get_entity(coord) else {
            // Entity not registered — task may have been cancelled or coord
            // arrived out of order; ignore.
            continue;
        };

        let Ok((chunk, maybe_mesh3d, _maybe_lod, has_empty_mesh, was_rendered)) =
            chunks.get(entity)
        else {
            // Chunk component not yet attached — deferred command not flushed yet.
            // Re-queue so we retry next frame when the component is available.
            pending_neighbors.0.push(coord);
            continue;
        };

        // The child entities that draw this chunk's registered terrain
        // materials, as they are before this remesh.
        let existing_sections: Vec<(Entity, TerrainMaterialId, &Mesh3d)> = children
            .get(entity)
            .map(|children| {
                children
                    .iter()
                    .filter_map(|child| {
                        let (section, mesh3d) = sections.get(child).ok()?;
                        Some((child, section.material, mesh3d))
                    })
                    .collect()
            })
            .unwrap_or_default();

        // Helper: remove all material-related render components from an entity.
        // Both MeshMaterial3d variants must be removed regardless of which path
        // is currently active, because the entity might have been created under
        // the other path (e.g. if ChunkTextureArray was inserted mid-session).
        let remove_render = |cmd: &mut EntityCommands| {
            cmd.remove::<(
                Mesh3d,
                MeshMaterial3d<StandardMaterial>,
                MeshMaterial3d<ChunkMaterial>,
                ChunkRendered,
                ChunkLod,
            )>();
        };

        // Skip meshing entirely for all-air chunks — no render components needed.
        if chunk.is_empty() {
            if was_rendered {
                // Chunk was previously non-empty (e.g. all voxels mined out);
                // strip render components so it becomes invisible.
                let mut ec = commands.entity(entity);
                remove_render(&mut ec);
                for &(section, _, _) in &existing_sections {
                    commands.entity(section).despawn();
                }
                // Notify neighbors — they may now have exposed border faces.
                for &offset in &NEIGHBOR_OFFSETS {
                    let neighbor_coord = coord + offset;
                    if manager.is_loaded(neighbor_coord) {
                        pending_neighbors.0.push(neighbor_coord);
                    }
                }
            } else if !has_empty_mesh {
                // First time seeing this air chunk — notify neighbors so they
                // can generate faces that border this empty space.
                commands.entity(entity).insert(EmptyMesh);
                for &offset in &NEIGHBOR_OFFSETS {
                    let neighbor_coord = coord + offset;
                    if manager.is_loaded(neighbor_coord) {
                        pending_neighbors.0.push(neighbor_coord);
                    }
                }
            }
            continue;
        }

        // Compute LOD from the chunk center to the viewer.
        let chunk_center = coord.as_vec3() * chunk_size_f + Vec3::splat(chunk_size_f * 0.5);
        let lod = compute_lod(chunk_center, viewer.position);
        let lod_step = lod_to_step(lod);

        // Clamp the step to the minimum among this chunk and all loaded neighbors
        // to prevent border cracks when adjacent chunks have finer LOD levels.
        let effective_step = {
            let mut min_step = lod_step;
            for &offset in &NEIGHBOR_OFFSETS {
                let neighbor_coord = coord + offset;
                if let Some(neighbor_entity) = manager.get_entity(neighbor_coord)
                    && let Ok((_, _, Some(neighbor_lod), _, _)) = chunks.get(neighbor_entity)
                {
                    let neighbor_step = lod_to_step(neighbor_lod.0);
                    min_step = min_step.min(neighbor_step);
                }
            }
            min_step
        };

        // Build ChunkNeighbors from the six adjacent loaded chunks.
        let mut neighbors = ChunkNeighbors::<V>::default();
        for (face_index, &offset) in NEIGHBOR_OFFSETS.iter().enumerate() {
            let neighbor_coord = coord + offset;
            if let Some(neighbor_entity) = manager.get_entity(neighbor_coord)
                && let Ok((neighbor_chunk, _, _, _, _)) = chunks.get(neighbor_entity)
            {
                // The face of the neighbor that is adjacent to our face_index
                // is the opposite direction: face_index ^ 1.
                let opposite_face = face_index ^ 1;
                neighbors.faces[face_index] = Some(neighbor_chunk.border_slice(opposite_face));
            }
        }

        // Run the neighbor-aware greedy mesher at the effective LOD step.
        // Faces of a registered terrain material go to a mesh of their own
        // (`Some(id)`); every other face goes to the chunk's own mesh (`None`).
        meshed += 1;
        let material_meshes = generate_chunk_material_meshes_with(
            chunk,
            &neighbors,
            effective_step,
            &config,
            &|voxel: V| {
                let id = voxel.material();
                terrain
                    .as_deref()
                    .is_some_and(|terrain| terrain.contains(id))
                    .then_some(id)
            },
        );

        if material_meshes.is_empty() {
            // Mesher produced no geometry (e.g. all faces are hidden by neighbors).
            // Remove render components if they were previously attached.
            if was_rendered {
                let mut ec = commands.entity(entity);
                remove_render(&mut ec);
                for &(section, _, _) in &existing_sections {
                    commands.entity(section).despawn();
                }
            }
            // Tag this entity so we know its mesh is empty. When a neighbor
            // loads later and triggers another re-mesh that produces geometry,
            // we propagate the signal to our own neighbors at that point.
            if !has_empty_mesh {
                commands.entity(entity).insert(EmptyMesh);
            }
            continue;
        }

        // AABB sized to the full chunk extent for frustum culling.
        let aabb = Aabb::from_min_max(Vec3::ZERO, Vec3::splat(chunk_size_f));

        // Components of the chunk as a whole. The chunk entity carries the
        // transform and visibility its material sections inherit, even when
        // it has no mesh of its own.
        if was_rendered {
            // Update the LOD component to reflect the current level.
            commands.entity(entity).insert(ChunkLod(lod));
        } else {
            // World-space origin of this chunk's minimum corner.
            let translation = coord.as_vec3() * chunk_size_f;
            commands.entity(entity).insert((
                Transform::from_translation(translation),
                Visibility::default(),
                ChunkRendered,
                ChunkLod(lod),
            ));
        }

        let mut own_mesh = None;
        let mut section_meshes = Vec::new();
        for (material, mesh) in material_meshes {
            match material {
                None => own_mesh = Some(mesh),
                Some(id) => section_meshes.push((id, mesh)),
            }
        }

        // The chunk's own mesh: faces drawn with the shared chunk material.
        match (own_mesh, maybe_mesh3d) {
            (Some(new_mesh), Some(mesh3d)) => {
                // Update path: reuse the existing handle, replace asset data.
                if let Some(existing) = meshes.get_mut(&mesh3d.0) {
                    *existing = new_mesh;
                }
            }
            (Some(new_mesh), None) => {
                // First-time path: allocate a new handle.
                let mesh_handle = meshes.add(new_mesh);
                let mut entity_cmd = commands.entity(entity);
                if use_custom {
                    // Texture-array path.
                    let mat = chunk_material.custom.as_ref().unwrap().clone();
                    entity_cmd.insert((Mesh3d(mesh_handle), MeshMaterial3d(mat), aabb));
                } else {
                    // Fallback StandardMaterial path.
                    let mat = chunk_material.standard.as_ref().unwrap().clone();
                    entity_cmd.insert((Mesh3d(mesh_handle), MeshMaterial3d(mat), aabb));
                }
            }
            (None, Some(_)) => {
                // Every remaining face belongs to a registered material.
                commands.entity(entity).remove::<(
                    Mesh3d,
                    MeshMaterial3d<StandardMaterial>,
                    MeshMaterial3d<ChunkMaterial>,
                )>();
            }
            (None, None) => {}
        }

        // One child entity per registered material present in the chunk.
        for &(section, material, _) in &existing_sections {
            if !section_meshes.iter().any(|(id, _)| *id == material) {
                commands.entity(section).despawn();
            }
        }
        for (material, new_mesh) in section_meshes {
            let existing = existing_sections
                .iter()
                .find(|(_, id, _)| *id == material)
                .map(|(_, _, mesh3d)| *mesh3d);
            if let Some(mesh3d) = existing {
                if let Some(existing) = meshes.get_mut(&mesh3d.0) {
                    *existing = new_mesh;
                }
            } else if let Some(terrain) = terrain.as_deref() {
                let mut section = commands.spawn((
                    ChunkMaterialSection { material },
                    Mesh3d(meshes.add(new_mesh)),
                    aabb,
                    ChildOf(entity),
                ));
                terrain.insert_material(material, &mut section);
            }
        }

        // If this chunk was previously empty (all faces culled) and now has
        // geometry, its border faces changed from invisible to visible.
        if has_empty_mesh {
            commands.entity(entity).remove::<EmptyMesh>();
        }

        if !was_rendered || has_empty_mesh {
            // A newly rendered chunk changes the border visibility of every
            // adjacent chunk.  Stage ChunkModified for each loaded neighbor so
            // they re-mesh and cull (or un-cull) the faces that touch this chunk.
            // Messages are emitted by flush_neighbor_remesh_system (runs after
            // this system) to avoid a ResMut/Res conflict on the message storage.
            // This is only done on the first-time path to avoid cascading
            // re-meshes on every LOD or voxel-edit update.
            for &offset in &NEIGHBOR_OFFSETS {
                let neighbor_coord = coord + offset;
                if manager.is_loaded(neighbor_coord) {
                    pending_neighbors.0.push(neighbor_coord);
                }
            }
        }
    }

    queue.finish(visited);
}

// ─── terrain_materials_changed_system ────────────────────────────────────────

/// Rebuilds the loaded chunks when [`TerrainMaterials`] changes.
///
/// Which faces go to which entity depends on the registered ids, and a
/// section keeps the material component it was spawned with. So on a change
/// every [`ChunkMaterialSection`] entity is despawned and every loaded chunk
/// is staged for a remesh, which spawns the sections again from the current
/// registry.
pub fn terrain_materials_changed_system(
    mut commands: Commands,
    terrain: Option<Res<TerrainMaterials>>,
    sections: Query<Entity, With<ChunkMaterialSection>>,
    manager: Res<ChunkManager>,
    mut pending: ResMut<PendingNeighborRemesh>,
) {
    // A registry that was just created has nothing to rebuild: chunks meshed
    // from now on read it directly.
    if !terrain.is_some_and(|terrain| terrain.is_changed() && !terrain.is_added()) {
        return;
    }
    for section in &sections {
        // `try_despawn`: with two voxel types the system is added twice.
        commands.entity(section).try_despawn();
    }
    pending
        .0
        .extend(manager.iter_loaded().map(|(coord, _entity)| coord));
}

// ─── mesh_config_changed_system ──────────────────────────────────────────────

/// Stages every loaded chunk for a remesh when [`MeshConfig`] changes, so a
/// new setting applies to the terrain already on screen.
pub fn mesh_config_changed_system(
    config: Option<Res<MeshConfig>>,
    manager: Res<ChunkManager>,
    mut pending: ResMut<PendingNeighborRemesh>,
) {
    // A config that was just created has nothing to rebuild.
    if config.is_some_and(|config| config.is_changed() && !config.is_added()) {
        pending
            .0
            .extend(manager.iter_loaded().map(|(coord, _entity)| coord));
    }
}

// ─── flush_neighbor_remesh_system ────────────────────────────────────────────

/// Drains [`PendingNeighborRemesh`] and emits a [`ChunkModified`] message for
/// each staged coord.
///
/// This system exists solely to decouple the *write* of `ChunkModified` from
/// [`chunk_mesh_system`], which holds a `MessageReader<ChunkModified>` (i.e.
/// `Res` access to the message store).  Having both `Res` and `ResMut` on the
/// same resource in one system triggers Bevy's B0002 access-conflict panic.
///
/// By staging neighbor coords in [`PendingNeighborRemesh`] and draining them
/// here — after `chunk_mesh_system` has finished — we keep the two accesses in
/// separate systems, which Bevy schedules sequentially via `.after()`.
///
/// The coords are also added to [`PendingChunkMeshes`] right away. The mesh
/// system would queue them from the messages on the next frame anyway; doing
/// it here keeps the queue non-empty in between, so a system that waits for an
/// empty queue does not see a false "meshing done".
pub fn flush_neighbor_remesh_system(
    mut pending: ResMut<PendingNeighborRemesh>,
    mut modified_writer: MessageWriter<ChunkModified>,
    mut queue: Option<ResMut<PendingChunkMeshes>>,
) {
    for coord in pending.0.drain(..) {
        modified_writer.write(ChunkModified(coord));
        if let Some(queue) = queue.as_deref_mut() {
            queue.push(coord);
        }
    }
}

// ─── lod_update_system ────────────────────────────────────────────────────────

/// Every frame, recomputes the LOD level for every rendered chunk.
///
/// For each chunk entity that has a [`Transform`] and a [`ChunkLod`] component,
/// this system:
///
/// 1. Reads the chunk's world-space center from its [`ChunkCoordComp`] (or
///    falls back to the entity's [`Transform`] translation).
/// 2. Calls [`compute_lod`] with the current [`ViewerPosition`].
/// 3. If the computed LOD differs from the stored one, emits [`ChunkModified`]
///    so that [`chunk_mesh_system`] regenerates the mesh at the new level.
///
/// The [`ChunkLod`] component is NOT updated here; `chunk_mesh_system` updates
/// it once the new mesh has actually been built.
pub fn lod_update_system<V: VoxelType>(
    viewer: Res<ViewerPosition>,
    chunks: Query<(Entity, &Transform, &ChunkLod, Option<&ChunkCoordComp>), With<ChunkRendered>>,
    mut modified_writer: MessageWriter<ChunkModified>,
    manager: Res<ChunkManager>,
) {
    let chunk_size_f = CHUNK_SIZE as f32;

    for (entity, transform, current_lod, maybe_coord_comp) in &chunks {
        // Determine the chunk's world-space center.
        // Prefer the ChunkCoordComp (grid coord → center) over raw Transform
        // translation, since the transform is at the minimum corner.
        let chunk_center = if let Some(coord_comp) = maybe_coord_comp {
            coord_comp.coord().as_vec3() * chunk_size_f + Vec3::splat(chunk_size_f * 0.5)
        } else {
            // Fallback: treat the transform translation as the minimum corner
            // and offset to find the center.
            transform.translation + Vec3::splat(chunk_size_f * 0.5)
        };

        let new_lod =
            compute_lod_with_hysteresis(chunk_center, viewer.position, current_lod.0, 5.0);

        if new_lod != current_lod.0 {
            // Find the coord for this entity so we can emit ChunkModified(coord).
            // Chunks spawned by the framework carry a ChunkCoordComp, so this is
            // a direct lookup; only entities without one fall back to an O(n)
            // scan of the manager's loaded set.
            let registered_coord = maybe_coord_comp
                .map(|c| c.coord())
                .filter(|&c| manager.get_entity(c) == Some(entity))
                .or_else(|| {
                    manager
                        .iter_loaded()
                        .find_map(|(coord, e)| if e == entity { Some(coord) } else { None })
                });
            if let Some(coord) = registered_coord {
                modified_writer.write(ChunkModified(coord));

                // Also remesh each loaded neighbor: their effective_step may
                // change now that this chunk's LOD has changed.
                const NEIGHBOR_OFFSETS: [IVec3; 6] = [
                    IVec3::new(0, 1, 0),
                    IVec3::new(0, -1, 0),
                    IVec3::new(1, 0, 0),
                    IVec3::new(-1, 0, 0),
                    IVec3::new(0, 0, 1),
                    IVec3::new(0, 0, -1),
                ];
                for &offset in &NEIGHBOR_OFFSETS {
                    let neighbor_coord = coord + offset;
                    if manager.is_loaded(neighbor_coord) {
                        modified_writer.write(ChunkModified(neighbor_coord));
                    }
                }
            }
        }
    }
}

// ─── chunk_despawn_system ─────────────────────────────────────────────────────

/// Responds to [`ChunkUnloadRequest`] messages by saving and despawning chunk entities.
///
/// For each unload request this system:
/// 1. If [`PersistenceConfig::auto_save`] is `true` and the chunk has unsaved
///    changes ([`Chunk::is_dirty`]), saves it to disk before the entity is
///    despawned. Unmodified chunks are not written: they can be generated or
///    restored again.
/// 2. Removes the chunk from [`ChunkManager`] so the streaming system can
///    re-request the same coord if the viewer returns.
/// 3. Despawns the entity.
///
/// Save errors are reported with `eprintln!` and do not panic.
///
/// This system is generic over `V` because it must query the [`Chunk<V>`]
/// component to serialise voxel data. It is registered by [`MeshPlugin`](crate::mesh::MeshPlugin).
pub fn chunk_despawn_system<V: VoxelType>(
    mut commands: Commands,
    mut unload_reader: MessageReader<ChunkUnloadRequest>,
    mut manager: ResMut<ChunkManager>,
    config: Option<Res<PersistenceConfig>>,
    storage: Option<Res<WorldStorage>>,
    chunks: Query<&Chunk<V>>,
) {
    crate::profile_span!("voxel::world::chunk_unload");
    let save_dir = chunk_dir(
        config.as_deref().filter(|c| c.auto_save),
        storage.as_deref(),
    );
    for &ChunkUnloadRequest(coord) in unload_reader.read() {
        // Save before unregistering so the entity is still valid.
        if let Some(save_dir) = save_dir.as_deref()
            && let Some(entity) = manager.get_entity(coord)
            && let Ok(chunk) = chunks.get(entity)
            && chunk.is_dirty()
        {
            save_chunk_to_dir(chunk, coord, save_dir, " on unload");
        }

        if let Some(entity) = manager.unregister(coord) {
            commands.entity(entity).despawn();
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::persistence as chunk_persistence;
    use crate::mesh::MeshPlugin;
    use crate::test_support::{filled_chunk, world_with_chunks};
    use crate::voxel::DefaultVoxel;
    use bevy::ecs::message::Messages;
    use bevy::ecs::system::RunSystemOnce;

    type V = DefaultVoxel;

    /// World with the resources the mesh systems read, plus a standard
    /// material so `chunk_mesh_system` does not early-return.
    fn mesh_world(chunks: impl IntoIterator<Item = (IVec3, Chunk<V>)>) -> World {
        let mut world = world_with_chunks(chunks);
        world.init_resource::<Messages<ChunkModified>>();
        world.init_resource::<Messages<ChunkUnloadRequest>>();
        world.init_resource::<PendingNeighborRemesh>();
        world.init_resource::<PendingChunkMeshes>();
        world.init_resource::<ViewerPosition>();
        world.init_resource::<Assets<Mesh>>();
        let mut materials = Assets::<StandardMaterial>::default();
        let standard = materials.add(StandardMaterial::default());
        world.insert_resource(materials);
        world.insert_resource(ChunkMaterialHandle {
            standard: Some(standard),
            custom: None,
        });
        world
    }

    fn entity_at(world: &World, coord: IVec3) -> Entity {
        world
            .resource::<ChunkManager>()
            .get_entity(coord)
            .expect("chunk should be registered")
    }

    fn modify(world: &mut World, coord: IVec3) {
        world.write_message(ChunkModified(coord));
    }

    fn run_mesh(world: &mut World) {
        world
            .run_system_once(chunk_mesh_system::<V>)
            .expect("chunk_mesh_system should run");
    }

    /// Clears the message buffer so the next run only sees new messages.
    fn clear_modified(world: &mut World) {
        world.resource_mut::<Messages<ChunkModified>>().clear();
    }

    fn pending(world: &World) -> Vec<IVec3> {
        let mut coords = world.resource::<PendingNeighborRemesh>().0.clone();
        coords.sort_by_key(|c| (c.x, c.y, c.z));
        coords
    }

    fn written_modified(world: &World) -> Vec<IVec3> {
        let messages = world.resource::<Messages<ChunkModified>>();
        let mut coords: Vec<IVec3> = messages
            .iter_current_update_messages()
            .map(|m| m.0)
            .collect();
        coords.sort_by_key(|c| (c.x, c.y, c.z));
        coords
    }

    fn mesh_vertex_count(world: &World, entity: Entity) -> usize {
        let handle = &world.entity(entity).get::<Mesh3d>().expect("Mesh3d").0;
        world
            .resource::<Assets<Mesh>>()
            .get(handle)
            .expect("mesh asset")
            .count_vertices()
    }

    fn single_voxel_chunk() -> Chunk<V> {
        let mut chunk = Chunk::<V>::new();
        chunk.set(8, 8, 8, DefaultVoxel::Rock);
        chunk
    }

    // ── mesh budget ──────────────────────────────────────────────────────────

    /// Five single-voxel chunks in a row along +X, far enough apart that they
    /// are not neighbours of each other.
    fn row_coords() -> [IVec3; 5] {
        [0, 2, 4, 6, 8].map(|x| IVec3::new(x, 0, 0))
    }

    fn row_world() -> World {
        mesh_world(row_coords().map(|coord| (coord, single_voxel_chunk())))
    }

    fn meshed(world: &World) -> Vec<IVec3> {
        row_coords()
            .into_iter()
            .filter(|&coord| world.entity(entity_at(world, coord)).contains::<Mesh3d>())
            .collect()
    }

    #[test]
    fn budget_bounds_the_meshes_built_in_one_frame() {
        let mut world = row_world();
        world.insert_resource(ChunkMeshBudget::new(2));
        for coord in row_coords() {
            modify(&mut world, coord);
        }

        run_mesh(&mut world);
        assert_eq!(meshed(&world).len(), 2);
        assert_eq!(world.resource::<PendingChunkMeshes>().len(), 3);

        clear_modified(&mut world);
        run_mesh(&mut world);
        assert_eq!(meshed(&world).len(), 4);
        run_mesh(&mut world);
        assert_eq!(meshed(&world).len(), 5);
        assert!(world.resource::<PendingChunkMeshes>().is_empty());
    }

    #[test]
    fn budget_meshes_the_chunks_nearest_to_the_viewer_first() {
        let mut world = row_world();
        world.insert_resource(ChunkMeshBudget::new(1));
        // Viewer inside the chunk at x = 6.
        world.resource_mut::<ViewerPosition>().position = Vec3::new(6.5 * 16.0, 8.0, 8.0);
        for coord in row_coords() {
            modify(&mut world, coord);
        }

        run_mesh(&mut world);
        assert_eq!(meshed(&world), vec![IVec3::new(6, 0, 0)]);

        clear_modified(&mut world);
        run_mesh(&mut world);
        run_mesh(&mut world);
        assert_eq!(
            meshed(&world),
            vec![
                IVec3::new(4, 0, 0),
                IVec3::new(6, 0, 0),
                IVec3::new(8, 0, 0)
            ]
        );
    }

    #[test]
    fn repeated_requests_for_a_chunk_are_queued_once() {
        let mut world = row_world();
        world.insert_resource(ChunkMeshBudget::new(1));
        let far = IVec3::new(8, 0, 0);
        for _ in 0..3 {
            modify(&mut world, far);
        }
        modify(&mut world, IVec3::ZERO);

        run_mesh(&mut world);

        let pending = world.resource::<PendingChunkMeshes>();
        assert_eq!(pending.len(), 1);
        assert!(pending.contains(far));
    }

    #[test]
    fn zero_budget_still_makes_progress() {
        let mut world = row_world();
        world.insert_resource(ChunkMeshBudget::new(0));
        modify(&mut world, IVec3::ZERO);
        modify(&mut world, IVec3::new(2, 0, 0));

        run_mesh(&mut world);

        assert_eq!(meshed(&world).len(), 1);
    }

    #[test]
    fn unlimited_budget_meshes_everything_at_once() {
        // More chunks than the default budget, so the default would stop early.
        let count = ChunkMeshBudget::DEFAULT_MAX_CHUNKS_PER_FRAME as i32 + 6;
        let coords: Vec<IVec3> = (0..count).map(|i| IVec3::new(i * 2, 0, 0)).collect();
        let mut world = mesh_world(coords.iter().map(|&c| (c, single_voxel_chunk())));
        world.insert_resource(ChunkMeshBudget::UNLIMITED);
        for &coord in &coords {
            modify(&mut world, coord);
        }

        run_mesh(&mut world);

        let meshed = coords
            .iter()
            .filter(|&&c| world.entity(entity_at(&world, c)).contains::<Mesh3d>())
            .count();
        assert_eq!(meshed, coords.len());
        assert!(world.resource::<PendingChunkMeshes>().is_empty());
    }

    #[test]
    fn chunks_without_geometry_do_not_use_the_budget() {
        // Three all-air chunks and one unloaded coord nearer to the viewer
        // than the only chunk with geometry.
        let air = [1, 2, 3].map(|x| IVec3::new(x, 0, 0));
        let solid = IVec3::new(9, 0, 0);
        let unloaded = IVec3::new(0, 5, 0);
        let mut world = mesh_world(
            air.map(|c| (c, Chunk::<V>::new()))
                .into_iter()
                .chain([(solid, single_voxel_chunk())]),
        );
        world.insert_resource(ChunkMeshBudget::new(1));
        for coord in air.into_iter().chain([unloaded, solid]) {
            modify(&mut world, coord);
        }

        run_mesh(&mut world);

        assert!(
            world.entity(entity_at(&world, solid)).contains::<Mesh3d>(),
            "the one real mesh must fit in a budget of one"
        );
        let pending = world.resource::<PendingChunkMeshes>();
        assert!(pending.is_empty());
        assert!(!pending.contains(unloaded), "unloaded coords are dropped");
    }

    #[test]
    fn neighbour_remeshes_are_queued_as_soon_as_they_are_flushed() {
        let a = IVec3::ZERO;
        let b = IVec3::new(1, 0, 0);
        let mut world = mesh_world([(a, single_voxel_chunk()), (b, single_voxel_chunk())]);
        modify(&mut world, a);
        run_mesh(&mut world);
        assert!(world.resource::<PendingChunkMeshes>().is_empty());

        world
            .run_system_once(flush_neighbor_remesh_system)
            .expect("flush_neighbor_remesh_system should run");

        // `a` just got its first mesh, so its neighbour `b` needs a remesh.
        // It must already be visible as pending, not only next frame.
        assert!(world.resource::<PendingChunkMeshes>().contains(b));
    }

    #[test]
    fn queue_reports_stalled_and_forgets_unloaded_chunks_without_a_material() {
        let mut world = row_world();
        world.insert_resource(ChunkMaterialHandle::default());
        let unloaded = IVec3::new(0, 7, 0);
        modify(&mut world, IVec3::ZERO);
        modify(&mut world, unloaded);

        run_mesh(&mut world);

        let pending = world.resource::<PendingChunkMeshes>();
        assert!(pending.is_stalled());
        assert!(pending.contains(IVec3::ZERO));
        assert!(!pending.contains(unloaded));
    }

    #[test]
    fn requests_made_before_the_material_exists_are_kept() {
        let mut world = row_world();
        let material = world.remove_resource::<ChunkMaterialHandle>().unwrap();
        world.insert_resource(ChunkMaterialHandle::default());
        modify(&mut world, IVec3::ZERO);

        run_mesh(&mut world);
        assert!(meshed(&world).is_empty());
        // The message is gone by the time the material is ready.
        clear_modified(&mut world);
        world.insert_resource(material);

        run_mesh(&mut world);
        assert_eq!(meshed(&world), vec![IVec3::ZERO]);
        assert!(!world.resource::<PendingChunkMeshes>().is_stalled());
    }

    #[test]
    fn system_works_without_the_budget_and_queue_resources() {
        // A game that registers the system by hand, without `MeshPlugin`.
        let mut app = App::new();
        app.add_message::<ChunkModified>();
        app.init_resource::<PendingNeighborRemesh>();
        app.init_resource::<ViewerPosition>();
        app.init_resource::<Assets<Mesh>>();
        let mut materials = Assets::<StandardMaterial>::default();
        let standard = materials.add(StandardMaterial::default());
        app.insert_resource(materials);
        app.insert_resource(ChunkMaterialHandle {
            standard: Some(standard),
            custom: None,
        });
        let mut manager = ChunkManager::default();
        let mut entities = Vec::new();
        for i in 0..(ChunkMeshBudget::DEFAULT_MAX_CHUNKS_PER_FRAME as i32 + 3) {
            let coord = IVec3::new(i * 2, 0, 0);
            let entity = app.world_mut().spawn(single_voxel_chunk()).id();
            manager.register(coord, entity);
            entities.push((coord, entity));
        }
        app.insert_resource(manager);
        app.add_systems(Update, chunk_mesh_system::<V>);
        for &(coord, _) in &entities {
            app.world_mut().write_message(ChunkModified(coord));
        }
        let meshed = |app: &App| {
            entities
                .iter()
                .filter(|(_, entity)| app.world().entity(*entity).contains::<Mesh3d>())
                .count()
        };

        app.update();
        assert_eq!(meshed(&app), ChunkMeshBudget::DEFAULT_MAX_CHUNKS_PER_FRAME);

        // The backlog survives between frames without a queue resource.
        app.update();
        assert_eq!(meshed(&app), entities.len());
    }

    #[test]
    fn mesh_plugin_installs_the_budget_and_the_queue() {
        let mut app = App::new();
        app.add_plugins(MeshPlugin::<V>::new());
        assert_eq!(
            *app.world().resource::<ChunkMeshBudget>(),
            ChunkMeshBudget::default()
        );
        assert!(app.world().resource::<PendingChunkMeshes>().is_empty());
    }

    // ── chunk_mesh_system ────────────────────────────────────────────────────

    #[test]
    fn solid_chunk_gets_render_components_at_its_world_position() {
        let coord = IVec3::new(1, -2, 3);
        let mut world = mesh_world([(coord, single_voxel_chunk())]);
        modify(&mut world, coord);
        run_mesh(&mut world);

        let entity = entity_at(&world, coord);
        let e = world.entity(entity);
        assert!(e.contains::<MeshMaterial3d<StandardMaterial>>());
        assert!(e.contains::<ChunkRendered>());
        assert!(e.contains::<Aabb>());
        assert!(!e.contains::<EmptyMesh>());
        // ~65 units from the viewer at the origin → full-detail LOD 0.
        assert_eq!(e.get::<ChunkLod>().map(|l| l.0), Some(0));
        assert_eq!(
            e.get::<Transform>().unwrap().translation,
            coord.as_vec3() * CHUNK_SIZE as f32
        );
        // One isolated voxel → 6 quads → 24 vertices.
        assert_eq!(mesh_vertex_count(&world, entity), 24);
    }

    #[test]
    fn new_mesh_queues_loaded_neighbors_for_remesh() {
        let coord = IVec3::ZERO;
        let neighbor_x = IVec3::X;
        let neighbor_down = IVec3::NEG_Y;
        let mut world = mesh_world([
            (coord, single_voxel_chunk()),
            (neighbor_x, Chunk::<V>::new()),
            (neighbor_down, Chunk::<V>::new()),
        ]);
        modify(&mut world, coord);
        run_mesh(&mut world);

        assert_eq!(pending(&world), vec![IVec3::NEG_Y, IVec3::X]);
    }

    #[test]
    fn no_material_means_no_meshing() {
        let coord = IVec3::ZERO;
        let mut world = mesh_world([(coord, single_voxel_chunk())]);
        world.insert_resource(ChunkMaterialHandle {
            standard: None,
            custom: None,
        });
        modify(&mut world, coord);
        run_mesh(&mut world);

        assert!(!world.entity(entity_at(&world, coord)).contains::<Mesh3d>());
    }

    #[test]
    fn empty_chunk_is_marked_empty_without_a_mesh() {
        let coord = IVec3::ZERO;
        let mut world = mesh_world([(coord, Chunk::<V>::new()), (IVec3::Z, Chunk::<V>::new())]);
        modify(&mut world, coord);
        run_mesh(&mut world);

        let e = world.entity(entity_at(&world, coord));
        assert!(e.contains::<EmptyMesh>());
        assert!(!e.contains::<Mesh3d>());
        assert_eq!(pending(&world), vec![IVec3::Z]);
    }

    #[test]
    fn chunk_emptied_after_meshing_loses_its_render_components() {
        let coord = IVec3::ZERO;
        let mut world = mesh_world([(coord, single_voxel_chunk())]);
        modify(&mut world, coord);
        run_mesh(&mut world);
        let entity = entity_at(&world, coord);
        assert!(world.entity(entity).contains::<Mesh3d>());

        // Mine the only voxel and remesh.
        world
            .get_mut::<Chunk<V>>(entity)
            .unwrap()
            .set(8, 8, 8, DefaultVoxel::Air);
        clear_modified(&mut world);
        modify(&mut world, coord);
        run_mesh(&mut world);

        let e = world.entity(entity);
        assert!(!e.contains::<Mesh3d>());
        assert!(!e.contains::<MeshMaterial3d<StandardMaterial>>());
        assert!(!e.contains::<ChunkRendered>());
        assert!(!e.contains::<ChunkLod>());
    }

    #[test]
    fn remesh_updates_the_existing_mesh_asset_in_place() {
        let coord = IVec3::ZERO;
        let mut world = mesh_world([(coord, single_voxel_chunk())]);
        modify(&mut world, coord);
        run_mesh(&mut world);
        let entity = entity_at(&world, coord);
        let handle_before = world.entity(entity).get::<Mesh3d>().unwrap().0.id();
        let assets_before = world.resource::<Assets<Mesh>>().len();

        // A second, separate voxel adds 6 more quads.
        world
            .get_mut::<Chunk<V>>(entity)
            .unwrap()
            .set(2, 2, 2, DefaultVoxel::Rock);
        clear_modified(&mut world);
        modify(&mut world, coord);
        run_mesh(&mut world);

        let handle_after = world.entity(entity).get::<Mesh3d>().unwrap().0.id();
        assert_eq!(handle_before, handle_after, "mesh handle must be reused");
        assert_eq!(world.resource::<Assets<Mesh>>().len(), assets_before);
        assert_eq!(mesh_vertex_count(&world, entity), 48);
    }

    #[test]
    fn fully_enclosed_solid_chunk_produces_no_mesh() {
        // A solid chunk surrounded by solid chunks on all six faces has no
        // visible face, so it must be marked empty instead of rendered.
        let center = IVec3::ZERO;
        let mut chunks = vec![(center, filled_chunk(DefaultVoxel::Rock))];
        for offset in [
            IVec3::X,
            IVec3::NEG_X,
            IVec3::Y,
            IVec3::NEG_Y,
            IVec3::Z,
            IVec3::NEG_Z,
        ] {
            chunks.push((offset, filled_chunk(DefaultVoxel::Rock)));
        }
        let mut world = mesh_world(chunks);
        modify(&mut world, center);
        run_mesh(&mut world);

        let e = world.entity(entity_at(&world, center));
        assert!(e.contains::<EmptyMesh>());
        assert!(!e.contains::<Mesh3d>());
    }

    #[test]
    fn modified_entity_without_chunk_data_is_retried() {
        // The coord is registered but the generator has not inserted the
        // Chunk component yet: the coord goes back to the pending queue.
        let coord = IVec3::new(4, 0, 0);
        let mut world = mesh_world(std::iter::empty());
        let entity = world.spawn_empty().id();
        world.resource_mut::<ChunkManager>().register(coord, entity);
        modify(&mut world, coord);
        run_mesh(&mut world);

        assert_eq!(pending(&world), vec![coord]);
    }

    // ── flush_neighbor_remesh_system ─────────────────────────────────────────

    #[test]
    fn flush_turns_pending_coords_into_chunk_modified_messages() {
        let mut world = mesh_world(std::iter::empty());
        world.resource_mut::<PendingNeighborRemesh>().0 = vec![IVec3::X, IVec3::NEG_Z];
        world
            .run_system_once(flush_neighbor_remesh_system)
            .expect("flush should run");

        assert!(pending(&world).is_empty());
        assert_eq!(written_modified(&world), vec![IVec3::NEG_Z, IVec3::X]);
    }

    // ── lod_update_system ────────────────────────────────────────────────────

    fn rendered_chunk_world(coord: IVec3, lod: u8, with_coord_comp: bool) -> World {
        let mut world = mesh_world([
            (coord, single_voxel_chunk()),
            (coord + IVec3::Y, Chunk::new()),
        ]);
        let entity = entity_at(&world, coord);
        let mut e = world.entity_mut(entity);
        e.insert((
            Transform::from_translation(coord.as_vec3() * CHUNK_SIZE as f32),
            ChunkLod(lod),
            ChunkRendered,
        ));
        if with_coord_comp {
            e.insert(ChunkCoordComp(coord));
        }
        world
    }

    fn run_lod(world: &mut World) {
        world
            .run_system_once(lod_update_system::<V>)
            .expect("lod_update_system should run");
    }

    #[test]
    fn lod_change_remeshes_the_chunk_and_its_loaded_neighbors() {
        for with_coord_comp in [true, false] {
            // Viewer at the origin, chunk ~0 units away, but stored as LOD 1.
            let coord = IVec3::ZERO;
            let mut world = rendered_chunk_world(coord, 1, with_coord_comp);
            run_lod(&mut world);

            assert_eq!(
                written_modified(&world),
                vec![IVec3::ZERO, IVec3::Y],
                "with_coord_comp = {with_coord_comp}"
            );
        }
    }

    #[test]
    fn unchanged_lod_emits_nothing() {
        let coord = IVec3::ZERO;
        let mut world = rendered_chunk_world(coord, 0, true);
        run_lod(&mut world);

        assert!(written_modified(&world).is_empty());
    }

    #[test]
    fn far_chunk_downgrades_to_coarse_lod() {
        // 20 chunks away = 320 units, well past the 200-unit threshold.
        let coord = IVec3::new(20, 0, 0);
        let mut world = rendered_chunk_world(coord, 0, true);
        run_lod(&mut world);

        assert_eq!(written_modified(&world), vec![coord, coord + IVec3::Y]);
    }

    // ── chunk_despawn_system ─────────────────────────────────────────────────

    fn run_despawn(world: &mut World, coord: IVec3) {
        world.write_message(ChunkUnloadRequest(coord));
        world
            .run_system_once(chunk_despawn_system::<V>)
            .expect("chunk_despawn_system should run");
    }

    #[test]
    fn unload_with_auto_save_writes_the_chunk_and_despawns_it() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("nested");
        let save_dir = root.join("w").join("chunks");
        let coord = IVec3::new(-3, 1, 2);
        let mut world = mesh_world([(coord, single_voxel_chunk())]);
        world.insert_resource(PersistenceConfig { auto_save: true });
        world.insert_resource(WorldStorage::new(&root, "w"));
        let entity = entity_at(&world, coord);

        run_despawn(&mut world, coord);

        assert!(
            world.get_entity(entity).is_err(),
            "entity should be despawned"
        );
        assert!(!world.resource::<ChunkManager>().is_loaded(coord));
        let path = save_dir.join(chunk_persistence::chunk_filename(coord));
        let saved: Chunk<V> = chunk_persistence::load_chunk(&path).expect("chunk saved on unload");
        assert_eq!(saved.get(8, 8, 8), DefaultVoxel::Rock);
        assert_eq!(saved.get(0, 0, 0), DefaultVoxel::Air);
    }

    #[test]
    fn unload_of_an_unmodified_chunk_writes_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let coord = IVec3::new(2, 0, -1);
        let mut chunk = single_voxel_chunk();
        // As handed out by the generator pipeline: nothing to save.
        chunk.mark_clean();
        let mut world = mesh_world([(coord, chunk)]);
        world.insert_resource(PersistenceConfig { auto_save: true });
        world.insert_resource(WorldStorage::new(temp.path(), "w"));
        let entity = entity_at(&world, coord);

        run_despawn(&mut world, coord);

        assert!(world.get_entity(entity).is_err());
        assert!(!world.resource::<ChunkManager>().is_loaded(coord));
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
    }

    #[test]
    fn unload_writes_a_chunk_whose_only_change_is_a_state_byte() {
        let temp = tempfile::tempdir().unwrap();
        let coord = IVec3::ZERO;
        let mut chunk = single_voxel_chunk();
        chunk.mark_clean();
        // State-only edits emit no ChunkModified, so unload is their only save.
        chunk.set_state(8, 8, 8, 9);
        let mut world = mesh_world([(coord, chunk)]);
        world.insert_resource(PersistenceConfig { auto_save: true });
        world.insert_resource(WorldStorage::new(temp.path(), "w"));

        run_despawn(&mut world, coord);

        let path = temp
            .path()
            .join("w")
            .join("chunks")
            .join(chunk_persistence::chunk_filename(coord));
        let saved: Chunk<V> = chunk_persistence::load_chunk(&path).expect("chunk saved on unload");
        assert_eq!(saved.get_state(8, 8, 8), 9);
    }

    #[test]
    fn unload_without_auto_save_despawns_without_writing() {
        let temp = tempfile::tempdir().unwrap();
        let coord = IVec3::ZERO;
        let mut world = mesh_world([(coord, single_voxel_chunk())]);
        world.insert_resource(PersistenceConfig { auto_save: false });
        world.insert_resource(WorldStorage::new(temp.path(), "w"));
        let entity = entity_at(&world, coord);

        run_despawn(&mut world, coord);

        assert!(world.get_entity(entity).is_err());
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
    }

    #[test]
    fn unload_without_persistence_config_still_despawns() {
        let coord = IVec3::ZERO;
        let mut world = mesh_world([(coord, single_voxel_chunk())]);
        let entity = entity_at(&world, coord);

        run_despawn(&mut world, coord);

        assert!(world.get_entity(entity).is_err());
        assert!(!world.resource::<ChunkManager>().is_loaded(coord));
    }
}

#[cfg(test)]
mod terrain_material_tests {
    use super::*;
    use crate::mesh::test_voxel::{GLASS, TwoMaterialVoxel};

    type V = TwoMaterialVoxel;

    /// An app with one chunk at the origin holding `voxels`, ready to mesh.
    fn app_with_chunk(voxels: &[(usize, V)]) -> (App, Entity) {
        let mut app = App::new();
        app.add_message::<ChunkModified>();
        app.init_resource::<PendingNeighborRemesh>();
        app.init_resource::<ViewerPosition>();
        app.init_resource::<Assets<Mesh>>();
        app.init_resource::<TerrainMaterials>();
        let mut materials = Assets::<StandardMaterial>::default();
        let standard = materials.add(StandardMaterial::default());
        app.insert_resource(materials);
        app.insert_resource(ChunkMaterialHandle {
            standard: Some(standard),
            custom: None,
        });
        let mut chunk = Chunk::<V>::new();
        for &(x, voxel) in voxels {
            chunk.set(x, 4, 4, voxel);
        }
        let entity = app.world_mut().spawn(chunk).id();
        let mut manager = ChunkManager::default();
        manager.register(IVec3::ZERO, entity);
        app.insert_resource(manager);
        app.add_systems(
            Update,
            (
                terrain_materials_changed_system,
                mesh_config_changed_system,
                chunk_mesh_system::<V>,
                flush_neighbor_remesh_system,
            )
                .chain(),
        );
        (app, entity)
    }

    fn remesh(app: &mut App) {
        app.world_mut().write_message(ChunkModified(IVec3::ZERO));
        app.update();
    }

    fn glass_handle(app: &mut App) -> Handle<StandardMaterial> {
        app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default())
    }

    fn register_glass(app: &mut App) -> Handle<StandardMaterial> {
        let handle = glass_handle(app);
        app.world_mut()
            .resource_mut::<TerrainMaterials>()
            .register(GLASS, handle.clone());
        handle
    }

    /// The material sections of the chunk: entity, material and vertex count.
    fn sections(app: &mut App, chunk: Entity) -> Vec<(Entity, TerrainMaterialId, usize)> {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &ChunkMaterialSection, &Mesh3d, &ChildOf)>();
        let found: Vec<_> = query
            .iter(world)
            .filter(|(_, _, _, parent)| parent.parent() == chunk)
            .map(|(entity, section, mesh3d, _)| (entity, section.material, mesh3d.0.clone()))
            .collect();
        let meshes = world.resource::<Assets<Mesh>>();
        found
            .into_iter()
            .map(|(entity, material, handle)| {
                (
                    entity,
                    material,
                    meshes.get(&handle).unwrap().count_vertices(),
                )
            })
            .collect()
    }

    fn own_vertices(app: &App, chunk: Entity) -> Option<usize> {
        let handle = app.world().get::<Mesh3d>(chunk)?;
        Some(
            app.world()
                .resource::<Assets<Mesh>>()
                .get(&handle.0)
                .unwrap()
                .count_vertices(),
        )
    }

    #[test]
    fn unregistered_material_is_drawn_by_the_chunk_itself() {
        let (mut app, chunk) = app_with_chunk(&[(2, V::Stone), (8, V::Glass)]);
        remesh(&mut app);

        assert_eq!(own_vertices(&app, chunk), Some(48));
        assert!(sections(&mut app, chunk).is_empty());
    }

    #[test]
    fn registered_material_is_drawn_by_a_child_section() {
        let (mut app, chunk) = app_with_chunk(&[(2, V::Stone), (8, V::Glass)]);
        let glass = register_glass(&mut app);
        remesh(&mut app);

        assert_eq!(own_vertices(&app, chunk), Some(24));
        let found = sections(&mut app, chunk);
        assert_eq!(found.len(), 1);
        let (section, material, vertices) = found[0];
        assert_eq!((material, vertices), (GLASS, 24));
        let section = app.world().entity(section);
        assert_eq!(
            section.get::<MeshMaterial3d<StandardMaterial>>(),
            Some(&MeshMaterial3d(glass))
        );
        assert!(section.contains::<Aabb>());
        assert!(!section.contains::<ChunkRendered>());
    }

    #[test]
    fn chunk_with_only_registered_materials_has_no_mesh_of_its_own() {
        let (mut app, chunk) = app_with_chunk(&[(8, V::Glass)]);
        register_glass(&mut app);
        remesh(&mut app);

        let e = app.world().entity(chunk);
        assert!(!e.contains::<Mesh3d>());
        assert!(!e.contains::<MeshMaterial3d<StandardMaterial>>());
        // It still carries what its section inherits.
        assert!(e.contains::<ChunkRendered>());
        assert!(e.contains::<Transform>());
        assert!(e.contains::<Visibility>());
        assert!(!e.contains::<EmptyMesh>());
        assert_eq!(sections(&mut app, chunk).len(), 1);
    }

    #[test]
    fn remesh_updates_a_section_in_place() {
        let (mut app, chunk) = app_with_chunk(&[(2, V::Stone), (8, V::Glass)]);
        register_glass(&mut app);
        remesh(&mut app);
        let before = sections(&mut app, chunk);

        app.world_mut()
            .get_mut::<Chunk<V>>(chunk)
            .unwrap()
            .set(12, 4, 4, V::Glass);
        remesh(&mut app);

        let after = sections(&mut app, chunk);
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].0, before[0].0, "same entity");
        assert_eq!(after[0].2, 48);
    }

    #[test]
    fn section_is_despawned_when_its_material_leaves_the_chunk() {
        let (mut app, chunk) = app_with_chunk(&[(2, V::Stone), (8, V::Glass)]);
        register_glass(&mut app);
        remesh(&mut app);

        app.world_mut()
            .get_mut::<Chunk<V>>(chunk)
            .unwrap()
            .set(8, 4, 4, V::Air);
        remesh(&mut app);

        assert!(sections(&mut app, chunk).is_empty());
        assert_eq!(own_vertices(&app, chunk), Some(24));
    }

    #[test]
    fn chunk_loses_its_own_mesh_when_only_registered_materials_remain() {
        let (mut app, chunk) = app_with_chunk(&[(2, V::Stone), (8, V::Glass)]);
        register_glass(&mut app);
        remesh(&mut app);

        app.world_mut()
            .get_mut::<Chunk<V>>(chunk)
            .unwrap()
            .set(2, 4, 4, V::Air);
        remesh(&mut app);

        let e = app.world().entity(chunk);
        assert!(!e.contains::<Mesh3d>());
        assert!(e.contains::<ChunkRendered>());
        assert_eq!(sections(&mut app, chunk).len(), 1);
    }

    #[test]
    fn emptied_chunk_loses_its_sections() {
        let (mut app, chunk) = app_with_chunk(&[(8, V::Glass)]);
        register_glass(&mut app);
        remesh(&mut app);

        app.world_mut()
            .get_mut::<Chunk<V>>(chunk)
            .unwrap()
            .set(8, 4, 4, V::Air);
        remesh(&mut app);

        assert!(sections(&mut app, chunk).is_empty());
        assert!(!app.world().entity(chunk).contains::<ChunkRendered>());
    }

    #[test]
    fn registering_a_material_later_rebuilds_loaded_chunks() {
        let (mut app, chunk) = app_with_chunk(&[(2, V::Stone), (8, V::Glass)]);
        remesh(&mut app);
        assert!(sections(&mut app, chunk).is_empty());

        register_glass(&mut app);
        // One frame to notice the change and stage the chunk, one to mesh it.
        app.update();
        app.update();

        assert_eq!(own_vertices(&app, chunk), Some(24));
        assert_eq!(sections(&mut app, chunk).len(), 1);
    }

    #[test]
    fn replacing_a_material_respawns_the_section_with_the_new_one() {
        let (mut app, chunk) = app_with_chunk(&[(8, V::Glass)]);
        register_glass(&mut app);
        remesh(&mut app);
        let old = sections(&mut app, chunk)[0].0;

        let replacement = register_glass(&mut app);
        app.update();
        app.update();

        let found = sections(&mut app, chunk);
        assert_eq!(found.len(), 1);
        assert_ne!(found[0].0, old);
        assert_eq!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(found[0].0),
            Some(&MeshMaterial3d(replacement))
        );
    }

    #[test]
    fn unregistering_a_material_returns_its_faces_to_the_chunk() {
        let (mut app, chunk) = app_with_chunk(&[(2, V::Stone), (8, V::Glass)]);
        register_glass(&mut app);
        remesh(&mut app);

        app.world_mut()
            .resource_mut::<TerrainMaterials>()
            .unregister(GLASS);
        app.update();
        app.update();

        assert!(sections(&mut app, chunk).is_empty());
        assert_eq!(own_vertices(&app, chunk), Some(48));
    }

    #[test]
    fn despawning_the_chunk_despawns_its_sections() {
        let (mut app, chunk) = app_with_chunk(&[(8, V::Glass)]);
        register_glass(&mut app);
        remesh(&mut app);
        let section = sections(&mut app, chunk)[0].0;

        app.world_mut().entity_mut(chunk).despawn();

        assert!(app.world().get_entity(section).is_err());
    }

    #[test]
    fn mesh_config_is_applied_to_new_meshes() {
        let (mut app, chunk) = app_with_chunk(&[(2, V::Stone)]);
        app.insert_resource(MeshConfig {
            edge_chamfer: Some(0.2),
        });
        remesh(&mut app);

        assert_eq!(own_vertices(&app, chunk), Some(216));
    }

    #[test]
    fn changing_the_mesh_config_rebuilds_loaded_chunks() {
        let (mut app, chunk) = app_with_chunk(&[(2, V::Stone)]);
        app.init_resource::<MeshConfig>();
        remesh(&mut app);
        assert_eq!(own_vertices(&app, chunk), Some(24));

        app.world_mut().resource_mut::<MeshConfig>().edge_chamfer = Some(0.2);
        // One frame to notice the change and stage the chunk, one to mesh it.
        app.update();
        app.update();
        assert_eq!(own_vertices(&app, chunk), Some(216));

        app.world_mut().resource_mut::<MeshConfig>().edge_chamfer = None;
        app.update();
        app.update();
        assert_eq!(own_vertices(&app, chunk), Some(24));
    }

    #[test]
    fn chamfer_applies_to_material_sections_too() {
        let (mut app, chunk) = app_with_chunk(&[(8, V::Glass)]);
        register_glass(&mut app);
        app.insert_resource(MeshConfig {
            edge_chamfer: Some(0.2),
        });
        remesh(&mut app);

        assert_eq!(sections(&mut app, chunk)[0].2, 216);
    }
}
