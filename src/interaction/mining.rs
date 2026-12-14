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

use crate::world::{ChunkManager, ChunkModified, edit_voxel};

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
    /// Maximum distance, in world units, of the ray the input adapter casts
    /// from the camera to find the voxel to mine.
    ///
    /// **Default: [`crate::world::INTERACTION_REACH`] (`6.0`).**
    pub reach: f32,
}

impl Default for MiningConfig {
    fn default() -> Self {
        Self {
            break_time: 1.5,
            reach: crate::world::raycast::INTERACTION_REACH,
        }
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
/// solid, breakable (hardness above `0.0`), its chunk is loaded, and the
/// active tool meets its mining level.
/// The voxel goes through the edit path ([`edit_voxel`]); emits [`VoxelBroken`].
fn break_voxel<V: VoxelType>(
    world_voxel: IVec3,
    tool_level: u8,
    blocks: &BlockRegistry<V>,
    manager: &ChunkManager,
    chunks: &mut Query<&mut Chunk<V>>,
    broken: &mut MessageWriter<VoxelBroken>,
    modified: &mut MessageWriter<ChunkModified>,
) {
    let (chunk_coord, local) = crate::world::voxel_edits::split(world_voxel);
    let Some(voxel) = manager
        .get_entity(chunk_coord)
        .and_then(|entity| chunks.get(entity).ok())
        .map(|chunk| chunk.get(local.0, local.1, local.2))
    else {
        return;
    };
    if !voxel.is_solid()
        || tool_level < blocks.mining_level_of(voxel)
        || blocks.hardness_of(voxel) <= 0.0
    {
        return;
    }
    edit_voxel(world_voxel, V::air(), manager, chunks, modified);

    broken.write(VoxelBroken {
        chunk_coord,
        local,
        world_pos: voxel_world_pos(chunk_coord, local),
        voxel_byte: voxel.to_byte(),
    });
}

/// Returns the world-voxel offsets of the other voxels of a `size × size`
/// square on the hit face, the primary voxel (offset zero) excluded.
///
/// The two tangent axes are determined by `face_normal`. An odd size is
/// centered on the primary voxel. An even size extends, on each axis, toward
/// the side of the voxel center where the ray hit the face (`hit_point` vs
/// `voxel_center`). A size of `0` or `1` returns no offsets.
fn area_offsets(size: u32, face_normal: Vec3, hit_point: Vec3, voxel_center: Vec3) -> Vec<IVec3> {
    if size <= 1 {
        return Vec::new();
    }
    let sign = |coord: f32, center: f32| -> i32 { if coord >= center { 1 } else { -1 } };
    let (u, v) = if face_normal.x.abs() > 0.5 {
        // X face → perpendicular plane is YZ
        (
            IVec3::Y * sign(hit_point.y, voxel_center.y),
            IVec3::Z * sign(hit_point.z, voxel_center.z),
        )
    } else if face_normal.y.abs() > 0.5 {
        // Y face → perpendicular plane is XZ
        (
            IVec3::X * sign(hit_point.x, voxel_center.x),
            IVec3::Z * sign(hit_point.z, voxel_center.z),
        )
    } else {
        // Z face (or zero normal) → perpendicular plane is XY
        (
            IVec3::X * sign(hit_point.x, voxel_center.x),
            IVec3::Y * sign(hit_point.y, voxel_center.y),
        )
    };
    // Steps along `u` / `v`: odd sizes are symmetric, even sizes reach one
    // step further toward the hit side.
    let n = size.min(i32::MAX as u32) as i32;
    let range = if n % 2 == 1 {
        -(n - 1) / 2..=(n - 1) / 2
    } else {
        -(n / 2 - 1)..=n / 2
    };
    let mut offsets = Vec::new();
    for a in range.clone() {
        for b in range.clone() {
            if a != 0 || b != 0 {
                offsets.push(u * a + v * b);
            }
        }
    }
    offsets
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
/// 1. Sets the target voxel to air through the edit path ([`edit_voxel`]),
///    if the chunk is loaded: the chunk is marked dirty, the exposed faces
///    are recorded and [`ChunkModified`] is sent for it and its touching
///    neighbours.
/// 2. Writes a [`VoxelBroken`] message.
/// 3. Resets `state` so a new target can start fresh.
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
        let cs = crate::chunk::CHUNK_SIZE as i32;
        let (x, y, z) = target_local;
        let world_voxel = target_chunk * cs + IVec3::new(x as i32, y as i32, z as i32);
        let voxel_byte = edit_voxel(world_voxel, V::air(), manager, chunks, modified)
            .unwrap_or(V::air())
            .to_byte();

        broken.write(VoxelBroken {
            chunk_coord: target_chunk,
            local: target_local,
            world_pos,
            voxel_byte,
        });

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
/// - [`MiningConfig`] resource (initialised with defaults — `break_time: 1.5 s`,
///   `reach: 6.0`)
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

// ─── AreaMiningPlugin ─────────────────────────────────────────────────────────

/// Size of the square the input adapter breaks around the mined voxel.
///
/// Inserted by [`AreaMiningPlugin`]. A game may change it, or remove it to go
/// back to one voxel, at runtime.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AreaMiningConfig {
    /// Side of the square, in voxels. `0` and `1` break only the mined voxel.
    pub size: u32,
}

/// Opt-in area mining for the input adapter.
///
/// By default `mining_input_system` (added by `MiningInputPlugin`) breaks one
/// voxel per completed action. With this plugin it also breaks, in the same
/// frame, the other voxels of a `size × size` square on the struck face, in
/// the plane of that face:
///
/// - an odd size (3, 5, …) is centered on the mined voxel;
/// - an even size (2, 4, …) extends from it toward the quadrant of the face
///   the ray hit;
/// - `0` and `1` break only the mined voxel.
///
/// Every extra voxel is checked on its own: it breaks only when it is solid,
/// its hardness is above `0.0` and the active [`ToolStats::tool_level`]
/// reaches its mining level. Each voxel that breaks sends [`VoxelBroken`] and
/// [`ChunkModified`], so drops and remeshing work as for the mined voxel.
///
/// The plugin only inserts [`AreaMiningConfig`]; game code that calls
/// [`tick_mining`] itself is not affected. No bundle adds it.
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use voxel_framework::interaction::AreaMiningPlugin;
/// // The 2×2 patch of voxel-framework 0.14 and earlier.
/// App::new().add_plugins(AreaMiningPlugin::new(2));
/// ```
pub struct AreaMiningPlugin {
    /// Side of the square, in voxels.
    pub size: u32,
}

impl AreaMiningPlugin {
    /// Area mining with a `size × size` square.
    pub fn new(size: u32) -> Self {
        Self { size }
    }
}

impl Plugin for AreaMiningPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(AreaMiningConfig { size: self.size });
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
///    [`InteractionCamera`](crate::world::InteractionCamera) up to
///    [`MiningConfig::reach`] (default `6.0` world units). While
///    [`InputAction::Mine`](crate::world::InputAction::Mine) is held
///    (the **left mouse button** by default) and the ray
///    hits a solid voxel whose mining level
///    ([`crate::content::BlockRegistry::mining_level_of`]) is
///    satisfied by the current [`ToolStats::tool_level`], calls [`tick_mining`]
///    to accumulate break progress. When the button is released (or no voxel is
///    hit, or the tool level is too low), calls [`stop_mining`]. Each completed
///    action breaks one voxel; add [`AreaMiningPlugin`] to break a square.
///
/// Both run in [`GameplayInputSystems`](crate::world::GameplayInputSystems), which
/// [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin) stops while a menu is open
/// and [`PlayerPlugin`](crate::player::PlayerPlugin) stops while the window
/// does not own input. In every frame where the set does not run, whatever
/// condition stopped it, the plugin discards the mining progress as
/// [`stop_mining`] does: the next press starts from zero.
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
/// use voxel_framework::voxel::DefaultVoxel;
/// use voxel_framework::items::DefaultItem;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
///     .add_plugins(MiningInputPlugin::<DefaultVoxel, DefaultItem>::new())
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
        app.init_resource::<MiningInputRan>();
        app.add_systems(
            Update,
            (
                hotbar_to_tool_system::<I>,
                mining_input_system::<V>,
                mark_mining_input_ran,
            )
                .chain()
                .in_set(crate::world::GameplayInputSystems),
        );
        // Outside the set, so it runs whatever condition stops the set.
        app.add_systems(
            Update,
            discard_stalled_mining.after(crate::world::GameplayInputSystems),
        );
    }
}

/// Whether `mining_input_system` ran in the current frame.
#[cfg(feature = "items")]
#[derive(Resource, Default)]
struct MiningInputRan(bool);

#[cfg(feature = "items")]
fn mark_mining_input_ran(mut ran: ResMut<MiningInputRan>) {
    ran.0 = true;
}

/// Discards half-done mining in a frame where the mining input did not run:
/// otherwise the progress would wait, and the overlay keep showing it, until
/// the input runs again.
#[cfg(feature = "items")]
fn discard_stalled_mining(mut ran: ResMut<MiningInputRan>, mut state: ResMut<MiningState>) {
    if !std::mem::take(&mut ran.0) && state.target.is_some() {
        stop_mining(&mut state);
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
/// Raycasts from the [`InteractionCamera`](crate::world::InteractionCamera) up
/// to [`MiningConfig::reach`] and drives [`tick_mining`] / [`stop_mining`]
/// while [`InputAction::Mine`](crate::world::InputAction::Mine) is held (left
/// mouse button by default, see [`InputBindings`](crate::world::InputBindings)),
/// using [`ToolStats`]. Without exactly one interaction camera it does nothing.
/// A completed action breaks the hit voxel only.
#[cfg_attr(
    feature = "items",
    doc = "Added automatically by [`MiningInputPlugin`] — do not add this system manually when using that plugin."
)]
#[cfg_attr(
    not(feature = "items"),
    doc = "Without the `items` feature, add this system explicitly and initialize or supply [`ToolStats`] from game-owned code."
)]
///
/// With an [`AreaMiningConfig`] resource (added by [`AreaMiningPlugin`]), the
/// other voxels of the square on the struck face break in the same frame as
/// the hit voxel. Each must independently satisfy the active tool level and
/// have a hardness above `0.0`; each one that breaks sends [`VoxelBroken`] and
/// [`ChunkModified`].
pub fn mining_input_system<V: VoxelType>(
    input: crate::world::ActionInput,
    mut camera: crate::world::InteractionRay,
    manager: Res<ChunkManager>,
    mut chunks: Query<&mut crate::chunk::Chunk<V>>,
    mut state: ResMut<MiningState>,
    config: Res<MiningConfig>,
    tool_stats: Res<ToolStats>,
    blocks: Option<Res<BlockRegistry<V>>>,
    area: Option<Res<AreaMiningConfig>>,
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
    let Some(hit) =
        crate::world::raycast::raycast(origin, direction, config.reach, &manager, &lens.query())
    else {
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

    // `tick_mining` clears the target only when the voxel broke.
    let Some(area) = area.filter(|_| state.target.is_none()) else {
        return;
    };
    // Break the other voxels of the square on the struck face, each checked
    // against the tool level and its hardness.
    use crate::chunk::CHUNK_SIZE;
    let primary = hit.chunk_coord * CHUNK_SIZE as i32
        + IVec3::new(hit.local.0 as i32, hit.local.1 as i32, hit.local.2 as i32);
    let center = primary.as_vec3() + Vec3::splat(0.5);
    let hit_pt = origin + hit.distance * direction.normalize();
    for offset in area_offsets(area.size, hit.face_normal, hit_pt, center) {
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

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{BlockDefinition, BlockRegistry};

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
    fn patch_blocks() -> BlockRegistry<PatchVoxel> {
        let mut blocks = BlockRegistry::default();
        blocks
            .register(BlockDefinition::new("ore", PatchVoxel::Ore).mining_level(2))
            .unwrap();
        blocks
    }

    /// An `App` running the real `mining_input_system` on one chunk at the
    /// origin, with `break_time` 1 s and the left button held.
    struct Scene {
        app: App,
        chunk: Entity,
    }

    impl Scene {
        fn new(blocks: Option<BlockRegistry<PatchVoxel>>, tool_level: u8) -> Self {
            let mut app = App::new();
            app.add_plugins(MiningPlugin)
                .init_resource::<Time>()
                .init_resource::<ButtonInput<MouseButton>>()
                .insert_resource(ChunkManager::new(32.0, 48.0))
                .insert_resource(ToolStats {
                    tool_level,
                    tool_speed: 1.0,
                })
                .insert_resource(MiningConfig {
                    break_time: 1.0,
                    ..Default::default()
                })
                .add_message::<ChunkModified>()
                .add_systems(Update, mining_input_system::<PatchVoxel>);
            if let Some(blocks) = blocks {
                app.insert_resource(blocks);
            }
            let chunk = app.world_mut().spawn(Chunk::<PatchVoxel>::new()).id();
            app.world_mut()
                .resource_mut::<ChunkManager>()
                .register(IVec3::ZERO, chunk);
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(MouseButton::Left);
            Self { app, chunk }
        }

        /// Soft voxels on the plane `z = 4`, `x` and `y` in `1..=8`.
        fn wall(mut self) -> Self {
            for x in 1..=8 {
                for y in 1..=8 {
                    self.set(x, y, 4, PatchVoxel::Soft);
                }
            }
            self
        }

        fn set(&mut self, x: usize, y: usize, z: usize, voxel: PatchVoxel) {
            self.app
                .world_mut()
                .get_mut::<Chunk<PatchVoxel>>(self.chunk)
                .unwrap()
                .set(x, y, z, voxel);
        }

        fn get(&self, x: usize, y: usize, z: usize) -> PatchVoxel {
            self.app
                .world()
                .get::<Chunk<PatchVoxel>>(self.chunk)
                .unwrap()
                .get(x, y, z)
        }

        /// A camera looking down `-Z` from `position`.
        fn camera(mut self, position: Vec3) -> Self {
            self.app.world_mut().spawn((
                Camera3d::default(),
                crate::world::InteractionCamera,
                GlobalTransform::from_translation(position),
            ));
            self
        }

        fn frames(&mut self, count: usize, millis: u64) {
            for _ in 0..count {
                self.app
                    .world_mut()
                    .resource_mut::<Time>()
                    .advance_by(std::time::Duration::from_millis(millis));
                self.app.update();
            }
        }

        fn broken(&self) -> Vec<VoxelBroken> {
            let messages = self.app.world().resource::<Messages<VoxelBroken>>();
            messages.get_cursor().read(messages).cloned().collect()
        }

        /// The `(x, y)` of every air voxel of the wall plane `z = 4`.
        fn holes(&self) -> Vec<(usize, usize)> {
            let mut holes = Vec::new();
            for x in 1..=8 {
                for y in 1..=8 {
                    if self.get(x, y, 4) == PatchVoxel::Air {
                        holes.push((x, y));
                    }
                }
            }
            holes
        }
    }

    /// One voxel at `(4, 4, 4)` in front of a camera, frames of 500 ms.
    /// Returns whether it broke after `frames`.
    fn breaks_after(
        blocks: Option<BlockRegistry<PatchVoxel>>,
        voxel: PatchVoxel,
        tool_level: u8,
        frames: usize,
    ) -> bool {
        let mut scene = Scene::new(blocks, tool_level).camera(Vec3::new(4.5, 4.5, 8.0));
        scene.set(4, 4, 4, voxel);
        scene.frames(frames, 500);
        scene.get(4, 4, 4) == PatchVoxel::Air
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
            .insert_resource(MiningConfig {
                break_time: 1.0,
                ..Default::default()
            })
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
            BlockDefinition::new("ore", PatchVoxel::Ore)
                .hardness(3.0)
                .mining_level(1),
        );
        // A weak tool makes no progress at all.
        assert!(!breaks_after(Some(blocks.clone()), PatchVoxel::Ore, 0, 20));
        // The right tool needs 3 × break_time: not after 2 s, yes after 3.5 s.
        assert!(!breaks_after(Some(blocks.clone()), PatchVoxel::Ore, 1, 4));
        assert!(breaks_after(Some(blocks), PatchVoxel::Ore, 1, 7));
    }

    #[test]
    fn hardness_zero_is_unbreakable() {
        let mut blocks = BlockRegistry::default();
        blocks
            .register(BlockDefinition::new("bedrock", PatchVoxel::Ore).hardness(0.0))
            .unwrap();
        assert!(!breaks_after(Some(blocks), PatchVoxel::Ore, 0, 200));
    }

    #[test]
    fn without_a_block_registry_every_solid_voxel_breaks_in_break_time() {
        assert!(breaks_after(None, PatchVoxel::Ore, 0, 3));
        assert!(breaks_after(None, PatchVoxel::Soft, 0, 3));
    }

    #[test]
    fn tool_speed_divides_the_break_time() {
        for (speed, frames, expected) in [(1.0, 3, false), (1.0, 4, true), (2.0, 2, true)] {
            let mut scene = Scene::new(None, 0).camera(Vec3::new(4.5, 4.5, 8.0));
            scene.set(4, 4, 4, PatchVoxel::Soft);
            scene.app.world_mut().resource_mut::<ToolStats>().tool_speed = speed;
            scene.frames(frames, 250);
            assert_eq!(
                scene.get(4, 4, 4) == PatchVoxel::Air,
                expected,
                "speed {speed}, {frames} frames of 250 ms"
            );
        }
    }

    #[test]
    fn progress_rises_to_one_on_the_break_frame() {
        let mut scene = Scene::new(None, 0).camera(Vec3::new(4.5, 4.5, 8.0));
        scene.set(4, 4, 4, PatchVoxel::Soft);
        // Messages live two frames: read them after every frame.
        let mut cursor = scene
            .app
            .world()
            .resource::<Messages<MiningProgress>>()
            .get_cursor();
        let mut progress = Vec::new();
        for _ in 0..4 {
            scene.frames(1, 250);
            let messages = scene.app.world().resource::<Messages<MiningProgress>>();
            progress.extend(cursor.read(messages).map(|p| p.progress));
        }
        assert_eq!(progress, vec![0.25, 0.5, 0.75, 1.0]);
        assert_eq!(scene.get(4, 4, 4), PatchVoxel::Air);
    }

    #[test]
    fn switching_target_restarts_progress() {
        let mut scene = Scene::new(None, 0).wall().camera(Vec3::new(4.5, 4.5, 8.0));
        scene.frames(1, 500);
        let mut camera = scene
            .app
            .world_mut()
            .query_filtered::<&mut GlobalTransform, With<Camera3d>>();
        *camera.single_mut(scene.app.world_mut()).unwrap() =
            GlobalTransform::from_translation(Vec3::new(6.5, 4.5, 8.0));
        scene.frames(1, 500);
        assert!(scene.holes().is_empty(), "neither voxel had 1 s of mining");
        scene.frames(1, 500);
        assert_eq!(scene.holes(), vec![(6, 4)]);
    }

    #[test]
    fn releasing_the_button_stops_mining() {
        let mut scene = Scene::new(None, 0).camera(Vec3::new(4.5, 4.5, 8.0));
        scene.set(4, 4, 4, PatchVoxel::Soft);
        scene.frames(1, 500);
        scene
            .app
            .world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        scene.frames(1, 500);
        assert!(scene.app.world().resource::<MiningState>().target.is_none());
        scene
            .app
            .world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        scene.frames(1, 500);
        assert_eq!(scene.get(4, 4, 4), PatchVoxel::Soft, "progress restarted");
    }

    #[test]
    fn the_adapter_breaks_one_voxel_by_default() {
        let mut scene = Scene::new(None, 0)
            .wall()
            .camera(Vec3::new(4.75, 4.75, 8.0));
        scene.frames(2, 500);
        assert_eq!(scene.holes(), vec![(4, 4)]);
        let broken = scene.broken();
        assert_eq!(broken.len(), 1);
        assert_eq!(broken[0].local, (4, 4, 4));
    }

    #[test]
    fn reach_comes_from_the_mining_config() {
        // The face of the voxel is 3.5 world units from the camera.
        for (reach, expected) in [(Some(3.0), false), (None, true)] {
            let mut scene = Scene::new(None, 0).camera(Vec3::new(4.5, 4.5, 8.5));
            scene.set(4, 4, 4, PatchVoxel::Soft);
            if let Some(reach) = reach {
                scene.app.world_mut().resource_mut::<MiningConfig>().reach = reach;
            }
            scene.frames(2, 500);
            assert_eq!(scene.get(4, 4, 4) == PatchVoxel::Air, expected);
        }
        assert_eq!(MiningConfig::default().reach, 6.0);
    }

    #[test]
    fn area_mining_breaks_a_two_by_two_square_toward_the_hit_quadrant() {
        let mut scene = Scene::new(None, 0)
            .wall()
            .camera(Vec3::new(4.75, 4.75, 8.0));
        scene.app.add_plugins(AreaMiningPlugin::new(2));
        scene.frames(2, 500);
        assert_eq!(scene.holes(), vec![(4, 4), (4, 5), (5, 4), (5, 5)]);
        assert_eq!(scene.broken().len(), 4);

        // The lower-left quadrant of the face extends the other way.
        let mut scene = Scene::new(None, 0)
            .wall()
            .camera(Vec3::new(4.25, 4.25, 8.0));
        scene.app.add_plugins(AreaMiningPlugin::new(2));
        scene.frames(2, 500);
        assert_eq!(scene.holes(), vec![(3, 3), (3, 4), (4, 3), (4, 4)]);
    }

    #[test]
    fn area_mining_breaks_a_three_by_three_square_centered_on_the_voxel() {
        let mut scene = Scene::new(None, 0)
            .wall()
            .camera(Vec3::new(4.75, 4.75, 8.0));
        scene.app.add_plugins(AreaMiningPlugin::new(3));
        scene.frames(2, 500);
        let expected: Vec<_> = (3..=5).flat_map(|x| (3..=5).map(move |y| (x, y))).collect();
        assert_eq!(scene.holes(), expected);
        assert_eq!(scene.broken().len(), 9);
    }

    #[test]
    fn area_mining_follows_the_face_plane() {
        // A floor at y = 4 mined from above: the square lies in X/Z.
        let mut scene = Scene::new(None, 0);
        for x in 1..=8 {
            for z in 1..=8 {
                scene.set(x, 4, z, PatchVoxel::Soft);
            }
        }
        scene.app.world_mut().spawn((
            Camera3d::default(),
            crate::world::InteractionCamera,
            GlobalTransform::from(
                Transform::from_xyz(4.5, 8.0, 4.5).looking_to(Vec3::NEG_Y, Vec3::Z),
            ),
        ));
        scene.app.add_plugins(AreaMiningPlugin::new(3));
        scene.frames(2, 500);
        let mut holes = 0;
        for x in 1..=8 {
            for z in 1..=8 {
                let air = scene.get(x, 4, z) == PatchVoxel::Air;
                assert_eq!(air, (3..=5).contains(&x) && (3..=5).contains(&z));
                holes += usize::from(air);
            }
        }
        assert_eq!(holes, 9);
    }

    #[test]
    fn area_mining_skips_unbreakable_voxels() {
        let mut blocks = BlockRegistry::default();
        blocks
            .register(BlockDefinition::new("bedrock", PatchVoxel::Ore).hardness(0.0))
            .unwrap();
        let mut scene = Scene::new(Some(blocks), 0)
            .wall()
            .camera(Vec3::new(4.75, 4.75, 8.0));
        scene.set(5, 5, 4, PatchVoxel::Ore);
        scene.app.add_plugins(AreaMiningPlugin::new(2));
        scene.frames(2, 500);
        assert_eq!(scene.holes(), vec![(4, 4), (4, 5), (5, 4)]);
        assert_eq!(scene.broken().len(), 3);
    }

    #[test]
    fn area_mining_respects_each_voxel_tool_level_and_drops() {
        for tool_level in [0, 2] {
            let mut blocks = patch_blocks();
            blocks
                .register(BlockDefinition::new("soft", PatchVoxel::Soft))
                .unwrap();
            let mut scene = Scene::new(Some(blocks), tool_level)
                .wall()
                .camera(Vec3::new(4.75, 4.75, 8.0));
            scene.set(5, 4, 4, PatchVoxel::Ore);
            scene.app.add_plugins(AreaMiningPlugin::new(2));
            #[cfg(feature = "items")]
            {
                use crate::content::{BlockDropDefinition, BlockDropRegistry};
                use crate::items::{DefaultItem, DropsPlugin};
                scene
                    .app
                    .add_plugins(DropsPlugin::<PatchVoxel, DefaultItem>::new());
                let mut drops = scene
                    .app
                    .world_mut()
                    .resource_mut::<BlockDropRegistry<DefaultItem>>();
                drops.register_drop(
                    "soft",
                    BlockDropDefinition::fixed(DefaultItem::Cobblestone, 1),
                );
                drops.register_drop("ore", BlockDropDefinition::fixed(DefaultItem::IronIngot, 1));
            }
            scene.frames(2, 500);
            let mut expected = vec![(4, 4), (4, 5), (5, 5)];
            if tool_level == 2 {
                expected.insert(2, (5, 4));
            }
            assert_eq!(scene.holes(), expected);
            let broken = scene.broken();
            assert_eq!(broken.len(), expected.len());
            assert_eq!(
                broken.iter().filter(|e| e.voxel_byte == 2).count(),
                usize::from(tool_level == 2)
            );
            scene
                .app
                .world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .clear();
            scene.app.update();
            #[cfg(feature = "items")]
            {
                use crate::items::{DefaultItem, DroppedItem};
                let mut query = scene.app.world_mut().query::<&DroppedItem<DefaultItem>>();
                let drops: Vec<_> = query.iter(scene.app.world()).collect();
                assert_eq!(drops.len(), expected.len());
                assert_eq!(
                    drops
                        .iter()
                        .filter(|d| d.item == DefaultItem::IronIngot)
                        .count(),
                    usize::from(tool_level == 2)
                );
            }
        }
    }

    #[test]
    fn area_size_one_or_zero_breaks_one_voxel() {
        for size in [0, 1] {
            let mut scene = Scene::new(None, 0)
                .wall()
                .camera(Vec3::new(4.75, 4.75, 8.0));
            scene.app.add_plugins(AreaMiningPlugin::new(size));
            scene.frames(2, 500);
            assert_eq!(scene.holes(), vec![(4, 4)], "size {size}");
        }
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
}
