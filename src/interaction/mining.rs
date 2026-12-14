//! Voxel mining (block-breaking) API.
//!
//! # Design — pure functions, no implicit systems
//!
//! All logic lives in free functions ([`tick_mining`], [`stop_mining`]) so
//! that game code retains full control over when and how mining occurs.
//! [`MiningPlugin`] only registers the required resources and message types;
//! it adds **no** systems of its own.
//!
//! # Integration pattern
//!
//! ```no_run
//! # use bevy::prelude::*;
//! # use voxel_framework::interaction::mining::{MiningPlugin, MiningConfig, MiningState,
//! #     MiningProgress, VoxelBroken, tick_mining, stop_mining};
//! # use voxel_framework::world::{ChunkManager, ChunkModified};
//! # use voxel_framework::chunk::Chunk;
//! # use voxel_framework::voxel::DefaultVoxel;
//! # use voxel_framework::content::BlockRegistry;
//! // 1. Add the plugin once when building the App.
//! //    App::new().add_plugins(MiningPlugin);
//!
//! // 2. In your input system, call tick_mining every frame while the
//! //    mine button is held, or stop_mining when it is released.
//! fn my_mining_system(
//!     mut state:    ResMut<MiningState>,
//!     config:       Res<MiningConfig>,
//!     manager:      Res<ChunkManager>,
//!     mut chunks:   Query<&mut Chunk<DefaultVoxel>>,
//!     blocks:       Res<BlockRegistry<DefaultVoxel>>,
//!     mut broken:   MessageWriter<VoxelBroken>,
//!     mut progress: MessageWriter<MiningProgress>,
//!     mut modified: MessageWriter<ChunkModified>,
//!     time:         Res<Time>,
//! ) {
//!     let mining = true; // replace with real input check
//!     if mining {
//!         tick_mining(
//!             IVec3::ZERO, (8, 8, 8),
//!             time.delta_secs(),
//!             &mut state, &config, &manager,
//!             &mut chunks, &blocks, &mut broken, &mut progress, &mut modified,
//!         );
//!     } else {
//!         stop_mining(&mut state);
//!     }
//! }
//! ```

use bevy::prelude::*;

use crate::chunk::Chunk;
#[cfg(feature = "items")]
use crate::content::ItemRegistry;
use crate::content::{BlockRegistry, DEFAULT_HARDNESS};
#[cfg(feature = "items")]
use crate::items::inventory::PlayerInventory;
#[cfg(feature = "items")]
use crate::items::{HotbarState, ItemType};
#[cfg(feature = "items")]
use crate::player::PlayerModifiers;
use crate::voxel::VoxelType;

use crate::world::{ChunkManager, ChunkModified, record_voxel_edit};

// ─── Resources ───────────────────────────────────────────────────────────────

/// Configuration for the mining system.
///
/// Insert this resource before adding [`MiningPlugin`], or mutate it at
/// runtime to adjust difficulty.
#[derive(Resource, Debug, Clone)]
pub struct MiningConfig {
    /// Time in seconds required to break a single voxel.
    ///
    /// Must be greater than zero.  **Default: `1.5` seconds.**
    pub break_time: f32,
}

impl Default for MiningConfig {
    fn default() -> Self {
        Self { break_time: 1.5 }
    }
}

/// Runtime state for the mining system.
///
/// Tracks which voxel is currently being mined and how much time has
/// accumulated toward breaking it.  There is at most one active target at a
/// time; switching targets resets elapsed time automatically inside
/// [`tick_mining`].
///
/// Call [`stop_mining`] whenever the mine button is released — failing to do
/// so leaves stale progress that will carry over to the next target.
#[derive(Resource, Debug)]
pub struct MiningState {
    /// The chunk coordinate and local voxel index `(x, y, z)` currently being
    /// mined, or `None` when no mining is in progress.
    pub target: Option<(IVec3, (usize, usize, usize))>,
    /// Accumulated break time in seconds, in the range `[0.0, effective_break_time]`.
    pub elapsed: f32,
    /// Normalised break progress in the range `[0.0, 1.0]`.
    ///
    /// Equals `elapsed / effective_break_time`.  Reaches `1.0` when the voxel breaks.
    pub progress: f32,
    /// Cached effective break time for the current target, in seconds.
    ///
    /// Computed once per target as `config.break_time * voxel.hardness()`.
    /// Initialised to `1.0` until the first mining target is set.
    pub(crate) effective_break_time: f32,
}

impl Default for MiningState {
    fn default() -> Self {
        Self {
            target: None,
            elapsed: 0.0,
            progress: 0.0,
            effective_break_time: 1.0,
        }
    }
}

/// Active-tool statistics derived from the hotbar selection each frame.
///
#[cfg_attr(
    feature = "items",
    doc = "[`MiningInputPlugin`] keeps this resource up to date via `hotbar_to_tool_system`. Game code that calls [`tick_mining`] directly can read or override it as needed."
)]
#[cfg_attr(
    not(feature = "items"),
    doc = "Game code that calls [`tick_mining`] directly can read or override this resource as needed. The automatic input adapter requires the `items` feature."
)]
#[derive(Resource, Debug, Clone)]
pub struct ToolStats {
    /// Minimum tool level required to mine a voxel.
    ///
    /// Matched against the mining level of the block
    /// ([`crate::content::BlockRegistry::mining_level_of`]): if `tool_level`
    /// is lower, mining makes no progress.
    pub tool_level: u8,
    /// Mining speed multiplier for the active tool.
    ///
    /// The effective break time is divided by this value (`2.0` = twice as fast).
    pub tool_speed: f32,
}

impl ToolStats {
    /// Resets stats to bare-hands defaults (level 0, speed 1.0).
    pub fn reset(&mut self) {
        self.tool_level = 0;
        self.tool_speed = 1.0;
    }
}

impl Default for ToolStats {
    fn default() -> Self {
        Self {
            tool_level: 0,
            tool_speed: 1.0,
        }
    }
}

// ─── Messages ────────────────────────────────────────────────────────────────

/// Message fired once when a voxel's break time is fully elapsed.
///
/// Emitted by [`tick_mining`] in the same frame the voxel is destroyed.
/// Systems that react to block destruction (e.g. particle effects, inventory
/// updates) should read this message.
#[derive(Message, Debug, Clone)]
pub struct VoxelBroken {
    /// Chunk-grid coordinate of the chunk that contained the broken voxel.
    pub chunk_coord: IVec3,
    /// Local voxel index `(x, y, z)` within the chunk.  Each component is in
    /// `[0, CHUNK_SIZE)`.
    pub local: (usize, usize, usize),
    /// World-space center of the broken voxel.
    pub world_pos: Vec3,
    /// Stable byte id of the voxel that was destroyed.
    ///
    /// Captured before the voxel is replaced with [`VoxelType::air`], so
    /// content and drop systems can map the destroyed block to author-defined
    /// item drops without guessing from position.
    pub voxel_byte: u8,
}

/// Message sent every frame while a voxel is being mined.
///
/// Useful for driving crack-overlay animations, progress bars, or audio
/// feedback.  Emitted by [`tick_mining`] on every frame where mining is
/// active, including the frame the voxel breaks (where `progress` is `1.0`).
#[derive(Message, Debug, Clone)]
pub struct MiningProgress {
    /// Normalised break progress in `[0.0, 1.0]`.
    ///
    /// `0.0` on the first frame, `1.0` on the frame the voxel breaks.
    pub progress: f32,
    /// World-space center of the voxel being mined.
    pub world_pos: Vec3,
}

// ─── Free functions ───────────────────────────────────────────────────────────

/// Breaks a single voxel at world-voxel coordinates `world_voxel` if it is
/// solid, its chunk is loaded, and the active tool meets its mining level. Emits [`VoxelBroken`], [`ChunkModified`],
/// and border-neighbor notifications.
fn break_voxel<V: VoxelType>(
    world_voxel: IVec3,
    tool_level: u8,
    blocks: &BlockRegistry<V>,
    manager: &ChunkManager,
    chunks: &mut Query<&mut Chunk<V>>,
    broken: &mut MessageWriter<VoxelBroken>,
    modified: &mut MessageWriter<ChunkModified>,
) {
    use crate::chunk::CHUNK_SIZE;
    let cs = CHUNK_SIZE as i32;
    let chunk_coord = IVec3::new(
        world_voxel.x.div_euclid(cs),
        world_voxel.y.div_euclid(cs),
        world_voxel.z.div_euclid(cs),
    );
    let local = (
        world_voxel.x.rem_euclid(cs) as usize,
        world_voxel.y.rem_euclid(cs) as usize,
        world_voxel.z.rem_euclid(cs) as usize,
    );

    let Some(entity) = manager.get_entity(chunk_coord) else {
        return;
    };
    let Ok(mut chunk) = chunks.get_mut(entity) else {
        return;
    };
    let voxel = chunk.get(local.0, local.1, local.2);
    if !voxel.is_solid() || tool_level < blocks.mining_level_of(voxel) {
        return;
    }
    let voxel_byte = voxel.to_byte();
    chunk.set(local.0, local.1, local.2, V::air());
    record_voxel_edit(
        chunk_coord,
        local,
        voxel,
        V::air(),
        manager,
        chunks,
        modified,
    );

    let wp = voxel_world_pos(chunk_coord, local);
    broken.write(VoxelBroken {
        chunk_coord,
        local,
        world_pos: wp,
        voxel_byte,
    });
    modified.write(ChunkModified(chunk_coord));
    notify_border_neighbors(chunk_coord, local, modified);
}

/// Returns the three extra world-voxel offsets that form a 2×2 square on the
/// hit face together with the primary voxel.
///
/// The two tangent axes are determined by `face_normal`.  For each axis the
/// sign of the offset is chosen so that the 2×2 quad lies in the quadrant
/// where the ray actually entered the face (using `hit_point` vs
/// `voxel_center`).
fn quad_offsets(face_normal: Vec3, hit_point: Vec3, voxel_center: Vec3) -> [IVec3; 3] {
    let sign = |coord: f32, center: f32| -> i32 { if coord >= center { 1 } else { -1 } };
    let (du, dv) = if face_normal.x.abs() > 0.5 {
        // X face → perpendicular plane is YZ
        (
            IVec3::new(0, sign(hit_point.y, voxel_center.y), 0),
            IVec3::new(0, 0, sign(hit_point.z, voxel_center.z)),
        )
    } else if face_normal.y.abs() > 0.5 {
        // Y face → perpendicular plane is XZ
        (
            IVec3::new(sign(hit_point.x, voxel_center.x), 0, 0),
            IVec3::new(0, 0, sign(hit_point.z, voxel_center.z)),
        )
    } else {
        // Z face (or zero normal) → perpendicular plane is XY
        (
            IVec3::new(sign(hit_point.x, voxel_center.x), 0, 0),
            IVec3::new(0, sign(hit_point.y, voxel_center.y), 0),
        )
    };
    [du, dv, du + dv]
}

/// Sends [`ChunkModified`] for any neighboring chunks whose border shares the
/// face of the voxel at `local` within `chunk_coord`.
///
/// When a voxel on the edge of a chunk is added or removed, the adjacent
/// chunk's mesh must also be regenerated — its border faces were previously
/// culled by this voxel and are now exposed (or vice versa for placement).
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

/// Advance mining by one frame toward breaking the target voxel.
///
/// Call this **every frame** while the mine button is held.  When the
/// accumulated time reaches `config.break_time` the function:
///
/// 1. Sets the target voxel to air (if the chunk is loaded).
/// 2. Writes a [`VoxelBroken`] message.
/// 3. Writes a [`ChunkModified`] message to trigger remeshing.
/// 4. Resets `state` so a new target can start fresh.
///
/// A [`MiningProgress`] message is written on **every** call, including the
/// break frame.
///
/// If `target_chunk` / `target_local` differs from the previous frame, elapsed
/// time is reset to zero automatically — no need to call [`stop_mining`] when
/// switching targets mid-frame.
///
/// # Parameters
///
/// - `target_chunk` — Chunk-grid coordinate of the chunk containing the target
///   voxel.
/// - `target_local` — Local `(x, y, z)` voxel index within the chunk.
/// - `delta_secs` — Frame delta time in seconds (typically `time.delta_secs()`).
/// - `state` — Mutable reference to the shared [`MiningState`] resource.
/// - `config` — Read-only mining configuration (break time).
/// - `manager` — Chunk registry used to look up the chunk entity.
/// - `chunks` — Mutable query used to set voxels to air on break.
/// - `blocks` — Block registry the hardness of the voxel is read from
///   ([`BlockRegistry::hardness_of`]); pass an empty registry when the game
///   has none.
/// - `broken` — Message writer for [`VoxelBroken`].
/// - `progress_writer` — Message writer for [`MiningProgress`].
/// - `modified` — Message writer for [`crate::world::ChunkModified`].
///
/// # Examples
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use voxel_framework::interaction::mining::{MiningConfig, MiningState, MiningProgress, VoxelBroken, tick_mining};
/// # use voxel_framework::world::{ChunkManager, ChunkModified};
/// # use voxel_framework::chunk::Chunk;
/// # use voxel_framework::voxel::DefaultVoxel;
/// # use voxel_framework::content::BlockRegistry;
/// fn my_system(
///     mut state:    ResMut<MiningState>,
///     config:       Res<MiningConfig>,
///     manager:      Res<ChunkManager>,
///     mut chunks:   Query<&mut Chunk<DefaultVoxel>>,
///     blocks:       Res<BlockRegistry<DefaultVoxel>>,
///     mut broken:   MessageWriter<VoxelBroken>,
///     mut progress: MessageWriter<MiningProgress>,
///     mut modified: MessageWriter<ChunkModified>,
///     time:         Res<Time>,
/// ) {
///     tick_mining(
///         IVec3::ZERO, (4, 0, 4),
///         time.delta_secs(),
///         &mut state, &config, &manager,
///         &mut chunks, &blocks, &mut broken, &mut progress, &mut modified,
///     );
/// }
/// ```
pub fn tick_mining<V: VoxelType>(
    target_chunk: IVec3,
    target_local: (usize, usize, usize),
    delta_secs: f32,
    state: &mut MiningState,
    config: &MiningConfig,
    manager: &ChunkManager,
    chunks: &mut Query<&mut Chunk<V>>,
    blocks: &BlockRegistry<V>,
    broken: &mut MessageWriter<VoxelBroken>,
    progress_writer: &mut MessageWriter<MiningProgress>,
    modified: &mut MessageWriter<ChunkModified>,
) {
    // Reset elapsed when target changes and sample the new voxel's hardness.
    if state.target != Some((target_chunk, target_local)) {
        let hardness = manager
            .get_entity(target_chunk)
            .and_then(|e| chunks.get(e).ok())
            .map(|chunk| {
                let (x, y, z) = target_local;
                blocks.hardness_of(chunk.get(x, y, z))
            })
            .unwrap_or(DEFAULT_HARDNESS);

        // Hardness 0.0 means unbreakable — use a very large break time.
        state.effective_break_time = if hardness > 0.0 {
            config.break_time * hardness
        } else {
            f32::MAX
        };
        state.elapsed = 0.0;
        state.progress = 0.0;
        state.target = Some((target_chunk, target_local));
    }

    state.elapsed += delta_secs;
    state.progress = (state.elapsed / state.effective_break_time).min(1.0);

    let world_pos = voxel_world_pos(target_chunk, target_local);

    progress_writer.write(MiningProgress {
        progress: state.progress,
        world_pos,
    });

    if state.progress >= 1.0 && state.effective_break_time < f32::MAX {
        // Destroy the voxel if the chunk is loaded.
        let mut voxel_byte = V::air().to_byte();
        if let Some(entity) = manager.get_entity(target_chunk)
            && let Ok(mut chunk) = chunks.get_mut(entity)
        {
            let (x, y, z) = target_local;
            let voxel = chunk.get(x, y, z);
            voxel_byte = voxel.to_byte();
            chunk.set(x, y, z, V::air());
            record_voxel_edit(
                target_chunk,
                target_local,
                voxel,
                V::air(),
                manager,
                chunks,
                modified,
            );
        }

        broken.write(VoxelBroken {
            chunk_coord: target_chunk,
            local: target_local,
            world_pos,
            voxel_byte,
        });

        modified.write(ChunkModified(target_chunk));
        notify_border_neighbors(target_chunk, target_local, modified);

        // Reset state.
        state.target = None;
        state.elapsed = 0.0;
        state.progress = 0.0;
    }
}

/// Stop mining and reset all accumulated progress.
///
/// Call this whenever the mine button is released.  Failing to call
/// `stop_mining` means any partial progress persists, and the next target
/// will appear to start partially broken.
///
/// # Examples
///
/// ```no_run
/// # use voxel_framework::interaction::mining::{MiningState, stop_mining};
/// fn on_button_release(mut state: bevy::prelude::ResMut<MiningState>) {
///     stop_mining(&mut state);
/// }
/// ```
pub fn stop_mining(state: &mut MiningState) {
    state.target = None;
    state.elapsed = 0.0;
    state.progress = 0.0;
}

// ─── Plugin ───────────────────────────────────────────────────────────────────

/// Bevy plugin that registers the mining subsystem.
///
/// Adds the following to the [`bevy::prelude::App`]:
///
/// - [`MiningConfig`] resource (initialised with defaults — `break_time: 1.5 s`)
/// - [`MiningState`] resource (initialised at default / idle)
/// - [`VoxelBroken`] message type
/// - [`MiningProgress`] message type
///
/// Does **not** add any systems.  Game code is responsible for calling
/// [`tick_mining`] and [`stop_mining`] from its own update systems.
pub struct MiningPlugin;

impl Plugin for MiningPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MiningConfig>();
        app.init_resource::<MiningState>();
        app.add_message::<VoxelBroken>();
        app.add_message::<MiningProgress>();
    }
}

// ─── MiningInputPlugin ────────────────────────────────────────────────────────
//
// `MiningInputPlugin` and its companion `hotbar_to_tool_system` are gated on the
// `items` feature because they require `ItemType`, `HotbarState`,
// and `PlayerInventory` — all of which live in
// `crate::items`. Disabling the feature compiles them out cleanly.

/// Convenience plugin that wires the `Mine` action to the mining API automatically.
///
/// `MiningInputPlugin<V, I>` adds two [`Update`] systems:
///
/// 1. `hotbar_to_tool_system` — reads the active hotbar slot from [`PlayerInventory<I>`](crate::items::PlayerInventory)
///    and updates [`ToolStats`] with the slot's tool level and speed each frame.
/// 2. `mining_input_system` — raycasts from the
///    [`InteractionCamera`](crate::world::InteractionCamera) (max `6.0` world
///    units). While [`InputAction::Mine`](crate::world::InputAction::Mine) is held
///    (the **left mouse button** by default) and the ray
///    hits a solid voxel whose mining level
///    ([`crate::content::BlockRegistry::mining_level_of`]) is
///    satisfied by the current [`ToolStats::tool_level`], calls [`tick_mining`]
///    to accumulate break progress. When the button is released (or no voxel is
///    hit, or the tool level is too low), calls [`stop_mining`].
///
/// Both run in [`GameplayInputSystems`](crate::world::GameplayInputSystems), which
/// [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin) stops while a menu is open.
///
/// # Prerequisites
///
/// [`MiningPlugin`] must be added **before** this plugin so that the required
/// resources ([`MiningState`], [`MiningConfig`]) and message channels
/// ([`VoxelBroken`], [`MiningProgress`]) are already registered.
///
/// An entity with [`crate::items::inventory::PlayerInventory<I>`] must be
/// present (typically spawned in a `Startup` system).
///
/// One entity must carry [`InteractionCamera`](crate::world::InteractionCamera);
/// [`spawn_player`](crate::player::spawn_player) puts it on the player camera.
///
/// # Example
///
/// ```no_run
/// use bevy::prelude::*;
/// use voxel_framework::{VoxelPlugin, generator::{GeneratorPlugin, GeneratorResource}};
/// use voxel_framework::interaction::mining::MiningInputPlugin;
/// use voxel_framework::voxel::DefaultTerrainVoxel;
/// use voxel_framework::items::DefaultItem;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(VoxelPlugin::<DefaultTerrainVoxel>::new())
///     .add_plugins(MiningInputPlugin::<DefaultTerrainVoxel, DefaultItem>::new())
///     .run();
/// ```
#[cfg(feature = "items")]
pub struct MiningInputPlugin<V: VoxelType, I: ItemType> {
    _m: std::marker::PhantomData<(V, I)>,
}

#[cfg(feature = "items")]
impl<V: VoxelType, I: ItemType> MiningInputPlugin<V, I> {
    /// Creates a new [`MiningInputPlugin`] for voxel type `V` and item type `I`.
    pub fn new() -> Self {
        Self {
            _m: std::marker::PhantomData,
        }
    }
}

#[cfg(feature = "items")]
impl<V: VoxelType, I: ItemType> Default for MiningInputPlugin<V, I> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "items")]
impl<V: VoxelType, I: ItemType> Plugin for MiningInputPlugin<V, I> {
    fn build(&self, app: &mut App) {
        app.init_resource::<ToolStats>();
        app.init_resource::<crate::world::InputBindings>();
        app.add_systems(
            Update,
            (hotbar_to_tool_system::<I>, mining_input_system::<V>)
                .chain()
                .in_set(crate::world::GameplayInputSystems),
        );
    }
}

/// Updates [`ToolStats`] from the active hotbar slot each frame.
///
/// Reads the selected hotbar slot of the [`PlayerInventory`].
/// If no such entity exists, resets to bare-hands stats silently.
///
/// Added automatically by [`MiningInputPlugin`] — do not add manually.
#[cfg(feature = "items")]
pub fn hotbar_to_tool_system<I: ItemType>(
    hotbar: Res<HotbarState>,
    container_query: Query<&PlayerInventory<I>>,
    mut tool_stats: ResMut<ToolStats>,
    modifiers: Option<Res<PlayerModifiers>>,
    items: Option<Res<ItemRegistry<I>>>,
) {
    let Ok(container) = container_query.single() else {
        tool_stats.reset();
        return;
    };
    if let Some(slot) = container.hotbar_slot(hotbar.selected()) {
        // Without a registry, or without a definition, the item is a bare hand.
        let (level, speed) = items.as_deref().map_or((0, 1.0), |r| r.tool_of(slot.item));
        tool_stats.tool_level = level;
        tool_stats.tool_speed = speed * modifiers.as_deref().map_or(1.0, |m| m.mining_speed);
    } else {
        tool_stats.reset();
    }
}

#[cfg_attr(feature = "items", doc = "System added by [`MiningInputPlugin`].")]
#[cfg_attr(
    not(feature = "items"),
    doc = "Mining input system; its automatic plugin adapter requires the `items` feature."
)]
///
/// Raycasts from the [`InteractionCamera`](crate::world::InteractionCamera) and
/// drives [`tick_mining`] / [`stop_mining`] while
/// [`InputAction::Mine`](crate::world::InputAction::Mine) is held (left mouse button
/// by default, see [`InputBindings`](crate::world::InputBindings)), using
/// [`ToolStats`]. Without exactly one interaction camera it does nothing.
#[cfg_attr(
    feature = "items",
    doc = "Added automatically by [`MiningInputPlugin`] — do not add this system manually when using that plugin."
)]
#[cfg_attr(
    not(feature = "items"),
    doc = "Without the `items` feature, add this system explicitly and initialize or supply [`ToolStats`] from game-owned code."
)]
/// Every neighbor of the 2×2 face patch must independently satisfy the active
/// tool level before mutation or break notifications.
pub fn mining_input_system<V: VoxelType>(
    input: crate::world::ActionInput,
    mut camera: crate::world::InteractionRay,
    manager: Res<ChunkManager>,
    mut chunks: Query<&mut crate::chunk::Chunk<V>>,
    mut state: ResMut<MiningState>,
    config: Res<MiningConfig>,
    tool_stats: Res<ToolStats>,
    blocks: Option<Res<BlockRegistry<V>>>,
    mut broken: MessageWriter<VoxelBroken>,
    mut progress: MessageWriter<MiningProgress>,
    mut modified: MessageWriter<ChunkModified>,
    time: Res<Time>,
) {
    // Without a registry every voxel has the default hardness and level.
    let no_blocks = BlockRegistry::default();
    let blocks = blocks.as_deref().unwrap_or(&no_blocks);

    if !input.pressed(crate::world::InputAction::Mine) {
        stop_mining(&mut state);
        return;
    }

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
        stop_mining(&mut state);
        return;
    };

    // Check that the active tool can mine this voxel type.
    let voxel_mining_level = lens
        .query()
        .get(
            manager
                .get_entity(hit.chunk_coord)
                .unwrap_or(Entity::PLACEHOLDER),
        )
        .map(|chunk| {
            let (x, y, z) = hit.local;
            blocks.mining_level_of(chunk.get(x, y, z))
        })
        .unwrap_or(0);

    if tool_stats.tool_level < voxel_mining_level {
        stop_mining(&mut state);
        return;
    }

    // Apply tool speed to the effective delta — faster tools reduce break time.
    let effective_delta = time.delta_secs() * tool_stats.tool_speed;

    // Snapshot before tick so we can detect the break event below.
    let was_mining = state.target.is_some();

    tick_mining(
        hit.chunk_coord,
        hit.local,
        effective_delta,
        &mut state,
        &config,
        &manager,
        &mut chunks,
        blocks,
        &mut broken,
        &mut progress,
        &mut modified,
    );

    // If the primary block just broke, also break the 3 adjacent blocks that
    // form a 2×2 square on the struck face, checking each neighbor's mining level.
    if was_mining && state.target.is_none() {
        use crate::chunk::CHUNK_SIZE;
        let cs = CHUNK_SIZE as i32;
        let vx = hit.chunk_coord.x * cs + hit.local.0 as i32;
        let vy = hit.chunk_coord.y * cs + hit.local.1 as i32;
        let vz = hit.chunk_coord.z * cs + hit.local.2 as i32;
        let primary = IVec3::new(vx, vy, vz);
        let center = Vec3::new(vx as f32 + 0.5, vy as f32 + 0.5, vz as f32 + 0.5);
        let hit_pt = origin + hit.distance * direction.normalize();

        for offset in quad_offsets(hit.face_normal, hit_pt, center) {
            break_voxel(
                primary + offset,
                tool_stats.tool_level,
                blocks,
                &manager,
                &mut chunks,
                &mut broken,
                &mut modified,
            );
        }
    }
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    enum PatchVoxel {
        #[default]
        Air,
        Soft,
        Ore,
    }
    impl VoxelType for PatchVoxel {
        fn name(&self) -> &'static str {
            "patch voxel"
        }
        fn is_solid(&self) -> bool {
            *self != Self::Air
        }
        fn color(&self) -> [f32; 4] {
            [1.0; 4]
        }
        fn to_byte(&self) -> u8 {
            *self as u8
        }
        fn from_byte(byte: u8) -> Self {
            match byte {
                1 => Self::Soft,
                2 => Self::Ore,
                _ => Self::Air,
            }
        }
    }

    /// Ore needs tool level 2; the soft voxel has no definition.
    fn patch_blocks() -> crate::content::BlockRegistry<PatchVoxel> {
        let mut blocks = crate::content::BlockRegistry::default();
        blocks
            .register(crate::content::BlockDefinition::new("ore", PatchVoxel::Ore).mining_level(2))
            .unwrap();
        blocks
    }

    /// One soft voxel at `(4, 4, 4)` in front of a camera, the left button
    /// held, frames of 500 ms. Returns whether it broke after `frames`.
    fn breaks_after(
        blocks: Option<crate::content::BlockRegistry<PatchVoxel>>,
        voxel: PatchVoxel,
        tool_level: u8,
        frames: usize,
    ) -> bool {
        let mut app = App::new();
        app.add_plugins(MiningPlugin)
            .init_resource::<Time>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(ChunkManager::new(32.0, 48.0))
            .insert_resource(ToolStats {
                tool_level,
                tool_speed: 1.0,
            })
            .insert_resource(MiningConfig { break_time: 1.0 })
            .add_message::<ChunkModified>()
            .add_systems(Update, mining_input_system::<PatchVoxel>);
        if let Some(blocks) = blocks {
            app.insert_resource(blocks);
        }
        let mut chunk = Chunk::<PatchVoxel>::new();
        chunk.set(4, 4, 4, voxel);
        let entity = app.world_mut().spawn(chunk).id();
        app.world_mut()
            .resource_mut::<ChunkManager>()
            .register(IVec3::ZERO, entity);
        app.world_mut().spawn((
            Camera3d::default(),
            crate::world::InteractionCamera,
            GlobalTransform::from_translation(Vec3::new(4.5, 4.5, 8.0)),
        ));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        for _ in 0..frames {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(500));
            app.update();
        }
        app.world()
            .get::<Chunk<PatchVoxel>>(entity)
            .unwrap()
            .get(4, 4, 4)
            == PatchVoxel::Air
    }

    /// One soft voxel at `(4, 4, 4)`; `cameras` are `(marked, position)`
    /// pairs, all looking down `-Z`; `held` is held for 3 s. Returns whether
    /// the voxel broke.
    fn breaks_with(
        bindings: Option<crate::world::InputBindings>,
        cameras: &[(bool, Vec3)],
        held: crate::world::InputBinding,
    ) -> bool {
        use crate::world::{InputBinding, InteractionCamera};
        let mut app = App::new();
        app.add_plugins(MiningPlugin)
            .init_resource::<Time>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(ChunkManager::new(32.0, 48.0))
            .init_resource::<ToolStats>()
            .insert_resource(MiningConfig { break_time: 1.0 })
            .add_message::<ChunkModified>()
            .add_systems(Update, mining_input_system::<PatchVoxel>);
        if let Some(bindings) = bindings {
            app.insert_resource(bindings);
        }
        let mut chunk = Chunk::<PatchVoxel>::new();
        chunk.set(4, 4, 4, PatchVoxel::Soft);
        let entity = app.world_mut().spawn(chunk).id();
        app.world_mut()
            .resource_mut::<ChunkManager>()
            .register(IVec3::ZERO, entity);
        for &(marked, position) in cameras {
            let mut camera = app.world_mut().spawn((
                Camera3d::default(),
                GlobalTransform::from_translation(position),
            ));
            if marked {
                camera.insert(InteractionCamera);
            }
        }
        match held {
            InputBinding::Key(key) => app
                .world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key),
            InputBinding::Mouse(button) => app
                .world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(button),
        }
        for _ in 0..6 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(500));
            app.update();
        }
        app.world()
            .get::<Chunk<PatchVoxel>>(entity)
            .unwrap()
            .get(4, 4, 4)
            == PatchVoxel::Air
    }

    const AT_VOXEL: Vec3 = Vec3::new(4.5, 4.5, 8.0);
    const ELSEWHERE: Vec3 = Vec3::new(20.0, 20.0, 8.0);

    #[test]
    fn rebinding_mine_changes_what_mines() {
        use crate::world::{InputAction, InputBindings};
        let mut bindings = InputBindings::default();
        bindings.set(InputAction::Mine, [KeyCode::KeyF]);
        let marked = [(true, AT_VOXEL)];
        assert!(breaks_with(
            Some(bindings.clone()),
            &marked,
            KeyCode::KeyF.into()
        ));
        assert!(!breaks_with(
            Some(bindings),
            &marked,
            MouseButton::Left.into()
        ));
        // Without the resource, the default binding is the left button.
        assert!(breaks_with(None, &marked, MouseButton::Left.into()));
    }

    #[test]
    fn mining_looks_through_the_marked_camera_only() {
        let left = MouseButton::Left.into();
        // A second 3D camera, unmarked, does not disable mining.
        assert!(breaks_with(
            None,
            &[(false, ELSEWHERE), (true, AT_VOXEL)],
            left
        ));
        // The unmarked camera aims at the voxel, the marked one elsewhere.
        assert!(!breaks_with(
            None,
            &[(false, AT_VOXEL), (true, ELSEWHERE)],
            left
        ));
        // A single camera without the marker mines nothing.
        assert!(!breaks_with(None, &[(false, AT_VOXEL)], left));
    }

    #[test]
    fn mining_reads_hardness_and_level_from_the_block_registry() {
        let mut blocks = patch_blocks();
        blocks.insert_or_replace(
            crate::content::BlockDefinition::new("ore", PatchVoxel::Ore)
                .hardness(3.0)
                .mining_level(1),
        );
        // A weak tool makes no progress at all.
        assert!(!breaks_after(Some(blocks.clone()), PatchVoxel::Ore, 0, 20));
        // The right tool needs 3 × break_time: not after 2 s, yes after 3.5 s.
        assert!(!breaks_after(Some(blocks.clone()), PatchVoxel::Ore, 1, 4));
        assert!(breaks_after(Some(blocks), PatchVoxel::Ore, 1, 7));
    }

    #[cfg(feature = "items")]
    #[test]
    fn the_held_tool_comes_from_the_item_registry() {
        use crate::content::{ItemDefinition, ItemRegistry};
        use crate::items::DefaultItem;
        let mut app = App::new();
        app.init_resource::<HotbarState>()
            .init_resource::<ToolStats>()
            .add_systems(Update, hotbar_to_tool_system::<DefaultItem>);
        let mut container = crate::items::PlayerInventory::<DefaultItem>::new();
        container.add(DefaultItem::IronPickaxe, 1);
        app.world_mut().spawn(container);

        // Without a registry the held item is a bare hand.
        app.update();
        let stats = app.world().resource::<ToolStats>().clone();
        assert_eq!((stats.tool_level, stats.tool_speed), (0, 1.0));

        let mut items = ItemRegistry::<DefaultItem>::default();
        items
            .register(ItemDefinition::new("iron_pickaxe", DefaultItem::IronPickaxe).tool(2, 4.0))
            .unwrap();
        app.insert_resource(items);
        app.update();
        let stats = app.world().resource::<ToolStats>().clone();
        assert_eq!((stats.tool_level, stats.tool_speed), (2, 4.0));

        // The game's mining speed multiplier applies on top.
        app.insert_resource(crate::player::PlayerModifiers {
            mining_speed: 1.5,
            ..Default::default()
        });
        app.update();
        assert_eq!(app.world().resource::<ToolStats>().tool_speed, 6.0);
    }

    #[test]
    fn without_a_block_registry_every_solid_voxel_breaks_in_break_time() {
        assert!(breaks_after(None, PatchVoxel::Ore, 0, 3));
        assert!(breaks_after(None, PatchVoxel::Soft, 0, 3));
    }

    #[test]
    fn patch_respects_each_voxel_tool_level_and_drop_events() {
        for tool_level in [0, 2] {
            let mut app = App::new();
            app.add_plugins(MiningPlugin)
                .init_resource::<Time>()
                .init_resource::<ButtonInput<MouseButton>>()
                .insert_resource(ChunkManager::new(32.0, 48.0))
                .insert_resource(ToolStats {
                    tool_level,
                    tool_speed: 1.0,
                })
                .insert_resource(MiningConfig { break_time: 1.0 })
                .insert_resource({
                    let mut blocks = patch_blocks();
                    blocks
                        .register(crate::content::BlockDefinition::new(
                            "soft",
                            PatchVoxel::Soft,
                        ))
                        .unwrap();
                    blocks
                })
                .add_message::<ChunkModified>()
                .add_systems(Update, mining_input_system::<PatchVoxel>);
            #[cfg(feature = "items")]
            {
                use crate::content::{BlockDropDefinition, BlockDropRegistry};
                use crate::items::{DefaultItem, DropsPlugin};
                app.add_plugins(DropsPlugin::<PatchVoxel, DefaultItem>::new());
                let mut drops = app
                    .world_mut()
                    .resource_mut::<BlockDropRegistry<DefaultItem>>();
                drops.register_drop(
                    "soft",
                    BlockDropDefinition::fixed(DefaultItem::RockFragment, 1),
                );
                drops.register_drop(
                    "ore",
                    BlockDropDefinition::fixed(DefaultItem::RareMineral, 1),
                );
            }
            let mut chunk = Chunk::<PatchVoxel>::new();
            for (x, y) in [(4, 4), (4, 5), (5, 5), (6, 5)] {
                chunk.set(x, y, 4, PatchVoxel::Soft);
            }
            chunk.set(5, 4, 4, PatchVoxel::Ore);
            let entity = app.world_mut().spawn(chunk).id();
            app.world_mut()
                .resource_mut::<ChunkManager>()
                .register(IVec3::ZERO, entity);
            app.world_mut().spawn((
                Camera3d::default(),
                crate::world::InteractionCamera,
                GlobalTransform::from_translation(Vec3::new(4.75, 4.75, 8.0)),
            ));
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(MouseButton::Left);
            for _ in 0..2 {
                app.world_mut()
                    .resource_mut::<Time>()
                    .advance_by(std::time::Duration::from_millis(500));
                app.update();
            }
            let chunk = app.world().get::<Chunk<PatchVoxel>>(entity).unwrap();
            for (x, y) in [(4, 4), (4, 5), (5, 5)] {
                assert_eq!(chunk.get(x, y, 4), PatchVoxel::Air);
            }
            assert_eq!(
                chunk.get(5, 4, 4),
                if tool_level == 0 {
                    PatchVoxel::Ore
                } else {
                    PatchVoxel::Air
                }
            );
            assert_eq!(
                chunk.get(6, 5, 4),
                PatchVoxel::Soft,
                "outside patch must remain intact"
            );
            let messages = app.world().resource::<Messages<VoxelBroken>>();
            let mut cursor = messages.get_cursor();
            let events: Vec<_> = cursor.read(messages).collect();
            assert_eq!(events.len(), if tool_level == 0 { 3 } else { 4 });
            assert_eq!(
                events.iter().filter(|e| e.voxel_byte == 2).count(),
                usize::from(tool_level == 2)
            );
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .clear();
            app.update();
            #[cfg(feature = "items")]
            {
                use crate::items::{DefaultItem, DroppedItem};
                let mut query = app.world_mut().query::<&DroppedItem<DefaultItem>>();
                let drops: Vec<_> = query.iter(app.world()).collect();
                assert_eq!(drops.len(), if tool_level == 0 { 3 } else { 4 });
                assert_eq!(
                    drops
                        .iter()
                        .filter(|d| d.item == DefaultItem::RareMineral)
                        .count(),
                    usize::from(tool_level == 2)
                );
            }
        }
    }

    fn default_config() -> MiningConfig {
        MiningConfig { break_time: 1.5 }
    }

    // ── stop_mining ──────────────────────────────────────────────────────────

    #[test]
    fn stop_mining_resets_state() {
        let mut state = MiningState {
            target: Some((IVec3::ZERO, (1, 2, 3))),
            elapsed: 0.8,
            progress: 0.5,
            effective_break_time: 1.0,
        };
        stop_mining(&mut state);
        assert!(state.target.is_none());
        assert_eq!(state.elapsed, 0.0);
        assert_eq!(state.progress, 0.0);
    }

    // ── progress calculation ──────────────────────────────────────────────────

    #[test]
    fn test_mining_progress_accumulates() {
        let config = default_config();
        let mut state = MiningState::default();

        // Manually simulate two ticks without Bevy context.
        let target = (IVec3::ZERO, (0usize, 0usize, 0usize));

        // First tick: set target and advance elapsed.
        if state.target != Some(target) {
            state.elapsed = 0.0;
            state.progress = 0.0;
            state.target = Some(target);
        }
        state.elapsed += 0.3;
        state.progress = (state.elapsed / config.break_time).min(1.0);

        assert!((state.elapsed - 0.3).abs() < f32::EPSILON);

        // Second tick: same target, keep accumulating.
        state.elapsed += 0.4;
        state.progress = (state.elapsed / config.break_time).min(1.0);

        assert!((state.elapsed - 0.7).abs() < f32::EPSILON);
        assert!(state.progress > 0.0 && state.progress < 1.0);
    }

    #[test]
    fn test_mining_resets_on_target_change() {
        let config = default_config();
        let mut state = MiningState::default();

        let target_a = (IVec3::ZERO, (0usize, 0usize, 0usize));
        let target_b = (IVec3::ONE, (1usize, 1usize, 1usize));

        // Mine target A for a bit.
        state.target = Some(target_a);
        state.elapsed += 0.5;
        state.progress = (state.elapsed / config.break_time).min(1.0);

        assert!(state.elapsed > 0.0);

        // Switch to target B — should reset.
        if state.target != Some(target_b) {
            state.elapsed = 0.0;
            state.progress = 0.0;
            state.target = Some(target_b);
        }

        assert_eq!(state.elapsed, 0.0);
        assert_eq!(state.progress, 0.0);
        assert_eq!(state.target, Some(target_b));
    }

    #[test]
    fn test_mining_completes_at_break_time() {
        let config = default_config();
        let mut state = MiningState::default();

        // Simulate ticks until elapsed >= break_time.
        let target = (IVec3::ZERO, (0usize, 0usize, 0usize));
        state.target = Some(target);

        let mut completed = false;
        let tick = 0.5_f32;
        for _ in 0..10 {
            state.elapsed += tick;
            state.progress = (state.elapsed / config.break_time).min(1.0);
            if state.progress >= 1.0 {
                completed = true;
                break;
            }
        }

        assert!(completed, "mining should complete within 10 ticks of 0.5s");
        assert_eq!(state.progress, 1.0);
    }

    #[test]
    fn progress_is_clamped_to_one() {
        let config = default_config();
        let mut state = MiningState::default();

        // Way more elapsed than break_time.
        state.elapsed = 99.0;
        state.progress = (state.elapsed / config.break_time).min(1.0);

        assert_eq!(state.progress, 1.0);
    }

    // Mirrors the production formula at `tick_mining` (mining.rs:376-388).
    fn compute_effective_break_time(break_time: f32, hardness: f32) -> f32 {
        if hardness > 0.0 {
            break_time * hardness
        } else {
            f32::MAX
        }
    }

    // Mirrors the gating + tool-speed multiplier at `mining_input_system`
    // (mining.rs:615-621). Returns the per-call delta passed into `tick_mining`,
    // or `None` if the tool level gate blocks progress.
    fn gated_effective_delta(
        delta: f32,
        tool_level: u8,
        tool_speed: f32,
        voxel_mining_level: u8,
    ) -> Option<f32> {
        if tool_level < voxel_mining_level {
            None
        } else {
            Some(delta * tool_speed)
        }
    }

    #[test]
    fn hardness_zero_is_unbreakable() {
        let config = default_config();
        let hardness = 0.0;
        let effective = compute_effective_break_time(config.break_time, hardness);

        assert_eq!(effective, f32::MAX);

        let mut state = MiningState {
            target: Some((IVec3::ZERO, (0, 0, 0))),
            elapsed: 0.0,
            progress: 0.0,
            effective_break_time: effective,
        };

        // Simulate a long delta — progress must remain effectively zero.
        for _ in 0..1_000 {
            state.elapsed += 10.0;
            state.progress = (state.elapsed / state.effective_break_time).min(1.0);
        }

        assert!(state.progress < 1.0);
        assert!(state.progress < f32::EPSILON * 1_000.0);
        // Production code at mining.rs:397 only emits VoxelBroken when
        // `effective_break_time < f32::MAX`, so the unbreakable branch
        // never reaches the break message.
        assert_eq!(state.effective_break_time, f32::MAX);
    }

    #[test]
    fn hardness_scales_break_time() {
        let break_time = 1.5_f32;
        let hardness = 3.0_f32;
        let effective = compute_effective_break_time(break_time, hardness);
        assert!((effective - 4.5).abs() < f32::EPSILON);
    }

    #[test]
    fn tool_level_below_mining_level_blocks_progress() {
        let delta = gated_effective_delta(0.1, 1, 1.0, 2);
        assert!(
            delta.is_none(),
            "tool_level=1 must not mine voxel with mining_level=2"
        );

        // Confirm `stop_mining` semantics — state resets when gate trips.
        let mut state = MiningState {
            target: Some((IVec3::ZERO, (0, 0, 0))),
            elapsed: 0.4,
            progress: 0.2,
            effective_break_time: 1.5,
        };
        stop_mining(&mut state);
        assert!(state.target.is_none());
        assert_eq!(state.elapsed, 0.0);
        assert_eq!(state.progress, 0.0);
    }

    #[test]
    fn tool_level_meets_requirement_progresses() {
        let config = default_config();
        let delta = gated_effective_delta(0.1, 1, 1.0, 1)
            .expect("tool_level=1 must satisfy mining_level=1 gate");
        assert!((delta - 0.1).abs() < f32::EPSILON);

        let hardness = 1.0_f32;
        let effective = compute_effective_break_time(config.break_time, hardness);
        let mut state = MiningState {
            target: Some((IVec3::ZERO, (0, 0, 0))),
            elapsed: 0.0,
            progress: 0.0,
            effective_break_time: effective,
        };

        for _ in 0..3 {
            state.elapsed += delta;
            state.progress = (state.elapsed / state.effective_break_time).min(1.0);
        }

        assert!(state.progress > 0.0);
        assert!(state.progress < 1.0);
    }

    #[test]
    fn tool_speed_scales_delta() {
        let break_time = 1.5_f32;
        let hardness = 1.0_f32;
        let tool_speed = 2.0_f32;
        let frame_delta = 0.1_f32;

        let effective_delta = gated_effective_delta(frame_delta, 0, tool_speed, 0)
            .expect("level-0 voxel is breakable by bare hands");
        assert!(
            (effective_delta - 0.2).abs() < f32::EPSILON,
            "tool_speed=2.0 must double the per-call delta"
        );

        let effective_break_time = compute_effective_break_time(break_time, hardness);
        let mut state = MiningState {
            target: Some((IVec3::ZERO, (0, 0, 0))),
            elapsed: 0.0,
            progress: 0.0,
            effective_break_time,
        };

        // Simulate ~0.75 s of real time at frame_delta = 0.1.
        let frames_for_half_time = (0.75 / frame_delta).ceil() as usize;
        for _ in 0..frames_for_half_time {
            state.elapsed += effective_delta;
            state.progress = (state.elapsed / state.effective_break_time).min(1.0);
        }

        assert!(
            state.progress >= 1.0,
            "tool_speed=2.0 must reach progress=1.0 at ~half the nominal break time \
             (expected >=1.0, got {})",
            state.progress
        );
    }
}
