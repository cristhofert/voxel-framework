//! Labels and the mesh queue shared by world streaming, generation and
//! meshing.
//!
//! These types order and connect the `world`, `generator` and `mesh`
//! modules. They live here so that none of those modules has to name
//! another one to schedule against it; each is re-exported at its public
//! path (`generator::GeneratorSystems`, `mesh::MeshSystems`,
//! `mesh::PendingChunkMeshes`).

use bevy::prelude::*;

use crate::chunk::{CHUNK_SIZE, ChunkCoord};

/// System set label for the generator pipeline.
///
/// `chunk_mesh_system` uses `.after(GeneratorSystems)` to guarantee it reads
/// `ChunkModified` messages emitted in the same frame by `chunk_task_poll_system`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct GeneratorSystems;

/// System set containing the chunk meshing systems that
/// [`MeshPlugin`](crate::mesh::MeshPlugin) adds: [`chunk_mesh_system`](crate::mesh::chunk_mesh_system) and
/// [`flush_neighbor_remesh_system`](crate::mesh::flush_neighbor_remesh_system).
///
/// Order your own systems `.after(MeshSystems)` to observe the state left by
/// this frame's meshing, such as [`PendingChunkMeshes`].
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MeshSystems;

/// Chunks waiting for [`chunk_mesh_system`](crate::mesh::chunk_mesh_system) to (re)build their mesh.
///
/// Every [`ChunkModified`](crate::world::ChunkModified) coord enters this queue once (duplicates are
/// merged) and leaves it when the mesh system reaches it under
/// [`ChunkMeshBudget`](crate::mesh::ChunkMeshBudget). Neighbour remeshes staged by the mesh system are
/// queued here as soon as they are flushed, so the queue is empty only when
/// meshing has caught up, which is what [`loading_progress_system`](crate::world::loading::loading_progress_system)
/// waits for before it reports the world ready.
#[derive(Resource, Debug, Default)]
pub struct PendingChunkMeshes {
    pub(crate) order: Vec<ChunkCoord>,
    queued: bevy::platform::collections::HashSet<ChunkCoord>,
    /// Set while the mesh system cannot build anything (no chunk material).
    pub(crate) stalled: bool,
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
    pub(crate) fn prioritize(&mut self, max: usize, viewer: Vec3) {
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
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(ChunkCoord) -> bool) {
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
    pub(crate) fn finish(&mut self, count: usize) {
        for coord in self.order.drain(..count) {
            self.queued.remove(&coord);
        }
    }
}
