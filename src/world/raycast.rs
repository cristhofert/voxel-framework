//! DDA (Digital Differential Analysis) voxel raycasting.
//!
//! # Algorithm
//!
//! This module implements the classic 3-D DDA traversal introduced by Amanatides
//! and Woo (1987).  Starting from `origin`, the algorithm maintains three
//! "time-to-next-boundary" values (`t_max_x/y/z`).  At each iteration it
//! advances across the voxel boundary that is reached soonest, records which
//! axis was crossed (to reconstruct the face normal), and samples the new voxel.
//! Because only one boundary is crossed per step, every solid voxel on the ray
//! is guaranteed to be visited in order.
//!
//! # Coordinate space
//!
//! All positions are in **world space**, where each voxel occupies a
//! `VOXEL_SIZE`-unit cube.  Integer grid coordinates correspond to voxel
//! minimum corners; the center of voxel `(vx, vy, vz)` is at
//! `(vx + 0.5, vy + 0.5, vz + 0.5)`.
//!
//! # Integration
//!
//! Call [`raycast`] from any Bevy system that has read access to
//! [`crate::world::ChunkManager`] and the chunk query.  The returned
//! [`RaycastHit`] gives you the chunk coordinate, local voxel index, world
//! position, face normal, and travel distance — enough to drive both mining and
//! block-placement logic.
//!
//! ```no_run
//! # use bevy::prelude::*;
//! # use voxel_framework::world::{ChunkManager, raycast::raycast};
//! # use voxel_framework::voxel::DefaultVoxel;
//! # use voxel_framework::chunk::Chunk;
//! # fn example(
//! #     manager: &ChunkManager,
//! #     chunks: &Query<&Chunk<DefaultVoxel>>,
//! # ) {
//! let origin    = Vec3::new(0.0, 64.0, 0.0);
//! let direction = Vec3::new(0.0, -1.0, 0.0); // straight down
//! if let Some(hit) = raycast(origin, direction, 8.0, manager, chunks) {
//!     println!("hit voxel {:?} at distance {:.2}", hit.local, hit.distance);
//! }
//! # }
//! ```

use bevy::prelude::*;

use crate::chunk::{CHUNK_SIZE, Chunk, ChunkCoord, VOXEL_SIZE, world_to_chunk_coord};
use crate::voxel::VoxelType;

use super::ChunkManager;

/// How far, in world units, the built-in placement adapter reaches from the
/// camera, and the default of
/// `interaction::MiningConfig::reach` for the mining
/// adapter (`CONTRACT.md`, section 5). A game with its own interaction
/// systems passes its own distance to [`raycast`].
pub const INTERACTION_REACH: f32 = 6.0;

/// Describes the first solid voxel intersected by a ray.
///
/// Returned by [`raycast`] when the ray hits a solid voxel before
/// `max_distance` is exceeded.
///
/// # Examples
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use voxel_framework::world::{ChunkManager, raycast::raycast};
/// # use voxel_framework::voxel::DefaultVoxel;
/// # use voxel_framework::chunk::Chunk;
/// # fn example(manager: &ChunkManager, chunks: &Query<&Chunk<DefaultVoxel>>) {
/// if let Some(hit) = raycast(Vec3::ZERO, Vec3::X, 16.0, manager, chunks) {
///     // Place a block one step back along the face normal.
///     let place_pos = hit.position + hit.face_normal;
///     println!("chunk {:?}, local {:?}", hit.chunk_coord, hit.local);
/// }
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct RaycastHit {
    /// World-space center of the hit voxel, i.e. `(vx + 0.5, vy + 0.5, vz + 0.5)`.
    pub position: Vec3,
    /// Integer chunk coordinate (in chunk-grid units) that contains the hit voxel.
    ///
    /// Multiply by `CHUNK_SIZE` to get the chunk's world-space origin.
    pub chunk_coord: ChunkCoord,
    /// Local `(x, y, z)` index of the hit voxel within its chunk.
    ///
    /// Each component is in `[0, CHUNK_SIZE)`.
    pub local: (usize, usize, usize),
    /// Outward unit normal of the voxel face that was struck.
    ///
    /// One axis component is `±1.0`, the other two are `0.0`.
    /// For a voxel entered from its origin (the ray starts inside), this is
    /// `Vec3::ZERO`.
    pub face_normal: Vec3,
    /// Travel distance along the ray from `origin` to the hit voxel boundary, in world units.
    ///
    /// `0.0` when the ray origin is already inside a solid voxel.
    pub distance: f32,
}

/// Cast a ray through the voxel world and return the first solid voxel hit.
///
/// Uses a 3-D DDA traversal so every voxel on the ray path is visited in
/// order without skipping any.
///
/// # Parameters
///
/// - `origin` — World-space ray start position.
/// - `direction` — Ray direction (need not be normalised; the function
///   normalises it internally).
/// - `max_distance` — Maximum travel distance in world units.  The traversal
///   stops as soon as the current `t` value exceeds this limit.
/// - `manager` — The chunk registry used to resolve world coordinates to
///   chunk entities.
/// - `chunks` — ECS query providing read access to chunk data.
///
/// # Return value
///
/// Returns `Some(RaycastHit)` for the **first** solid voxel the ray enters.
/// Returns `None` when the ray travels `max_distance` without striking a
/// solid voxel, or if all traversed chunks are unloaded.
///
/// # Examples
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use voxel_framework::world::{ChunkManager, raycast::raycast};
/// # use voxel_framework::voxel::DefaultVoxel;
/// # use voxel_framework::chunk::Chunk;
/// # fn example(manager: &ChunkManager, chunks: &Query<&Chunk<DefaultVoxel>>) {
/// let origin    = Vec3::new(8.0, 70.0, 8.0);
/// let direction = Vec3::new(1.0, -0.2, 0.0);
/// match raycast(origin, direction, 10.0, manager, chunks) {
///     Some(hit) => println!("hit at distance {:.2}, face {:?}", hit.distance, hit.face_normal),
///     None      => println!("no solid voxel in range"),
/// }
/// # }
/// ```
pub fn raycast<V: VoxelType>(
    origin: Vec3,
    direction: Vec3,
    max_distance: f32,
    manager: &ChunkManager,
    chunks: &Query<&Chunk<V>>,
) -> Option<RaycastHit> {
    crate::profile_span!("voxel::world::raycast");
    let dir = direction.normalize();

    // Current voxel position (integer grid)
    let mut vx = origin.x.floor() as i32;
    let mut vy = origin.y.floor() as i32;
    let mut vz = origin.z.floor() as i32;

    // Step direction: +1 or -1 per axis
    let step_x = if dir.x >= 0.0 { 1i32 } else { -1i32 };
    let step_y = if dir.y >= 0.0 { 1i32 } else { -1i32 };
    let step_z = if dir.z >= 0.0 { 1i32 } else { -1i32 };

    // tDelta: how far along the ray (in t units) to cross one voxel on each axis
    let delta_x = if dir.x.abs() > f32::EPSILON {
        VOXEL_SIZE / dir.x.abs()
    } else {
        f32::MAX
    };
    let delta_y = if dir.y.abs() > f32::EPSILON {
        VOXEL_SIZE / dir.y.abs()
    } else {
        f32::MAX
    };
    let delta_z = if dir.z.abs() > f32::EPSILON {
        VOXEL_SIZE / dir.z.abs()
    } else {
        f32::MAX
    };

    // tMax: distance along ray to the next voxel boundary on each axis
    let next_x = if step_x > 0 {
        vx as f32 + 1.0
    } else {
        vx as f32
    };
    let next_y = if step_y > 0 {
        vy as f32 + 1.0
    } else {
        vy as f32
    };
    let next_z = if step_z > 0 {
        vz as f32 + 1.0
    } else {
        vz as f32
    };

    let mut t_max_x = if dir.x.abs() > f32::EPSILON {
        (next_x - origin.x) / dir.x
    } else {
        f32::MAX
    };
    let mut t_max_y = if dir.y.abs() > f32::EPSILON {
        (next_y - origin.y) / dir.y
    } else {
        f32::MAX
    };
    let mut t_max_z = if dir.z.abs() > f32::EPSILON {
        (next_z - origin.z) / dir.z
    } else {
        f32::MAX
    };

    // Check the initial voxel before any stepping
    {
        let world_pos = Vec3::new(vx as f32 + 0.5, vy as f32 + 0.5, vz as f32 + 0.5);
        let coord = world_to_chunk_coord(world_pos);
        if let Some(entity) = manager.get_entity(coord)
            && let Ok(chunk) = chunks.get(entity)
        {
            let lx = (vx.rem_euclid(CHUNK_SIZE as i32)) as usize;
            let ly = (vy.rem_euclid(CHUNK_SIZE as i32)) as usize;
            let lz = (vz.rem_euclid(CHUNK_SIZE as i32)) as usize;
            if chunk.is_solid_at(lx, ly, lz) {
                return Some(RaycastHit {
                    position: world_pos,
                    chunk_coord: coord,
                    local: (lx, ly, lz),
                    face_normal: Vec3::ZERO,
                    distance: 0.0,
                });
            }
        }
    }

    loop {
        // Advance to next voxel boundary — pick the closest axis and record which one.
        let (t, last_step_axis): (f32, u8);
        if t_max_x < t_max_y && t_max_x < t_max_z {
            t = t_max_x;
            if t > max_distance {
                break;
            }
            vx += step_x;
            t_max_x += delta_x;
            last_step_axis = 0;
        } else if t_max_y < t_max_z {
            t = t_max_y;
            if t > max_distance {
                break;
            }
            vy += step_y;
            t_max_y += delta_y;
            last_step_axis = 1;
        } else {
            t = t_max_z;
            if t > max_distance {
                break;
            }
            vz += step_z;
            t_max_z += delta_z;
            last_step_axis = 2;
        }

        let world_pos = Vec3::new(vx as f32 + 0.5, vy as f32 + 0.5, vz as f32 + 0.5);
        let coord = world_to_chunk_coord(world_pos);

        let entity = match manager.get_entity(coord) {
            Some(e) => e,
            None => continue,
        };
        let chunk = match chunks.get(entity) {
            Ok(c) => c,
            Err(_) => continue,
        };

        let lx = (vx.rem_euclid(CHUNK_SIZE as i32)) as usize;
        let ly = (vy.rem_euclid(CHUNK_SIZE as i32)) as usize;
        let lz = (vz.rem_euclid(CHUNK_SIZE as i32)) as usize;

        if chunk.is_solid_at(lx, ly, lz) {
            // Face normal: opposite to the step direction on the last-crossed axis
            let face_normal = match last_step_axis {
                0 => Vec3::new(-(step_x as f32), 0.0, 0.0),
                1 => Vec3::new(0.0, -(step_y as f32), 0.0),
                _ => Vec3::new(0.0, 0.0, -(step_z as f32)),
            };

            return Some(RaycastHit {
                position: world_pos,
                chunk_coord: coord,
                local: (lx, ly, lz),
                face_normal,
                distance: t,
            });
        }
    }

    None
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::Chunk;
    use crate::voxel::DefaultVoxel;
    use crate::world::ChunkManager;

    /// Build a minimal Bevy World, spawn a chunk entity, register it in a
    /// ChunkManager, and return (world, manager).
    fn setup_world_with_chunk(fill: impl Fn(&mut Chunk<DefaultVoxel>)) -> (World, ChunkManager) {
        let mut world = World::new();
        let mut chunk = Chunk::<DefaultVoxel>::new();
        fill(&mut chunk);
        let entity = world.spawn(chunk).id();

        let mut manager = ChunkManager::default();
        // Chunk at coord (0,0,0) spans world positions [0, 16)^3
        manager.register(IVec3::ZERO, entity);

        (world, manager)
    }

    #[test]
    fn test_raycast_hits_solid_voxel() {
        // Place a single solid voxel at local (8,8,8) → world center ~(8.5, 8.5, 8.5)
        let (mut world, manager) = setup_world_with_chunk(|chunk| {
            chunk.set(8, 8, 8, DefaultVoxel::Stone);
        });

        // Ray starts far on +X axis, aimed toward the solid voxel
        let origin = Vec3::new(-5.0, 8.5, 8.5);
        let direction = Vec3::new(1.0, 0.0, 0.0);

        let mut system_state =
            bevy::ecs::system::SystemState::<Query<&Chunk<DefaultVoxel>>>::new(&mut world);
        let chunks = system_state.get(&world);

        let hit = raycast(origin, direction, 50.0, &manager, &chunks);
        assert!(hit.is_some(), "expected a hit but got None");
        let hit = hit.unwrap();
        assert_eq!(hit.local, (8, 8, 8));
        assert_eq!(hit.chunk_coord, IVec3::ZERO);
    }

    #[test]
    fn test_raycast_misses_empty_chunk() {
        // All-air chunk
        let (mut world, manager) = setup_world_with_chunk(|_| {});

        let origin = Vec3::new(-5.0, 8.5, 8.5);
        let direction = Vec3::new(1.0, 0.0, 0.0);

        let mut system_state =
            bevy::ecs::system::SystemState::<Query<&Chunk<DefaultVoxel>>>::new(&mut world);
        let chunks = system_state.get(&world);

        let hit = raycast(origin, direction, 50.0, &manager, &chunks);
        assert!(hit.is_none(), "expected None but got a hit");
    }

    #[test]
    fn test_raycast_correct_face_normal() {
        // Solid voxel at local (4,8,8) → world ~(4.5, 8.5, 8.5)
        // Ray coming from +X (right side), so the hit face normal should point +X
        let (mut world, manager) = setup_world_with_chunk(|chunk| {
            chunk.set(4, 8, 8, DefaultVoxel::Stone);
        });

        // Approach from the right: origin at x=20, shoot in -X direction
        let origin = Vec3::new(20.0, 8.5, 8.5);
        let direction = Vec3::new(-1.0, 0.0, 0.0);

        let mut system_state =
            bevy::ecs::system::SystemState::<Query<&Chunk<DefaultVoxel>>>::new(&mut world);
        let chunks = system_state.get(&world);

        let hit = raycast(origin, direction, 50.0, &manager, &chunks);
        assert!(hit.is_some(), "expected a hit but got None");
        let hit = hit.unwrap();
        assert_eq!(hit.local, (4, 8, 8));
        // Approaching from +X with step=-1 → face_normal = -(-1) = +1 on X
        assert_eq!(hit.face_normal, Vec3::new(1.0, 0.0, 0.0));
    }

    // ── Multi-chunk cases ─────────────────────────────────────────────────────

    use crate::test_support::world_with_chunks;

    fn chunk_with(voxels: &[(usize, usize, usize)]) -> Chunk<DefaultVoxel> {
        let mut chunk = Chunk::new();
        for &(x, y, z) in voxels {
            chunk.set(x, y, z, DefaultVoxel::Stone);
        }
        chunk
    }

    fn cast(world: &mut World, origin: Vec3, dir: Vec3, max: f32) -> Option<RaycastHit> {
        let mut state = bevy::ecs::system::SystemState::<(
            Res<ChunkManager>,
            Query<&Chunk<DefaultVoxel>>,
        )>::new(world);
        let (manager, chunks) = state.get(world);
        raycast(origin, dir, max, &manager, &chunks)
    }

    #[test]
    fn ray_crosses_two_empty_chunks_before_hitting_the_third() {
        let mut world = world_with_chunks([
            (IVec3::ZERO, Chunk::new()),
            (IVec3::new(1, 0, 0), Chunk::new()),
            (IVec3::new(2, 0, 0), chunk_with(&[(3, 8, 8)])),
        ]);

        let hit = cast(&mut world, Vec3::new(0.5, 8.5, 8.5), Vec3::X, 100.0)
            .expect("ray should reach the third chunk");

        assert_eq!(hit.chunk_coord, IVec3::new(2, 0, 0));
        assert_eq!(hit.local, (3, 8, 8));
        assert_eq!(hit.face_normal, Vec3::NEG_X);
        // Enters voxel x = 35 at its min face: 35.0 - 0.5.
        assert!(
            (hit.distance - 34.5).abs() < 1e-4,
            "distance {}",
            hit.distance
        );
    }

    #[test]
    fn ray_in_negative_direction_hits_lower_chunk_last_cell() {
        let mut world = world_with_chunks([
            (IVec3::new(-1, 0, 0), chunk_with(&[(15, 4, 4)])),
            (IVec3::ZERO, Chunk::new()),
        ]);

        let hit = cast(&mut world, Vec3::new(5.5, 4.5, 4.5), Vec3::NEG_X, 20.0)
            .expect("ray should hit voxel at world x = -1");

        assert_eq!(hit.chunk_coord, IVec3::new(-1, 0, 0));
        assert_eq!(hit.local, (15, 4, 4));
        assert_eq!(hit.position, Vec3::new(-0.5, 4.5, 4.5));
        assert_eq!(hit.face_normal, Vec3::X);
    }

    #[test]
    fn ray_skips_unloaded_gap_and_hits_beyond_it() {
        let mut world = world_with_chunks([
            (IVec3::ZERO, Chunk::new()),
            // chunk (1, 0, 0) intentionally not loaded
            (IVec3::new(2, 0, 0), chunk_with(&[(0, 1, 1)])),
        ]);

        let hit = cast(&mut world, Vec3::new(1.5, 1.5, 1.5), Vec3::X, 64.0)
            .expect("unloaded chunks are treated as empty");
        assert_eq!(hit.chunk_coord, IVec3::new(2, 0, 0));
    }

    #[test]
    fn hit_beyond_max_distance_is_ignored() {
        let mut world = world_with_chunks([(IVec3::ZERO, chunk_with(&[(10, 0, 0)]))]);

        assert!(cast(&mut world, Vec3::new(0.5, 0.5, 0.5), Vec3::X, 5.0).is_none());
        assert!(cast(&mut world, Vec3::new(0.5, 0.5, 0.5), Vec3::X, 10.0).is_some());
    }

    #[test]
    fn origin_inside_solid_hits_immediately() {
        let mut world = world_with_chunks([(IVec3::ZERO, chunk_with(&[(2, 2, 2)]))]);

        let hit = cast(&mut world, Vec3::new(2.5, 2.5, 2.5), Vec3::Y, 10.0).unwrap();
        assert_eq!(hit.local, (2, 2, 2));
        assert_eq!(hit.distance, 0.0);
        assert_eq!(hit.face_normal, Vec3::ZERO);
    }

    #[test]
    fn diagonal_ray_across_a_chunk_corner_hits_target() {
        let mut world = world_with_chunks([
            (IVec3::ZERO, Chunk::new()),
            (IVec3::new(1, 0, 0), Chunk::new()),
            (IVec3::new(0, 0, 1), Chunk::new()),
            (IVec3::new(1, 0, 1), chunk_with(&[(1, 5, 1)])),
        ]);

        let hit = cast(
            &mut world,
            Vec3::new(14.5, 5.5, 14.5),
            Vec3::new(1.0, 0.0, 1.0),
            10.0,
        )
        .expect("diagonal ray should hit across the corner");
        assert_eq!(hit.chunk_coord, IVec3::new(1, 0, 1));
        assert_eq!(hit.local, (1, 5, 1));
    }
}
