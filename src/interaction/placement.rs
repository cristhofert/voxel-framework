//! Voxel placement (block-placing) API.
//!
//! # Design — pure functions, no implicit systems
//!
//! This module mirrors the mining module's architecture: all placement logic
//! lives in free functions so game code retains full scheduling control.
//! [`PlacementPlugin`] only registers the required resources and message
//! types; it adds **no** systems of its own.
//!
//! # Integration pattern
//!
//! ```no_run
//! # use bevy::prelude::*;
//! # use voxel_framework::interaction::placement::{
//! #     PlacementPlugin, PlacementConfig, PlacementState, VoxelPlaced,
//! #     try_place_voxel, tick_placement,
//! # };
//! # use voxel_framework::world::{ChunkManager, ChunkModified};
//! # use voxel_framework::chunk::Chunk;
//! # use voxel_framework::voxel::DefaultVoxel;
//! // 1. Add the plugin once when building the App.
//! //    App::new().add_plugins(PlacementPlugin);
//!
//! // 2. In your input system, call tick_placement every frame and
//! //    try_place_voxel once per button press.
//! fn my_placement_system(
//!     mut state:    ResMut<PlacementState>,
//!     config:       Res<PlacementConfig>,
//!     manager:      Res<ChunkManager>,
//!     mut chunks:   Query<&mut Chunk<DefaultVoxel>>,
//!     mut placed:   MessageWriter<VoxelPlaced>,
//!     mut modified: MessageWriter<ChunkModified>,
//!     time:         Res<Time>,
//! ) {
//!     tick_placement(time.delta_secs(), &mut state, &config);
//!
//!     let place_pressed = true; // replace with real input
//!     if place_pressed {
//!         try_place_voxel(
//!             IVec3::ZERO, (8, 8, 8), DefaultVoxel::Rock,
//!             IVec3::Y, // face the block was placed against
//!             &mut state, &config, &manager,
//!             &mut chunks, &mut placed, &mut modified,
//!         );
//!     }
//! }
//! ```

use bevy::prelude::*;

use crate::chunk::Chunk;
use crate::voxel::VoxelType;

use crate::world::{ChunkManager, ChunkModified, record_voxel_edit};

// ─── Resources ───────────────────────────────────────────────────────────────

/// Configuration for the block placement system.
///
/// Insert this resource before adding [`PlacementPlugin`], or mutate it at
/// runtime to change placement speed.
#[derive(Resource, Debug, Clone)]
pub struct PlacementConfig {
    /// Minimum time in seconds that must elapse between two successive placements.
    ///
    /// Prevents click-spam from placing blocks faster than intended.
    /// **Default: `0.25` seconds.**
    pub cooldown: f32,
}

impl Default for PlacementConfig {
    fn default() -> Self {
        Self { cooldown: 0.25 }
    }
}

/// Runtime state for the placement cooldown timer.
///
/// Initialised to `cooldown_elapsed = 0.0` (on cooldown) so the player
/// cannot place a block the instant the game starts.  Call
/// [`tick_placement`] every frame to advance the timer.
#[derive(Resource, Default, Debug)]
pub struct PlacementState {
    /// Seconds elapsed since the last successful placement.
    ///
    /// Capped at `config.cooldown`; placement is allowed when this value
    /// equals or exceeds that threshold.
    pub cooldown_elapsed: f32,
}

impl PlacementState {
    /// Returns true if placement is currently allowed (cooldown expired).
    pub fn can_place(&self, config: &PlacementConfig) -> bool {
        self.cooldown_elapsed >= config.cooldown
    }
}

// ─── Messages ────────────────────────────────────────────────────────────────

/// Message fired once when a voxel is successfully placed.
///
/// Emitted by [`try_place_voxel`] on the same frame the voxel is written.
/// Systems that react to new blocks (e.g. sound effects, achievement tracking)
/// should read this message.
#[derive(Message, Debug, Clone)]
pub struct VoxelPlaced {
    /// Chunk-grid coordinate of the chunk that received the new voxel.
    pub chunk_coord: IVec3,
    /// Local voxel index `(x, y, z)` within the chunk.  Each component is in
    /// `[0, CHUNK_SIZE)`.
    pub local: (usize, usize, usize),
    /// World-space center of the newly placed voxel.
    pub world_pos: Vec3,
    /// Integer face normal of the surface the block was placed against.
    ///
    /// Each component is `−1`, `0`, or `1`.  Use [`crate::chunk::face_to_state`]
    /// to convert this to a compact 3-bit state value.
    pub face_normal: IVec3,
}

// ─── Free functions ───────────────────────────────────────────────────────────

/// Sends [`ChunkModified`] for neighboring chunks that share the border of
/// the voxel at `local` within `chunk_coord`.
///
/// Placement and mining on a chunk border also affects the adjacent chunk's
/// mesh — its border faces need to be re-evaluated with the updated data.
fn notify_border_neighbors(
    chunk_coord: IVec3,
    local: (usize, usize, usize),
    modified: &mut MessageWriter<ChunkModified>,
) {
    use crate::chunk::CHUNK_SIZE;
    let (x, y, z) = local;
    let offsets: [(usize, IVec3); 6] = [
        (x, IVec3::NEG_X),
        (CHUNK_SIZE - 1 - x, IVec3::X),
        (y, IVec3::NEG_Y),
        (CHUNK_SIZE - 1 - y, IVec3::Y),
        (z, IVec3::NEG_Z),
        (CHUNK_SIZE - 1 - z, IVec3::Z),
    ];
    for (dist, dir) in offsets {
        if dist == 0 {
            modified.write(ChunkModified(chunk_coord + dir));
        }
    }
}

/// Compute the world-space center of a voxel given its chunk coord and local index.
fn voxel_world_pos(chunk_coord: IVec3, local: (usize, usize, usize)) -> Vec3 {
    let chunk_origin = chunk_coord.as_vec3() * crate::chunk::CHUNK_SIZE as f32;
    chunk_origin
        + Vec3::new(
            local.0 as f32 + 0.5,
            local.1 as f32 + 0.5,
            local.2 as f32 + 0.5,
        )
}

/// Attempt to place a voxel at the given chunk-local position.
///
/// Call this **once** on the frame the place button is pressed — not every
/// frame.
///
/// The function returns `false` (and does nothing) in two cases:
///
/// 1. **Cooldown active** — `state.cooldown_elapsed < config.cooldown`.  Call
///    [`tick_placement`] every frame so the timer advances.
/// 2. **Target already solid** — the destination voxel is not air; placement
///    into occupied cells is not allowed.
///
/// On success the function:
///
/// 1. Writes `voxel` into the chunk at `(target_local.0, target_local.1,
///    target_local.2)`.
/// 2. Resets `state.cooldown_elapsed` to `0.0`.
/// 3. Writes a [`VoxelPlaced`] message.
/// 4. Writes a [`crate::world::ChunkModified`] message to trigger remeshing.
///
/// # Parameters
///
/// - `target_chunk` — Chunk-grid coordinate of the destination chunk.
/// - `target_local` — Local `(x, y, z)` voxel index within the chunk.
/// - `voxel` — The voxel value to write.
/// - `state` — Mutable reference to the shared [`PlacementState`] resource.
/// - `config` — Read-only placement configuration (cooldown).
/// - `manager` — Chunk registry used to look up the chunk entity.
/// - `chunks` — Mutable query used to write the new voxel.
/// - `placed` — Message writer for [`VoxelPlaced`].
/// - `modified` — Message writer for [`crate::world::ChunkModified`].
///
/// # Return value
///
/// `true` if the voxel was placed, `false` if placement was rejected.
///
/// # Examples
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use voxel_framework::interaction::placement::{PlacementConfig, PlacementState, VoxelPlaced, try_place_voxel};
/// # use voxel_framework::world::{ChunkManager, ChunkModified};
/// # use voxel_framework::chunk::Chunk;
/// # use voxel_framework::voxel::DefaultVoxel;
/// fn on_click(
///     mut state:    ResMut<PlacementState>,
///     config:       Res<PlacementConfig>,
///     manager:      Res<ChunkManager>,
///     mut chunks:   Query<&mut Chunk<DefaultVoxel>>,
///     mut placed:   MessageWriter<VoxelPlaced>,
///     mut modified: MessageWriter<ChunkModified>,
/// ) {
///     let placed_ok = try_place_voxel(
///         IVec3::ZERO, (8, 8, 8), DefaultVoxel::Rock,
///         IVec3::Y, // face normal: placed on top surface
///         &mut state, &config, &manager,
///         &mut chunks, &mut placed, &mut modified,
///     );
///     if !placed_ok {
///         println!("placement rejected (cooldown or occupied)");
///     }
/// }
/// ```
pub fn try_place_voxel<V: VoxelType>(
    target_chunk: IVec3,
    target_local: (usize, usize, usize),
    voxel: V,
    face_normal: IVec3,
    state: &mut PlacementState,
    config: &PlacementConfig,
    manager: &ChunkManager,
    chunks: &mut Query<&mut Chunk<V>>,
    placed: &mut MessageWriter<VoxelPlaced>,
    modified: &mut MessageWriter<ChunkModified>,
) -> bool {
    if !state.can_place(config) {
        return false;
    }

    let Some(entity) = manager.get_entity(target_chunk) else {
        return false;
    };

    let Ok(mut chunk) = chunks.get_mut(entity) else {
        return false;
    };

    let (x, y, z) = target_local;

    // Only place into empty (non-solid) voxels.
    if chunk.get(x, y, z).is_solid() {
        return false;
    }

    let replaced = chunk.get(x, y, z);
    chunk.set(x, y, z, voxel);
    chunk.set_state(x, y, z, crate::chunk::face_to_state(face_normal));
    record_voxel_edit(
        target_chunk,
        target_local,
        replaced,
        voxel,
        manager,
        chunks,
        modified,
    );
    state.cooldown_elapsed = 0.0;

    let world_pos = voxel_world_pos(target_chunk, target_local);

    placed.write(VoxelPlaced {
        chunk_coord: target_chunk,
        local: target_local,
        world_pos,
        face_normal,
    });

    modified.write(ChunkModified(target_chunk));
    notify_border_neighbors(target_chunk, target_local, modified);

    true
}

/// Advance the placement cooldown timer by `delta_secs`.
///
/// Call this **every frame** unconditionally (regardless of whether the player
/// is pressing the place button) so the cooldown always counts down.  The
/// elapsed value is capped at `config.cooldown` to prevent unbounded growth.
///
/// # Examples
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use voxel_framework::interaction::placement::{PlacementConfig, PlacementState, tick_placement};
/// fn every_frame(
///     mut state: ResMut<PlacementState>,
///     config:    Res<PlacementConfig>,
///     time:      Res<Time>,
/// ) {
///     tick_placement(time.delta_secs(), &mut state, &config);
/// }
/// ```
pub fn tick_placement(delta_secs: f32, state: &mut PlacementState, config: &PlacementConfig) {
    state.cooldown_elapsed = (state.cooldown_elapsed + delta_secs).min(config.cooldown);
}

// ─── Plugin ───────────────────────────────────────────────────────────────────

/// Bevy plugin that registers the placement subsystem.
///
/// Adds the following to the [`bevy::prelude::App`]:
///
/// - [`PlacementConfig`] resource (initialised with defaults — `cooldown: 0.25 s`)
/// - [`PlacementState`] resource (initialised at default / on cooldown)
/// - [`VoxelPlaced`] message type
///
/// Does **not** add any systems.  Game code is responsible for calling
/// [`try_place_voxel`] and [`tick_placement`] from its own update systems.
pub struct PlacementPlugin;

impl Plugin for PlacementPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlacementConfig>();
        app.init_resource::<PlacementState>();
        app.add_message::<VoxelPlaced>();
    }
}

// ─── PlacementInputPlugin ─────────────────────────────────────────────────────

/// Convenience plugin that wires mouse input to the placement API automatically.
///
/// `PlacementInputPlugin<V, I>` adds a single [`Update`] system that:
///
/// 1. Advances the placement cooldown timer every frame via [`tick_placement`].
/// 2. On a **right mouse button** press, reads the item in the selected
///    [`crate::items::HotbarState`] slot of the
///    [`PlayerInventory`](crate::items::inventory::PlayerInventory) and the
///    voxel it places ([`crate::content::ItemRegistry::voxel_for`]).
/// 3. Raycasts from the active [`Camera3d`] up to
///    [`INTERACTION_REACH`](crate::world::INTERACTION_REACH) and calls [`try_place_voxel`] against the face it hits.
/// 4. Removes one item from that slot when the placement succeeds.
///
/// An empty slot, an item that places no voxel, a missing
/// [`crate::content::ItemRegistry`] or container, the cooldown, or a failed
/// placement place nothing and consume nothing. A game that wants another
/// rule (infinite placement, another button) calls [`try_place_voxel`] from
/// its own system instead.
///
/// The system runs in [`GameplayInputSystems`](crate::world::GameplayInputSystems),
/// which [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin) stops while a menu is
/// open.
///
/// # Prerequisites
///
/// [`PlacementPlugin`] must be added **before** this plugin so that the
/// required resources ([`PlacementState`], [`PlacementConfig`]) and message
/// channels ([`VoxelPlaced`]) are already registered.
///
/// [`crate::items::HotbarPlugin`] must also be added for hotbar slot selection,
/// and the placeable items registered with
/// [`ItemDefinition::places`](crate::content::ItemDefinition::places).
///
/// # Example
///
/// ```no_run
/// use bevy::prelude::*;
/// use voxel_framework::{VoxelPlugin, generator::{GeneratorPlugin, GeneratorResource}};
/// use voxel_framework::interaction::placement::PlacementInputPlugin;
/// use voxel_framework::voxel::DefaultTerrainVoxel;
/// use voxel_framework::content::{ItemContentPlugin, ItemRegistry};
/// use voxel_framework::items::DefaultItem;
///
/// fn register_items(mut items: ResMut<ItemRegistry<DefaultItem>>) {
///     // Dirt places a dirt voxel, and so on for the block items.
///     for definition in DefaultItem::item_definitions() {
///         items.insert_or_replace(definition);
///     }
/// }
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(VoxelPlugin::<DefaultTerrainVoxel>::new())
///     .add_plugins(ItemContentPlugin::<DefaultItem>::new())
///     .add_plugins(PlacementInputPlugin::<DefaultTerrainVoxel, DefaultItem>::new())
///     .add_systems(Startup, register_items)
///     .run();
/// ```
#[cfg(feature = "items")]
pub struct PlacementInputPlugin<V: VoxelType, I: crate::items::ItemType> {
    _m: std::marker::PhantomData<(V, I)>,
}

#[cfg(feature = "items")]
impl<V: VoxelType, I: crate::items::ItemType> PlacementInputPlugin<V, I> {
    /// Creates a new [`PlacementInputPlugin`] for voxel type `V` and item
    /// type `I`.
    pub fn new() -> Self {
        Self {
            _m: std::marker::PhantomData,
        }
    }
}

#[cfg(feature = "items")]
impl<V: VoxelType, I: crate::items::ItemType> Default for PlacementInputPlugin<V, I> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "items")]
impl<V: VoxelType, I: crate::items::ItemType> Plugin for PlacementInputPlugin<V, I> {
    fn build(&self, app: &mut App) {
        app.init_resource::<crate::world::InputBindings>();
        app.add_systems(
            Update,
            placement_input_system::<V, I>.in_set(crate::world::GameplayInputSystems),
        );
    }
}

/// System added by [`PlacementInputPlugin`].
///
/// Ticks the cooldown every frame, then, when
/// [`InputAction::Place`](crate::world::InputAction::Place) is pressed (right click
/// by default), places the held item in front of the
/// [`InteractionCamera`](crate::world::InteractionCamera) and consumes one of it.
/// Without exactly one interaction camera nothing is placed.
/// Added automatically — do not add this system manually when using
/// [`PlacementInputPlugin`].
#[cfg(feature = "items")]
pub fn placement_input_system<V: VoxelType, I: crate::items::ItemType>(
    input: crate::world::ActionInput,
    mut camera: crate::world::InteractionRay,
    manager: Res<ChunkManager>,
    mut chunks: Query<&mut crate::chunk::Chunk<V>>,
    mut state: ResMut<PlacementState>,
    config: Res<PlacementConfig>,
    hotbar: Res<crate::items::hotbar::HotbarState>,
    items: Option<Res<crate::content::ItemRegistry<I>>>,
    mut containers: Query<&mut crate::items::inventory::PlayerInventory<I>>,
    mut placed: MessageWriter<VoxelPlaced>,
    mut modified: MessageWriter<ChunkModified>,
    time: Res<Time>,
) {
    tick_placement(time.delta_secs(), &mut state, &config);

    if !input.just_pressed(crate::world::InputAction::Place) {
        return;
    }

    let Some(items) = items else {
        return;
    };
    let Ok(mut container) = containers.single_mut() else {
        return;
    };
    let slot_index = hotbar.selected();
    let Some(held) = container.hotbar_slot(slot_index) else {
        return;
    };
    let Some(voxel) = items.voxel_for::<V>(held.item) else {
        return;
    };

    let Some((origin, direction)) = camera.ray() else {
        return;
    };

    // `transmute_lens` gives a read-only view without a second conflicting query.
    let mut lens = chunks.transmute_lens::<&crate::chunk::Chunk<V>>();
    let Some(hit) = crate::world::raycast::raycast(
        origin,
        direction,
        crate::world::raycast::INTERACTION_REACH,
        &manager,
        &lens.query(),
    ) else {
        return;
    };

    // Place one step back along the face normal (adjacent air voxel).
    let place_world = hit.position + hit.face_normal;
    let place_chunk = crate::chunk::world_to_chunk_coord(place_world);
    let place_local = crate::chunk::world_to_local_coord(place_world);

    let face_normal = hit.face_normal.as_ivec3();

    let was_placed = try_place_voxel(
        place_chunk,
        place_local,
        voxel,
        face_normal,
        &mut state,
        &config,
        &manager,
        &mut chunks,
        &mut placed,
        &mut modified,
    );
    if was_placed {
        // One unit from the slot that was used, even when another slot holds
        // the same item.
        container.remove_from_hotbar_slot(slot_index, 1);
    }
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn default_config() -> PlacementConfig {
        PlacementConfig { cooldown: 0.25 }
    }

    // ── can_place ─────────────────────────────────────────────────────────────

    #[test]
    fn test_can_place_when_cooldown_expired() {
        let config = default_config();
        let state = PlacementState {
            cooldown_elapsed: 0.25,
        };
        assert!(state.can_place(&config));
    }

    #[test]
    fn test_cannot_place_when_on_cooldown() {
        let config = default_config();
        let state = PlacementState {
            cooldown_elapsed: 0.10,
        };
        assert!(!state.can_place(&config));
    }

    // ── tick_placement ────────────────────────────────────────────────────────

    #[test]
    fn test_tick_advances_cooldown() {
        let config = default_config();
        let mut state = PlacementState {
            cooldown_elapsed: 0.0,
        };
        tick_placement(0.10, &mut state, &config);
        assert!((state.cooldown_elapsed - 0.10).abs() < f32::EPSILON);
    }

    #[test]
    fn test_tick_clamps_to_cooldown_max() {
        let config = default_config();
        let mut state = PlacementState {
            cooldown_elapsed: 0.20,
        };
        // Adding 0.20 would give 0.40, but max is 0.25.
        tick_placement(0.20, &mut state, &config);
        assert_eq!(state.cooldown_elapsed, config.cooldown);
    }

    // ── try_place_voxel ───────────────────────────────────────────────────────

    use crate::chunk::CHUNK_SIZE;
    use crate::test_support::world_with_chunks;
    use crate::voxel::DefaultVoxel;
    use bevy::ecs::message::Messages;
    use bevy::ecs::system::SystemState;
    use bevy::ecs::world::World;

    fn placement_world(chunk: Chunk<DefaultVoxel>) -> World {
        let mut world = world_with_chunks([(IVec3::ZERO, chunk)]);
        world.init_resource::<Messages<VoxelPlaced>>();
        world.init_resource::<Messages<ChunkModified>>();
        world
    }

    fn ready_state() -> PlacementState {
        PlacementState {
            cooldown_elapsed: default_config().cooldown,
        }
    }

    fn place(
        world: &mut World,
        state: &mut PlacementState,
        chunk: IVec3,
        local: (usize, usize, usize),
        normal: IVec3,
    ) -> bool {
        let mut system_state: SystemState<(
            Res<ChunkManager>,
            Query<&mut Chunk<DefaultVoxel>>,
            MessageWriter<VoxelPlaced>,
            MessageWriter<ChunkModified>,
        )> = SystemState::new(world);
        let (manager, mut chunks, mut placed, mut modified) = system_state.get_mut(world);
        let ok = try_place_voxel(
            chunk,
            local,
            DefaultVoxel::Rock,
            normal,
            state,
            &default_config(),
            &manager,
            &mut chunks,
            &mut placed,
            &mut modified,
        );
        system_state.apply(world);
        ok
    }

    fn chunk_at_origin(world: &World) -> &Chunk<DefaultVoxel> {
        let entity = world
            .resource::<ChunkManager>()
            .get_entity(IVec3::ZERO)
            .unwrap();
        world.entity(entity).get::<Chunk<DefaultVoxel>>().unwrap()
    }

    fn modified_coords(world: &World) -> Vec<IVec3> {
        world
            .resource::<Messages<ChunkModified>>()
            .iter_current_update_messages()
            .map(|m| m.0)
            .collect()
    }

    #[test]
    fn places_voxel_records_face_state_and_emits_messages() {
        let mut world = placement_world(Chunk::new());
        let mut state = ready_state();

        assert!(place(
            &mut world,
            &mut state,
            IVec3::ZERO,
            (8, 8, 8),
            IVec3::Y
        ));

        let chunk = chunk_at_origin(&world);
        assert_eq!(chunk.get(8, 8, 8), DefaultVoxel::Rock);
        assert_eq!(
            chunk.get_state(8, 8, 8),
            crate::chunk::face_to_state(IVec3::Y)
        );
        assert_eq!(
            state.cooldown_elapsed, 0.0,
            "a placement restarts the cooldown"
        );

        let placed: Vec<_> = world
            .resource::<Messages<VoxelPlaced>>()
            .iter_current_update_messages()
            .cloned()
            .collect();
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].local, (8, 8, 8));
        assert_eq!(placed[0].world_pos, Vec3::splat(8.5));
        assert_eq!(placed[0].face_normal, IVec3::Y);
        // Interior voxel: only its own chunk needs remeshing.
        assert_eq!(modified_coords(&world), vec![IVec3::ZERO]);
    }

    #[test]
    fn every_face_normal_maps_to_a_distinct_state() {
        let normals = [
            IVec3::X,
            IVec3::NEG_X,
            IVec3::Y,
            IVec3::NEG_Y,
            IVec3::Z,
            IVec3::NEG_Z,
        ];
        let mut world = placement_world(Chunk::new());
        let mut states = Vec::new();
        for (i, normal) in normals.into_iter().enumerate() {
            let mut state = ready_state();
            assert!(place(
                &mut world,
                &mut state,
                IVec3::ZERO,
                (i, 0, 0),
                normal
            ));
            states.push(chunk_at_origin(&world).get_state(i, 0, 0));
        }
        states.sort_unstable();
        states.dedup();
        assert_eq!(states.len(), 6, "each face needs its own orientation state");
    }

    #[test]
    fn rejects_occupied_cell_without_side_effects() {
        let mut chunk = Chunk::new();
        chunk.set(1, 1, 1, DefaultVoxel::IronOre);
        let mut world = placement_world(chunk);
        let mut state = ready_state();

        assert!(!place(
            &mut world,
            &mut state,
            IVec3::ZERO,
            (1, 1, 1),
            IVec3::Y
        ));

        assert_eq!(chunk_at_origin(&world).get(1, 1, 1), DefaultVoxel::IronOre);
        assert_eq!(state.cooldown_elapsed, default_config().cooldown);
        assert!(modified_coords(&world).is_empty());
    }

    #[test]
    fn rejects_unloaded_chunk_and_active_cooldown() {
        let mut world = placement_world(Chunk::new());

        let mut state = ready_state();
        assert!(!place(
            &mut world,
            &mut state,
            IVec3::new(5, 0, 0),
            (0, 0, 0),
            IVec3::Y
        ));

        let mut cooling = PlacementState {
            cooldown_elapsed: 0.0,
        };
        assert!(!place(
            &mut world,
            &mut cooling,
            IVec3::ZERO,
            (0, 0, 0),
            IVec3::Y
        ));
        assert_eq!(chunk_at_origin(&world).get(0, 0, 0), DefaultVoxel::Air);
        assert!(modified_coords(&world).is_empty());
    }

    #[test]
    fn border_placement_marks_touching_neighbors_dirty() {
        let mut world = placement_world(Chunk::new());
        let max = CHUNK_SIZE - 1;

        // A corner voxel touches three neighbor chunks.
        let mut state = ready_state();
        assert!(place(
            &mut world,
            &mut state,
            IVec3::ZERO,
            (0, max, 0),
            IVec3::Y
        ));

        let mut coords = modified_coords(&world);
        coords.sort_by_key(|c| (c.x, c.y, c.z));
        assert_eq!(
            coords,
            vec![
                IVec3::new(-1, 0, 0),
                IVec3::new(0, 0, -1),
                IVec3::ZERO,
                IVec3::new(0, 1, 0),
            ]
        );
    }
}

#[cfg(all(test, feature = "items"))]
mod held_item_tests {
    use super::*;
    use crate::chunk::Chunk;
    use crate::content::{ItemDefinition, ItemRegistry};
    use crate::items::{DefaultItem, HotbarState};
    use crate::voxel::DefaultTerrainVoxel as V;

    /// A wall of stone at `z = 4` in front of a camera at `camera_z` looking
    /// down -Z, the right button pressed, the cooldown over, and a player
    /// inventory whose slot 0 (selected) holds `held`.
    fn app_holding(held: Option<(DefaultItem, u32)>, camera_z: f32) -> (App, Entity, Entity) {
        let mut items = ItemRegistry::<DefaultItem>::default();
        items
            .register(ItemDefinition::new("dirt", DefaultItem::Dirt).places(V::Dirt))
            .unwrap();
        items
            .register(ItemDefinition::new("coal", DefaultItem::Coal))
            .unwrap();
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<HotbarState>()
            .insert_resource(ChunkManager::new(32.0, 48.0))
            .insert_resource(items)
            .add_plugins(PlacementPlugin)
            .add_message::<ChunkModified>()
            .add_plugins(PlacementInputPlugin::<V, DefaultItem>::new());
        app.world_mut()
            .resource_mut::<PlacementState>()
            .cooldown_elapsed = 1.0;
        let mut chunk = Chunk::<V>::new();
        for x in 0..16 {
            for y in 0..16 {
                chunk.set(x, y, 4, V::Stone);
            }
        }
        let chunk = app.world_mut().spawn(chunk).id();
        app.world_mut()
            .resource_mut::<ChunkManager>()
            .register(IVec3::ZERO, chunk);
        app.world_mut().spawn((
            Camera3d::default(),
            crate::world::InteractionCamera,
            GlobalTransform::from_translation(Vec3::new(8.5, 8.5, camera_z)),
        ));
        let mut container = crate::items::PlayerInventory::<DefaultItem>::new();
        if let Some((item, count)) = held {
            container.add(item, count);
        }
        let container = app.world_mut().spawn(container).id();
        (app, chunk, container)
    }

    fn press_right(app: &mut App) {
        let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        buttons.release(MouseButton::Right);
        buttons.clear();
        buttons.press(MouseButton::Right);
        app.update();
    }

    fn placed(app: &App, chunk: Entity) -> V {
        app.world().get::<Chunk<V>>(chunk).unwrap().get(8, 8, 5)
    }

    fn held(app: &App, container: Entity) -> Option<(DefaultItem, u32)> {
        app.world()
            .get::<crate::items::PlayerInventory<DefaultItem>>(container)
            .unwrap()
            .hotbar_slot(0)
            .map(|slot| (slot.item, slot.count))
    }

    #[test]
    fn places_the_held_item_and_consumes_one() {
        let (mut app, chunk, container) = app_holding(Some((DefaultItem::Dirt, 3)), 9.0);
        press_right(&mut app);
        assert_eq!(placed(&app, chunk), V::Dirt);
        assert_eq!(held(&app, container), Some((DefaultItem::Dirt, 2)));
    }

    #[test]
    fn rebinding_place_changes_what_places() {
        use crate::world::{InputAction, InputBindings};
        let (mut app, chunk, container) = app_holding(Some((DefaultItem::Dirt, 3)), 9.0);
        app.world_mut()
            .resource_mut::<InputBindings>()
            .set(InputAction::Place, [KeyCode::KeyG]);
        press_right(&mut app);
        assert_eq!(placed(&app, chunk), V::Air);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyG);
        app.update();
        assert_eq!(placed(&app, chunk), V::Dirt);
        assert_eq!(held(&app, container), Some((DefaultItem::Dirt, 2)));
    }

    #[test]
    fn placement_needs_the_interaction_camera() {
        let (mut app, chunk, _) = app_holding(Some((DefaultItem::Dirt, 3)), 9.0);
        let mut cameras = app
            .world_mut()
            .query_filtered::<Entity, With<crate::world::InteractionCamera>>();
        let camera = cameras.single(app.world()).unwrap();
        app.world_mut()
            .entity_mut(camera)
            .remove::<crate::world::InteractionCamera>();
        press_right(&mut app);
        assert_eq!(placed(&app, chunk), V::Air);
    }

    #[test]
    fn the_last_unit_empties_the_slot() {
        let (mut app, chunk, container) = app_holding(Some((DefaultItem::Dirt, 1)), 9.0);
        press_right(&mut app);
        assert_eq!(placed(&app, chunk), V::Dirt);
        assert_eq!(held(&app, container), None);
    }

    #[test]
    fn an_empty_slot_or_a_plain_item_places_nothing() {
        for held_item in [None, Some((DefaultItem::Coal, 2))] {
            let (mut app, chunk, container) = app_holding(held_item, 9.0);
            press_right(&mut app);
            assert_eq!(placed(&app, chunk), V::Air, "{held_item:?}");
            assert_eq!(held(&app, container), held_item);
        }
    }

    #[test]
    fn without_an_item_registry_nothing_is_placed() {
        let (mut app, chunk, container) = app_holding(Some((DefaultItem::Dirt, 3)), 9.0);
        app.world_mut()
            .remove_resource::<ItemRegistry<DefaultItem>>();
        press_right(&mut app);
        assert_eq!(placed(&app, chunk), V::Air);
        assert_eq!(held(&app, container), Some((DefaultItem::Dirt, 3)));
    }

    #[test]
    fn nothing_is_placed_or_consumed_during_the_cooldown() {
        let (mut app, chunk, container) = app_holding(Some((DefaultItem::Dirt, 3)), 9.0);
        app.world_mut()
            .resource_mut::<PlacementState>()
            .cooldown_elapsed = 0.0;
        press_right(&mut app);
        assert_eq!(placed(&app, chunk), V::Air);
        assert_eq!(held(&app, container), Some((DefaultItem::Dirt, 3)));
    }

    #[test]
    fn a_wall_beyond_the_reach_gets_nothing() {
        // The wall face is at z = 5; the camera is 8 away, beyond the
        // interaction reach of 6.
        let (mut app, chunk, container) = app_holding(Some((DefaultItem::Dirt, 3)), 13.0);
        press_right(&mut app);
        assert_eq!(placed(&app, chunk), V::Air);
        assert_eq!(held(&app, container), Some((DefaultItem::Dirt, 3)));
    }
}
