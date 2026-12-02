//! Neighbor-aware greedy meshing with cross-chunk border culling.
//!
//! The standalone mesher in [`super::greedy`] always emits border faces as
//! visible, which produces single-voxel cracks between adjacent loaded chunks.
//! This module plugs a custom `face_visible` callback into [`super::greedy::build_mesh`]
//! that consults [`super::ChunkNeighbors`] for voxels that cross chunk boundaries.
//!
//! # Culling strategy
//!
//! For each candidate face the callback checks whether the neighbor cell falls
//! inside or outside the current chunk:
//!
//! - **Interior** — the neighbor is within bounds; the standard solid-check
//!   (`!super_voxel.is_solid()`) is used, identical to the standalone mesher.
//! - **Border** — the neighbor is outside bounds; the corresponding slot in
//!   [`super::ChunkNeighbors::faces`] is consulted.  If the slot is `None`
//!   (neighbor not loaded), the face is treated as visible.  If the slot is
//!   `Some`, the voxel at the matching `(u, v)` position in the border slice
//!   is checked; the face is culled when that voxel is solid.
//!
//! This approach requires no changes to the greedy merge loop itself — only
//! the face-visibility predicate changes, making it zero-cost for interior faces.

use bevy::mesh::Mesh;

use crate::chunk::{CHUNK_SIZE, Chunk};
use crate::voxel::{TerrainMaterialId, VoxelType};

use super::ChunkNeighbors;
use super::greedy::{FaceDir, build_material_meshes, build_mesh, super_voxel};

/// Generates a seam-free [`Mesh`] for a chunk by culling border faces against
/// adjacent chunk data supplied in `neighbors`.
///
/// This is the preferred meshing entry point for in-world rendering.  It
/// produces the same greedy-merged geometry as [`super::generate_chunk_mesh`]
/// but eliminates single-voxel gaps at chunk boundaries by consulting
/// [`ChunkNeighbors`] before emitting any border face.
///
/// # Parameters
///
/// - `chunk` — The [`Chunk<V>`] to mesh.
/// - `neighbors` — Border voxel data for the six adjacent chunks.  Slots set
///   to `None` are treated as open air; the corresponding border faces are
///   always emitted.  Build this from [`Chunk::border_slice`] on each loaded
///   neighbor or use [`ChunkNeighbors::default`] to treat all borders as air.
/// - `step` — LOD step size.  `1` = full detail; `2` = half detail.  Use
///   [`super::lod::lod_to_step`] to derive this from a LOD level.
///
/// # Returns
///
/// See [`super::generate_chunk_mesh`] for the full attribute list.  The mesh
/// is otherwise identical; only face culling at chunk borders differs.
///
/// # Examples
///
/// ```rust,no_run
/// use voxel_framework::{
///     chunk::Chunk,
///     mesh::{ChunkNeighbors, generate_chunk_mesh_with_neighbors},
///     voxel::DefaultVoxel,
/// };
///
/// let chunk = Chunk::<DefaultVoxel>::new();
/// // All neighbors absent — borders treated as open air.
/// let neighbors = ChunkNeighbors::<DefaultVoxel>::default();
/// let mesh = generate_chunk_mesh_with_neighbors(&chunk, &neighbors, 1);
/// ```
pub fn generate_chunk_mesh_with_neighbors<V: VoxelType>(
    chunk: &Chunk<V>,
    neighbors: &ChunkNeighbors<V>,
    step: usize,
) -> Mesh {
    crate::profile_span!("voxel::mesh::neighbor");
    let face_visible =
        |chunk: &Chunk<V>, x: usize, y: usize, z: usize, face: &FaceDir, step: usize| -> bool {
            is_face_visible(chunk, neighbors, x, y, z, face, step)
        };
    build_mesh(chunk, step, &face_visible)
}

/// Generates one mesh per terrain material for a chunk, with neighbor-aware
/// border culling.
///
/// Works like [`generate_chunk_mesh_with_neighbors`], but the faces of each
/// [`VoxelType::material`] go into a mesh of their own. Only materials with at
/// least one visible face are returned, sorted by id. Together the meshes hold
/// exactly the quads of the single mesh.
///
/// # Example
///
/// ```
/// use voxel_framework::{
///     chunk::Chunk,
///     mesh::{ChunkNeighbors, generate_chunk_material_meshes},
///     voxel::{DefaultVoxel, TerrainMaterialId},
/// };
///
/// let mut chunk = Chunk::<DefaultVoxel>::new();
/// chunk.set(1, 1, 1, DefaultVoxel::Rock);
/// let neighbors = ChunkNeighbors::<DefaultVoxel>::default();
/// let meshes = generate_chunk_material_meshes(&chunk, &neighbors, 1);
/// // `DefaultVoxel` keeps every voxel on the default material.
/// assert_eq!(meshes.len(), 1);
/// assert_eq!(meshes[0].0, TerrainMaterialId::DEFAULT);
/// ```
pub fn generate_chunk_material_meshes<V: VoxelType>(
    chunk: &Chunk<V>,
    neighbors: &ChunkNeighbors<V>,
    step: usize,
) -> Vec<(TerrainMaterialId, Mesh)> {
    generate_chunk_material_meshes_with(chunk, neighbors, step, &|voxel: V| voxel.material())
}

/// [`generate_chunk_material_meshes`] with the routing of voxels to materials
/// chosen by the caller.
pub(crate) fn generate_chunk_material_meshes_with<V: VoxelType, K: Copy + Ord>(
    chunk: &Chunk<V>,
    neighbors: &ChunkNeighbors<V>,
    step: usize,
    material_of: &dyn Fn(V) -> K,
) -> Vec<(K, Mesh)> {
    crate::profile_span!("voxel::mesh::neighbor");
    let face_visible =
        |chunk: &Chunk<V>, x: usize, y: usize, z: usize, face: &FaceDir, step: usize| -> bool {
            is_face_visible(chunk, neighbors, x, y, z, face, step)
        };
    build_material_meshes(chunk, step, &face_visible, material_of)
}

/// Determines whether a face is visible, checking neighbor data at borders.
///
/// For interior voxels, this is equivalent to `!neighbor_voxel.is_solid()`.
/// For border voxels, the neighbor border slice is consulted.
#[inline]
fn is_face_visible<V: VoxelType>(
    chunk: &Chunk<V>,
    neighbors: &ChunkNeighbors<V>,
    x: usize,
    y: usize,
    z: usize,
    face: &FaceDir,
    step: usize,
) -> bool {
    let coords = [x, y, z];
    let axis = face.axis;

    // Check if the neighbor in this direction falls outside the chunk.
    let neighbor_on_axis = if face.positive {
        coords[axis].wrapping_add(step)
    } else {
        coords[axis].wrapping_sub(step)
    };

    if neighbor_on_axis < CHUNK_SIZE {
        // Neighbor is within the chunk — check directly.
        // A neighbor occludes only when it is solid AND fully opaque (alpha >= 1.0),
        // consistent with the build_mask condition (color()[3] > 0.0).
        let mut nc = [x, y, z];
        nc[axis] = neighbor_on_axis;
        let sv = super_voxel(chunk, nc[0], nc[1], nc[2], step);
        return !sv.is_solid() || sv.color()[3] < 1.0;
    }

    // Neighbor is outside the chunk — consult the border slice.
    let face_index = face_dir_to_index(face);
    match &neighbors.faces[face_index] {
        None => true, // No neighbor data — treat as air.
        Some(slice) => {
            // At step > 1 (LOD 1/2) the current super-voxel covers a step×step
            // region on the neighbor's border face.  Check ALL step×step neighbor
            // voxels — the face is visible if ANY of them is non-solid or
            // transparent (i.e. cull only when the entire region is fully solid).
            //
            // Checking only the corner voxel (u_coord, v_coord) caused incorrect
            // face culling when the corner was solid but other voxels in the region
            // were air, producing transparent holes at LOD 1+ chunk boundaries.
            let u_coord = coords[face.u_axis];
            let v_coord = coords[face.v_axis];

            for du in 0..step {
                for dv in 0..step {
                    let u = u_coord + du;
                    let v = v_coord + dv;
                    if u >= CHUNK_SIZE || v >= CHUNK_SIZE {
                        return true; // out of bounds → treat as air → face visible
                    }
                    let slice_index = border_slice_index(face_index, u, v);
                    let neighbor = slice[slice_index];
                    if !neighbor.is_solid() || neighbor.color()[3] < 1.0 {
                        return true; // any gap in the step×step region → face visible
                    }
                }
            }
            false // entire step×step region is solid and opaque → cull
        }
    }
}

/// Maps a `FaceDir` to its conventional face index (0..6).
#[inline]
fn face_dir_to_index(face: &FaceDir) -> usize {
    // FACE_DIRS[0] = +Y, [1] = -Y, [2] = +X, [3] = -X, [4] = +Z, [5] = -Z
    match (face.axis, face.positive) {
        (1, true) => 0,  // +Y
        (1, false) => 1, // -Y
        (0, true) => 2,  // +X
        (0, false) => 3, // -X
        (2, true) => 4,  // +Z
        (2, false) => 5, // -Z
        _ => unreachable!(),
    }
}

/// Computes the index into a `border_slice` array for a given face and
/// local (u, v) coordinates.
///
/// The packing matches `Chunk::border_slice`:
/// - Face 0 (+Y): `x * CHUNK_SIZE + z`
/// - Face 1 (-Y): `x * CHUNK_SIZE + z`
/// - Face 2 (+X): `y * CHUNK_SIZE + z`
/// - Face 3 (-X): `y * CHUNK_SIZE + z`
/// - Face 4 (+Z): `x * CHUNK_SIZE + y`
/// - Face 5 (-Z): `x * CHUNK_SIZE + y`
///
/// The `u_coord` and `v_coord` here are in the FaceDir's tangent-axis space.
#[inline]
fn border_slice_index(face_index: usize, u_coord: usize, v_coord: usize) -> usize {
    // FaceDir tangent axes vs border_slice packing:
    //   Face 0/1 (+Y/-Y): u=X(0), v=Z(2) -> border_slice packs [x * CS + z] -> u * CS + v
    //   Face 2/3 (+X/-X): u=Z(2), v=Y(1) -> border_slice packs [y * CS + z] -> v * CS + u
    //   Face 4/5 (+Z/-Z): u=X(0), v=Y(1) -> border_slice packs [x * CS + y] -> u * CS + v
    match face_index {
        0 | 1 => u_coord * CHUNK_SIZE + v_coord,
        2 | 3 => v_coord * CHUNK_SIZE + u_coord,
        4 | 5 => u_coord * CHUNK_SIZE + v_coord,
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::DefaultVoxel;

    const MAX: usize = CHUNK_SIZE - 1;

    /// For each face index `[+Y, -Y, +X, -X, +Z, -Z]`: the opposite face, the
    /// border cell in this chunk, and the touching cell in the neighbor chunk.
    /// Coordinates are deliberately asymmetric (3 vs 7) so a swapped (u, v)
    /// lookup in the border slice would be caught.
    fn face_cases() -> [(usize, usize, (usize, usize, usize), (usize, usize, usize)); 6] {
        [
            (0, 1, (3, MAX, 7), (3, 0, 7)),
            (1, 0, (3, 0, 7), (3, MAX, 7)),
            (2, 3, (MAX, 3, 7), (0, 3, 7)),
            (3, 2, (0, 3, 7), (MAX, 3, 7)),
            (4, 5, (3, 7, MAX), (3, 7, 0)),
            (5, 4, (3, 7, 0), (3, 7, MAX)),
        ]
    }

    fn single(cell: (usize, usize, usize)) -> Chunk<DefaultVoxel> {
        let mut chunk = Chunk::new();
        chunk.set(cell.0, cell.1, cell.2, DefaultVoxel::Rock);
        chunk
    }

    fn mesh_vertices(
        chunk: &Chunk<DefaultVoxel>,
        face: usize,
        slice_src: &Chunk<DefaultVoxel>,
        opposite: usize,
    ) -> usize {
        let mut neighbors = ChunkNeighbors::<DefaultVoxel>::default();
        neighbors.faces[face] = Some(slice_src.border_slice(opposite));
        generate_chunk_mesh_with_neighbors(chunk, &neighbors, 1).count_vertices()
    }

    #[test]
    fn solid_neighbor_culls_the_touching_face_on_every_side() {
        for (face, opposite, cell, touching) in face_cases() {
            let vertices = mesh_vertices(&single(cell), face, &single(touching), opposite);
            assert_eq!(
                vertices, 20,
                "face {face}: one of six quads (4 vertices) should be culled"
            );
        }
    }

    #[test]
    fn neighbor_solid_at_a_different_cell_does_not_cull() {
        for (face, opposite, cell, touching) in face_cases() {
            // Swap the two in-plane coordinates of the neighbor cell.
            let swapped = match face {
                0 | 1 => (touching.2, touching.1, touching.0),
                2 | 3 => (touching.0, touching.2, touching.1),
                _ => (touching.1, touching.0, touching.2),
            };
            let vertices = mesh_vertices(&single(cell), face, &single(swapped), opposite);
            assert_eq!(
                vertices, 24,
                "face {face}: misaligned neighbor must not cull"
            );
        }
    }

    #[test]
    fn missing_or_empty_neighbor_keeps_all_faces() {
        let chunk = single((0, 0, 0));
        let none = ChunkNeighbors::<DefaultVoxel>::default();
        assert_eq!(
            generate_chunk_mesh_with_neighbors(&chunk, &none, 1).count_vertices(),
            24
        );

        let empty = Chunk::<DefaultVoxel>::new();
        assert_eq!(mesh_vertices(&chunk, 3, &empty, 2), 24);
    }

    use crate::mesh::test_voxel::{GLASS, TwoMaterialVoxel};

    fn quad_count(mesh: &Mesh) -> usize {
        mesh.count_vertices() / 4
    }

    #[test]
    fn faces_are_split_into_one_mesh_per_material() {
        let mut chunk = Chunk::<TwoMaterialVoxel>::new();
        chunk.set(2, 2, 2, TwoMaterialVoxel::Stone);
        chunk.set(8, 8, 8, TwoMaterialVoxel::Glass);
        chunk.set(12, 8, 8, TwoMaterialVoxel::Glass);
        let neighbors = ChunkNeighbors::default();

        let meshes = generate_chunk_material_meshes(&chunk, &neighbors, 1);

        let ids: Vec<_> = meshes.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, vec![TerrainMaterialId::DEFAULT, GLASS]);
        assert_eq!(quad_count(&meshes[0].1), 6);
        assert_eq!(quad_count(&meshes[1].1), 12);
    }

    #[test]
    fn material_meshes_hold_the_same_quads_as_the_single_mesh() {
        let mut chunk = Chunk::<TwoMaterialVoxel>::new();
        for x in 0..6 {
            for z in 0..6 {
                let voxel = if (x + z) % 3 == 0 {
                    TwoMaterialVoxel::Glass
                } else {
                    TwoMaterialVoxel::Stone
                };
                chunk.set(x, 4, z, voxel);
            }
        }
        let neighbors = ChunkNeighbors::default();

        for step in [1, 2] {
            let single = generate_chunk_mesh_with_neighbors(&chunk, &neighbors, step);
            let split = generate_chunk_material_meshes(&chunk, &neighbors, step);
            let total: usize = split.iter().map(|(_, mesh)| quad_count(mesh)).sum();
            assert_eq!(total, quad_count(&single), "step {step}");
        }
    }

    #[test]
    fn a_material_without_visible_faces_has_no_mesh() {
        let mut chunk = Chunk::<TwoMaterialVoxel>::new();
        chunk.set(3, 3, 3, TwoMaterialVoxel::Glass);
        let neighbors = ChunkNeighbors::default();

        let meshes = generate_chunk_material_meshes(&chunk, &neighbors, 1);

        assert_eq!(meshes.len(), 1);
        assert_eq!(meshes[0].0, GLASS);
    }

    #[test]
    fn empty_chunk_has_no_material_meshes() {
        let chunk = Chunk::<TwoMaterialVoxel>::new();
        let neighbors = ChunkNeighbors::default();
        assert!(generate_chunk_material_meshes(&chunk, &neighbors, 1).is_empty());
    }

    #[test]
    fn caller_routing_can_send_every_voxel_to_one_material() {
        let mut chunk = Chunk::<TwoMaterialVoxel>::new();
        chunk.set(2, 2, 2, TwoMaterialVoxel::Stone);
        chunk.set(8, 8, 8, TwoMaterialVoxel::Glass);
        let neighbors = ChunkNeighbors::default();

        let meshes = generate_chunk_material_meshes_with(&chunk, &neighbors, 1, &|_| {
            TerrainMaterialId::DEFAULT
        });

        assert_eq!(meshes.len(), 1);
        assert_eq!(quad_count(&meshes[0].1), 12);
    }
}
