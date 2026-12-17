//! First-person player controller.
//!
//! The camera entity IS the player: there is no separate hierarchy between the
//! logical player and the rendered view. [`PlayerMode`] selects the movement
//! model:
//!
//! - [`PlayerMode::Grounded`] (default) — walks on the ground with gravity and
//!   jump; pitch is clamped to ±89°.
//! - [`PlayerMode::FreeFlightSixDof`] — opt-in free flight in all six
//!   directions with no gravity and no pitch clamp; Q/E roll.
//! - [`PlayerMode::FreeFlightAnchored`] — opt-in free flight with a level,
//!   world-axis-anchored horizon.
//!
//! Collisions are resolved against loaded voxel chunks using a capsule-vs-AABB
//! algorithm that correctly handles any orientation, including full roll and
//! inverted pitch.
//!
//! # Physics model
//!
//! Velocity is smoothed each frame using exponential lerp:
//!
//! - **Accelerating** (key held): `velocity = lerp(velocity, target, acceleration * dt)`
//! - **Decelerating** (no input): `velocity = lerp(velocity, Vec3::ZERO, deceleration * dt)`
//!
//! The two rates come from [`PlayerMovementConfig`] (defaults 12 and 7).
//!
//! This gives snappy starts and a natural coast-to-stop feel without requiring a
//! fixed physics timestep.
//!
//! # Quick start — [`PlayerPlugin`]
//!
//! The simplest integration: add [`PlayerPlugin`] and everything is wired
//! automatically. Systems run every frame, or only while unpaused when
//! [`PauseState`] exists (for example with
//! [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin)).
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use voxel_framework::prelude::*;
//! use voxel_framework::player::PlayerPlugin;
//!
//! App::new()
//!     .add_plugins(DefaultPlugins)
//!     .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
//!     .add_plugins(GeneratorPlugin::<DefaultVoxel>::new())
//!     .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
//!     .run();
//! ```
//!
//! # AppState integration
//!
//! When your game has an `AppState` enum, keep [`PlayerPlugin`] and gate (or
//! order) all of its `Update` systems through the [`PlayerSystems`] set:
//!
//! ```rust,no_run
//! # use bevy::prelude::*;
//! # use voxel_framework::player::{PlayerPlugin, PlayerSystems};
//! # use voxel_framework::voxel::DefaultVoxel;
//! # #[derive(States, Default, Clone, PartialEq, Eq, Hash, Debug)]
//! # enum AppState { #[default] Playing }
//! App::new()
//!     .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
//!     .configure_sets(Update, PlayerSystems.run_if(in_state(AppState::Playing)));
//! ```
//!
//! Alternatively, skip [`PlayerPlugin`] and register the systems manually
//! (this drops the plugin's spawn-position persistence):
//!
//! ```rust,no_run
//! # use bevy::prelude::*;
//! # use voxel_framework::player::{spawn_player, player_look, player_move, player_cursor_system};
//! # use voxel_framework::player::player_resolve_collision;
//! # use voxel_framework::voxel::DefaultVoxel;
//! # #[derive(States, Default, Clone, PartialEq, Eq, Hash, Debug)]
//! # enum AppState { #[default] Playing }
//! App::new()
//!     .add_systems(Startup, spawn_player)
//!     .add_systems(Update,
//!         (player_look, player_move::<DefaultVoxel>, player_resolve_collision::<DefaultVoxel>)
//!             .chain()
//!             .run_if(in_state(AppState::Playing)),
//!     )
//!     .add_systems(Update, player_cursor_system);
//! ```
//!
//! # Camera response to movement
//!
//! [`CameraResponseConfig`] adds an optional speed-based field-of-view boost
//! and a lean toward sideways movement. It is neutral by default. See
//! [`camera_response`] for how it composes with look, movement and the base
//! field of view; when registering the systems manually, run
//! [`camera_response_restore`] before [`player_look`] and
//! [`camera_response_apply`] after [`player_resolve_collision`].
//!
//! # Cursor management contract
//!
//! [`spawn_player`] leaves the cursor free. [`player_cursor_system`] manages
//! the primary window's lock state without requesting OS keyboard focus:
//!
//! - **Left click** in the focused window while cursor is free → locks and hides it.
//! - **Focus loss** → releases the cursor; returning requires another click.
//! - **First Escape** while cursor is locked → releases cursor (makes it visible).
//! - **Escape** while cursor is already free → closes the focused window.
//!
//! Look and movement require a focused primary window with a captured cursor.
//! Headless calls without a primary window retain synthetic-input support.
//!
//! With [`PauseState`] registered (as
//! [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin) does) the owner of the
//! pause owns Escape: [`player_cursor_system`] ignores the key (Escape opens
//! the menu and never closes the window) and keeps handling click-to-capture
//! and focus-loss release while the game is unpaused. The menu releases the
//! cursor when it opens and captures it again on resume.
//!
//! # Controls
//!
//! | Input        | Action                              |
//! |--------------|-------------------------------------|
//! | Mouse        | Yaw + pitch (6DOF, no clamp)        |
//! | Q / E        | Roll left / right                   |
//! | W / S        | Forward / backward                  |
//! | A / D        | Strafe left / right                 |
//! | Space        | Move along local up                 |
//! | Shift        | Move along local down               |
//! | Left click   | Lock cursor                         |
//! | Escape       | Release cursor (if already free: close focused window); left to the owner of the pause (the pause menu) when `PauseState` exists |

use bevy::ecs::message::MessageWriter;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::chunk::{CHUNK_SIZE, Chunk, VOXEL_SIZE, world_to_chunk_coord};
use crate::pause::{PauseState, gameplay_running as gameplay_active};
use crate::sfx_request::{SfxEvent, SfxRequest};
use crate::stats::{StatChanged, StatDefinition, StatId, StatRegistry, StatSet};
use crate::voxel::VoxelType;
use crate::world::{ChunkManager, InputAction, ViewerPosition, WorldStorage, get_voxel_at};

pub mod camera_response;
pub mod persistence;

pub use camera_response::{
    CameraResponse, CameraResponseConfig, camera_response_apply, camera_response_restore,
};

// ─── Health & damage messages ─────────────────────────────────────────────────

/// Damage to the player, from any source.
///
/// It is a request and a notification at once: [`health_system`] takes
/// `amount`, times [`PlayerModifiers::damage_taken`], from the player's health
/// stat ([`PlayerConfig::health_stat`]), and
/// any other system can read the same message to react (a sound, a flash).
/// A game hurts the player by sending it. [`player_fall_damage`] sends one
/// for a hard landing.
#[derive(Message, Debug, Clone)]
pub struct PlayerDamaged {
    /// Amount of health points lost.
    pub amount: f32,
}

/// The player died. [`respawn_system`] answers it with a respawn.
///
/// [`health_system`] sends it when health reaches zero and
/// [`player_fall_damage`] when a fall is lethal. A game can also send it for a
/// cause of death of its own (running out of air, leaving the map): the
/// respawn is the same. Read [`PlayerRespawned`] to learn where the death
/// happened.
#[derive(Message, Debug, Clone)]
pub struct PlayerDied;

/// The player died and is back at its spawn point.
///
/// Sent by [`respawn_system`] once per respawn, after the player was moved. A
/// reader therefore sees the player at [`respawn_at`](Self::respawn_at),
/// at rest and with full health, and can refill what the game owns or leave
/// something at [`died_at`](Self::died_at).
///
/// Several [`PlayerDied`] messages in one frame are one death and give one
/// `PlayerRespawned`.
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// fn mark_the_place(mut respawns: MessageReader<PlayerRespawned>) {
///     for respawn in respawns.read() {
///         info!("died at {}, back at {}", respawn.died_at, respawn.respawn_at);
///     }
/// }
/// ```
#[derive(Message, Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct PlayerRespawned {
    /// World position of the player when it died.
    pub died_at: Vec3,
    /// World position the player was moved to.
    pub respawn_at: Vec3,
}

/// Where the player comes back after a death.
///
/// Inserted by [`PlayerPlugin`]. [`spawn_player`] sets it to
/// [`PlayerConfig::spawn_position`]; [`PlayerPlugin`] loads it from and saves
/// it to `player_data.json` in [`WorldStorage::world_dir`], unless the storage
/// is disabled. Games can move it at runtime
/// (a bed, a checkpoint): [`respawn_system`] reads it at each death.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct PlayerSpawnPoint(pub Vec3);

impl Default for PlayerSpawnPoint {
    fn default() -> Self {
        Self(Vec3::new(0.0, 30.0, 0.0))
    }
}

/// Multipliers the game applies to the player, for example from its own
/// effects. The framework reads them and never writes them; all are `1.0`
/// by default, and a missing resource means `1.0` too.
///
/// - `speed`: horizontal movement speed in [`PlayerMode::Grounded`].
/// - `jump`: the jump impulse.
/// - `gravity`: the gravity of [`PlayerMode::Grounded`].
/// - `mining_speed`: the tool speed `hotbar_to_tool_system` publishes
///   (feature `items`).
/// - `damage_taken`: every [`PlayerDamaged`] amount before it is taken from
///   the health (`0.5` halves damage, `0.0` ignores it; negative counts as
///   `0.0`).
///
/// Regeneration, poison and any other change of the health over time are
/// game systems that change the health stat.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct PlayerModifiers {
    /// Horizontal movement speed multiplier.
    pub speed: f32,
    /// Jump impulse multiplier.
    pub jump: f32,
    /// Gravity multiplier.
    pub gravity: f32,
    /// Mining (tool) speed multiplier.
    pub mining_speed: f32,
    /// Incoming damage multiplier.
    pub damage_taken: f32,
}

impl Default for PlayerModifiers {
    fn default() -> Self {
        Self {
            speed: 1.0,
            jump: 1.0,
            gravity: 1.0,
            mining_speed: 1.0,
            damage_taken: 1.0,
        }
    }
}

/// Maximum (and starting) health of the stat [`PlayerPlugin`] registers when
/// the game defines none.
pub const DEFAULT_MAX_HEALTH: f32 = 20.0;

/// The health stat [`PlayerPlugin`] registers when the game has not: bounds
/// `0..=`[`DEFAULT_MAX_HEALTH`], starting full.
pub fn default_health_stat(id: impl Into<StatId>) -> StatDefinition {
    StatDefinition::new(id, DEFAULT_MAX_HEALTH)
        .named("Health")
        .bounds(0.0, DEFAULT_MAX_HEALTH)
}

/// Registers [`default_health_stat`] under `id` unless `registry` already has
/// a stat with that id.
fn ensure_health_stat(registry: &mut StatRegistry, id: &StatId) {
    if !registry.contains_id(id.as_str()) {
        registry.insert_or_replace(default_health_stat(id.clone()));
    }
}

fn ensure_health_stat_system(mut registry: ResMut<StatRegistry>, config: Res<PlayerConfig>) {
    ensure_health_stat(&mut registry, &config.health_stat);
}

// ─── PlayerCrouching resource ─────────────────────────────────────────────────

/// Tracks whether the player is currently crouching.
///
/// Updated every frame by [`player_move`] in [`PlayerMode::Grounded`] mode
/// based on `ControlLeft` key state. Readable by external systems (e.g. UI,
/// animation) without querying the [`Player`] component directly.
///
/// The resource mirrors [`Player::crouching`] and is kept in sync by
/// [`player_move`] each frame. Modifying it directly has no effect — it is
/// overwritten by the movement system.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerCrouching(pub bool);

// ─── PlayerMode ──────────────────────────────────────────────────────────────

/// Selects the movement model used by [`PlayerPlugin`] and the player systems.
///
/// Set this inside [`PlayerConfig::mode`] before adding [`PlayerPlugin`] (or
/// before the `Startup` schedule runs).  Changing the mode at runtime is
/// **not** supported — the value is copied into the [`Player`] component once
/// on spawn and used from there.
///
/// # Variants
///
/// - [`PlayerMode::Grounded`] — gravity + jump, WASD on the XZ plane, pitch
///   clamped to ±89°.  Default: `Grounded { gravity: 20.0, jump_speed: 8.0 }`.
/// - [`PlayerMode::FreeFlightSixDof`] — 6DOF flight, no gravity.  Opt-in.
/// - [`PlayerMode::FreeFlightAnchored`] — free flight with a world-axis-anchored
///   horizon.  Opt-in.
#[derive(Debug, Clone)]
pub enum PlayerMode {
    /// Six-degrees-of-freedom flight. No gravity, no pitch clamp, Q/E roll.
    ///
    /// Opt-in; it was the default mode before 0.15.  All six movement axes (forward, back, left, right,
    /// up, down) are relative to the camera's current orientation.
    FreeFlightSixDof {
        /// How Q/E roll input is applied.
        roll_mode: RollMode,
    },
    /// Six-degrees-of-freedom flight with an FPS-style, world-axis-anchored
    /// horizon. Q/E switch the anchor axis instead of rolling.
    FreeFlightAnchored,
    /// Gravity-based grounded movement.
    ///
    /// - WASD moves on the **world XZ plane** relative to the camera's current
    ///   yaw, ignoring pitch tilt.
    /// - `Space` jumps when [`Player::on_ground`] is `true`.
    /// - Gravity accumulates in [`Player::vertical_velocity`] each frame, while
    ///   the window is focused and its cursor captured; without that the
    ///   player does not fall (see [`player_move`]).
    /// - Mouse yaw rotates the entity around the **world Y axis** (player stays
    ///   upright); pitch rotates the view up/down and is clamped to ±89°.
    /// - Q/E roll is disabled.
    Grounded {
        /// Downward acceleration in world units per second squared.
        ///
        /// Applied every frame as `vertical_velocity -= gravity * dt`.
        /// Typical value: `20.0`.
        gravity: f32,
        /// Upward velocity impulse applied when the player jumps.
        ///
        /// Assigned to [`Player::vertical_velocity`] on the frame `Space` is
        /// pressed while [`Player::on_ground`] is `true`.  Typical value: `8.0`.
        jump_speed: f32,
    },
}

impl Default for PlayerMode {
    fn default() -> Self {
        PlayerMode::Grounded {
            gravity: 20.0,
            jump_speed: 8.0,
        }
    }
}

// ─── Physics constants ────────────────────────────────────────────────────────

/// Radius of the player's collision capsule in world units (≈ 0.6 voxels).
///
/// Each hemispherical end cap of the capsule has this radius. The value keeps
/// the player from clipping single-voxel corners while still fitting through
/// one-voxel-wide gaps when combined with [`PLAYER_HALF_HEIGHT`].
pub const PLAYER_RADIUS: f32 = 0.6;

/// Half-height of the capsule's cylindrical spine in world units (≈ 1.8 voxels).
///
/// The spine runs along the player's local Y axis between offsets
/// `−PLAYER_HALF_HEIGHT` and `+PLAYER_HALF_HEIGHT` from the entity origin.
/// The total capsule height is `2 × (PLAYER_HALF_HEIGHT + PLAYER_RADIUS)` ≈ 4.8
/// world units. In 6DOF mode this axis rolls with the player's orientation.
pub const PLAYER_HALF_HEIGHT: f32 = 1.8;

/// Half-height of the capsule when crouching (≈ 60% of normal).
///
/// Reduces the total capsule height enough to let the player pass through
/// gaps that are one voxel tall. Used by [`player_resolve_collision`] when
/// [`Player::crouching`] is `true` in [`PlayerMode::Grounded`] mode.
pub const CROUCH_HALF_HEIGHT: f32 = PLAYER_HALF_HEIGHT * 0.6;

/// Speed multiplier applied to horizontal movement while sprinting.
///
/// Active in [`PlayerMode::Grounded`] when `Shift` is held and the player is
/// on solid ground. Crouch takes priority — if both are held this multiplier
/// is not applied. See [`player_move`] and [`PlayerCrouching`].
pub const SPRINT_MULTIPLIER: f32 = 1.6;

/// Lerp factor applied when the player is accelerating.
const ACCEL: f32 = 12.0;

/// Lerp factor applied when the player is decelerating (no input).
const DECEL: f32 = 7.0;

/// How quickly the player reaches and loses speed, and when a collision counts
/// as an impact.
///
/// [`PlayerPlugin`] initializes this resource with the defaults. Insert your
/// own value to tune the feel of movement:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
///     .insert_resource(PlayerMovementConfig {
///         acceleration: 4.0, // slower to reach speed
///         deceleration: 2.0, // longer coast
///         ..default()
///     });
/// ```
///
/// Each frame the velocity moves toward its target by
/// `min(rate * dt, 1.0)` of the remaining difference, so a higher rate means a
/// snappier response. The values are read every frame.
///
/// [`player_move`] and [`player_resolve_collision`] also run without this
/// resource (a game registering them by hand) and then use the defaults.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct PlayerMovementConfig {
    /// Rate at which velocity approaches the target while a movement key is
    /// held. Default [`PlayerMovementConfig::DEFAULT_ACCELERATION`]. A
    /// negative or non-finite value falls back to the default.
    pub acceleration: f32,
    /// Rate at which velocity approaches zero with no movement input. In
    /// grounded mode it is further scaled by the surface friction. Default
    /// [`PlayerMovementConfig::DEFAULT_DECELERATION`]. A negative or
    /// non-finite value falls back to the default.
    pub deceleration: f32,
    /// Speed into a surface, in world units per second, above which a
    /// collision emits [`PlayerImpact`]. `f32::INFINITY` disables the message.
    /// Default [`PlayerMovementConfig::DEFAULT_IMPACT_SPEED_THRESHOLD`].
    pub impact_speed_threshold: f32,
    /// When `true`, [`player_move`] does not move the player into a volume
    /// where a chunk is not loaded yet (see [`player_chunks_loaded`]). The
    /// player stays in place for that frame and moves again once the chunks
    /// arrive. Default `false`: a chunk that is not loaded is empty space.
    ///
    /// Turn it on for a player that can outrun chunk loading, such as free
    /// flight over terrain generated in the background. It needs a chunk
    /// source that loads every requested chunk, like `GeneratorPlugin`; a
    /// chunk that never loads would hold the player forever.
    pub wait_for_chunks: bool,
}

impl PlayerMovementConfig {
    /// Default [`acceleration`](Self::acceleration).
    pub const DEFAULT_ACCELERATION: f32 = ACCEL;
    /// Default [`deceleration`](Self::deceleration).
    pub const DEFAULT_DECELERATION: f32 = DECEL;
    /// Default [`impact_speed_threshold`](Self::impact_speed_threshold).
    pub const DEFAULT_IMPACT_SPEED_THRESHOLD: f32 = 1.0;

    fn acceleration_rate(config: Option<&Self>) -> f32 {
        config
            .map(|c| c.acceleration)
            .filter(|rate| rate.is_finite() && *rate >= 0.0)
            .unwrap_or(Self::DEFAULT_ACCELERATION)
    }

    fn deceleration_rate(config: Option<&Self>) -> f32 {
        config
            .map(|c| c.deceleration)
            .filter(|rate| rate.is_finite() && *rate >= 0.0)
            .unwrap_or(Self::DEFAULT_DECELERATION)
    }

    fn impact_threshold(config: Option<&Self>) -> f32 {
        config
            .map(|c| c.impact_speed_threshold)
            .unwrap_or(Self::DEFAULT_IMPACT_SPEED_THRESHOLD)
    }
}

impl Default for PlayerMovementConfig {
    fn default() -> Self {
        Self {
            acceleration: Self::DEFAULT_ACCELERATION,
            deceleration: Self::DEFAULT_DECELERATION,
            impact_speed_threshold: Self::DEFAULT_IMPACT_SPEED_THRESHOLD,
            wait_for_chunks: false,
        }
    }
}

/// Emitted by [`player_resolve_collision`] when the player runs into terrain.
///
/// One message is written when the speed into the surface rises above
/// [`PlayerMovementConfig::impact_speed_threshold`]. Staying pressed against
/// the same surface does not repeat it; the speed has to drop below the
/// threshold (or contact has to end) before another impact is reported.
///
/// [`PlayerPlugin`] registers the message. Typical use is feedback scaled by
/// `speed`, such as a sound.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct PlayerImpact {
    /// Player position after the collision was resolved.
    pub position: Vec3,
    /// Unit vector pointing away from the surface that was hit.
    pub normal: Vec3,
    /// Speed into the surface at the moment of contact, in world units per
    /// second. Always above the configured threshold.
    pub speed: f32,
}

/// Internal mouse scale factor applied before the user-facing
/// [`Player::sensitivity`] multiplier.
///
/// Mouse deltas arrive in pixels (often `10+` per frame) so a raw multiplier of
/// `1.0` would spin the camera wildly. This constant converts pixels to a base
/// rad/px rate of about 0.17° per pixel, so that `sensitivity = 1.0` feels
/// "normal". Users scale around this via the Settings slider (10% → very slow,
/// 100% → default, above 100% would be faster but the slider caps there).
const MOUSE_SCALE: f32 = 0.003;

// ─── Snap roll types ─────────────────────────────────────────────────────────

/// Selects how Q/E roll input is applied in [`PlayerMode::FreeFlightSixDof`].
///
/// - [`RollMode::Continuous`] — roll while the key is held (original behavior).
/// - [`RollMode::Snap`] — each key press animates a snap rotation to the
///   next world-aligned up candidate (a signed world axis projected onto the
///   roll plane).
///
/// Configured by `PlayerMode::FreeFlightSixDof { roll_mode }`; defaults to
/// [`RollMode::Continuous`].
///
/// Ignored by [`PlayerMode::FreeFlightAnchored`]: in anchored flight Q/E switch
/// the anchor axis instead of rolling.
#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub enum RollMode {
    /// Roll continuously while Q/E is held (default, original behavior).
    #[default]
    Continuous,
    /// Snap-rotate to the next world-aligned up candidate per key press with
    /// easing animation (90° steps when forward is on a world axis).
    Snap,
}

/// Easing curve used by [`RollMode::Snap`] animations.
///
/// Each variant maps to a simple `f(t) -> f32` curve where `t ∈ [0, 1]`.
/// The default ([`EaseOutCubic`](SnapRollEasing::EaseOutCubic)) gives a snappy
/// start that decelerates smoothly.
#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub enum SnapRollEasing {
    /// `1 − (1 − t)³` — fast start, smooth deceleration (default).
    #[default]
    EaseOutCubic,
    /// `1 − (1 − t)⁴` — slightly slower deceleration than cubic.
    EaseOutQuart,
    /// `t² (3 − 2t)` — symmetric S-curve.
    Smoothstep,
    /// `t` — constant angular velocity.
    Linear,
}

/// Runtime state for an in-progress snap-roll animation.
///
/// Stored in [`Player::snap_anim`]. Created by [`start_or_retarget_snap`],
/// advanced each frame by [`advance_snap`], and cleared when `finished`.
///
/// Angles are *relative* to the orientation captured at press time: the
/// world-aligned candidate is resolved once by [`start_or_retarget_snap`]
/// (via [`world_lattice_angles`] / [`next_lattice_step`]) and baked into
/// `target_angle`; the animation then only applies angle differences through
/// `rotate_local_z`.
#[derive(Copy, Clone, Debug)]
pub(crate) struct SnapRollAnim {
    pub(crate) start_angle: f32,
    pub(crate) target_angle: f32,
    pub(crate) elapsed: f32,
    pub(crate) duration: f32,
    pub(crate) easing: SnapRollEasing,
    pub(crate) current_applied: f32,
}

/// Minimum squared projection length a world axis needs on the roll plane to
/// count as a lattice candidate in [`world_lattice_angles`]. Keeps an axis
/// only when it lies ~45° or more away from local Z, so the axis pair the
/// player is (roughly) looking along never yields near-degenerate up stops —
/// a mostly-axis-aligned view gives 4 candidates, while a diagonal view (all
/// axes at ~54.7°) keeps all 6. The constant is `0.49` rather than the exact
/// `sin²(45°) = 0.5`: on a perfect 45° edge-on view both axis families sit at
/// projection² ≈ 0.5 and float rounding could otherwise exclude BOTH,
/// breaking the ≥4-candidate invariant.
pub(crate) const SNAP_MIN_PROJ_SQ: f32 = 0.49;

/// Angular tolerance in radians within which the reference up already lies ON
/// a candidate; [`next_lattice_step`] skips that candidate so a press always
/// produces visible motion (EPS_ON rule).
pub(crate) const SNAP_EPS_ON: f32 = 1e-3;

// ─── Component ───────────────────────────────────────────────────────────────

/// State component that marks the player camera entity.
///
/// Attach this alongside [`Camera3d`] on a single entity. The camera entity
/// IS the player — there is no separate logical-player / camera hierarchy.
/// All player systems query for this component to locate the controlled entity.
///
/// Prefer constructing through [`PlayerConfig`] via [`spawn_player`] rather
/// than inserting [`Player`] directly, which also sets the initial transform and
/// projection from the resource.
///
/// # Default values
///
/// | Field         | Default  |
/// |---------------|----------|
/// | `speed`       | `4.0`    |
/// | `sensitivity` | `1.0`    |
/// | `roll_speed`  | `1.5`    |
/// | `velocity`    | `ZERO`   |
///
/// A player always has a [`StatSet`] (a required component): its health is
/// the stat [`PlayerConfig::health_stat`].
#[derive(Component, Debug, Clone)]
#[require(StatSet)]
pub struct Player {
    /// Maximum flight speed in world units per second. Clamped implicitly by
    /// the lerp target: actual speed never exceeds this value regardless of
    /// frame rate.
    pub speed: f32,
    /// Mouse sensitivity multiplier (dimensionless). `1.0` matches the default
    /// mouse feel set by the internal `MOUSE_SCALE` constant; lower
    /// values are slower, higher values are faster. The Settings slider exposes
    /// the range `0.10`–`1.00` (10%–100%) to the user.
    pub sensitivity: f32,
    /// Roll angular speed in radians per second applied while Q (roll left) or
    /// E (roll right) is held.
    pub roll_speed: f32,
    /// Current world-space velocity in world units per second. Smoothed each
    /// frame by [`player_move`] using an exponential lerp; do not set this
    /// directly unless you want to override the current momentum.
    pub velocity: Vec3,
    /// Movement mode, copied from [`PlayerConfig::mode`] on spawn.
    ///
    /// Determines which branch of [`player_look`], [`player_move`], and
    /// [`player_resolve_collision`] is executed each frame.
    pub mode: PlayerMode,
    /// Vertical velocity used in [`PlayerMode::Grounded`] mode.
    ///
    /// Gravity accumulates here each frame; a jump impulse sets it to
    /// [`PlayerMode::Grounded::jump_speed`]. Reset to `0.0` when the player
    /// lands (collision pushes upward).  Unused in [`PlayerMode::FreeFlightSixDof`].
    pub vertical_velocity: f32,
    /// Whether the player was on solid ground at the end of the last frame.
    ///
    /// Set to `true` by [`player_resolve_collision`] when a voxel collision
    /// produces an upward push; cleared to `false` at the start of each
    /// collision pass.  Gating jumps on this flag prevents infinite jumping.
    /// Unused in [`PlayerMode::FreeFlightSixDof`].
    pub on_ground: bool,
    /// Absolute landing speed (m/s) recorded when the player just touched ground.
    ///
    /// Set by [`player_resolve_collision`] on the first landing frame;
    /// zero at all other times. Read by [`player_fall_damage`] to compute
    /// and apply damage. Only meaningful in [`PlayerMode::Grounded`].
    pub(crate) impact_speed: f32,
    /// Accumulated seconds since the last footstep sound was emitted.
    ///
    /// Managed by [`player_footstep_system`]. Reset to `0.0` after each
    /// footstep; only meaningful in [`PlayerMode::Grounded`].
    pub(crate) footstep_timer: f32,
    /// Whether the initial chunk load has completed.
    ///
    /// Set to `false` on spawn; flipped to `true` in `player_resolve_collision`
    /// once the chunk at the player's feet is registered in [`ChunkManager`].
    /// While `false`, gravity is suppressed so the player does not fall through
    /// un-loaded terrain during world generation.
    pub(crate) world_loaded: bool,
    /// How far [`player_move`] moved the player this frame.
    ///
    /// Taken (and zeroed) by [`player_resolve_collision`], which resolves the
    /// collision along that path instead of only where it ends.
    pub(crate) frame_motion: Vec3,
    /// `true` until the player's first landing after spawn (or respawn).
    ///
    /// Skips fall-damage on that landing so a spawn point slightly above the
    /// terrain surface does not instantly kill the player.  Cleared on first
    /// contact with solid ground.
    pub(crate) spawn_immune: bool,
    /// Whether the player is currently sprinting.
    ///
    /// `true` when `Shift` is held in [`PlayerMode::Grounded`] with
    /// [`Player::on_ground`] `true`, and [`Player::crouching`] is `false`.
    /// Crouch takes priority: if both are held this is `false`.
    /// Always `false` in [`PlayerMode::FreeFlightSixDof`].
    pub sprinting: bool,
    /// Whether the player is currently crouching.
    ///
    /// `true` when `Ctrl` is held in [`PlayerMode::Grounded`] mode.
    /// Reduces the effective capsule half-height to [`CROUCH_HALF_HEIGHT`]
    /// and movement speed to 40% of base speed.
    /// Always `false` in [`PlayerMode::FreeFlightSixDof`].
    pub crouching: bool,
    /// Duration in seconds for a single snap-roll step animation (one hop to
    /// the next world-aligned up candidate).
    /// Only used when `roll_mode == RollMode::Snap`. **Default: `0.5`.**
    pub snap_roll_duration: f32,
    /// Easing curve for snap-roll animations.
    /// Only used when `roll_mode == RollMode::Snap`.
    pub snap_roll_easing: SnapRollEasing,
    /// Active snap-roll animation state (runtime-only, not persisted).
    pub(crate) snap_anim: Option<SnapRollAnim>,
    /// Current anchor axis for [`PlayerMode::FreeFlightAnchored`] look: always one of the
    /// 6 signed world axes. Yaw orbits this axis; pitch is clamped to ±89°
    /// from the plane perpendicular to it. Initialized on spawn to the signed
    /// world axis nearest the spawn orientation's up. Unused in
    /// [`PlayerMode::FreeFlightSixDof`].
    pub anchor_up: Vec3,
    /// Source signed world axis of an in-flight anchor switch, committed to
    /// [`Player::anchor_up`] when the animation finishes (runtime-only).
    pub(crate) pending_anchor: Option<Vec3>,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            speed: 4.0,
            sensitivity: 1.0,
            roll_speed: 1.5,
            velocity: Vec3::ZERO,
            mode: PlayerMode::default(),
            vertical_velocity: 0.0,
            on_ground: false,
            impact_speed: 0.0,
            footstep_timer: 0.0,
            world_loaded: false,
            frame_motion: Vec3::ZERO,
            spawn_immune: true,
            sprinting: false,
            crouching: false,
            snap_roll_duration: 0.5,
            snap_roll_easing: SnapRollEasing::EaseOutCubic,
            snap_anim: None,
            anchor_up: Vec3::Y,
            pending_anchor: None,
        }
    }
}

// ─── Configuration resource ───────────────────────────────────────────────────

/// Startup configuration for [`spawn_player`].
///
/// Insert this resource before [`PlayerPlugin`] (or before the `Startup`
/// schedule runs) to override any default. Fields are consumed once by
/// [`spawn_player`]; changing the resource after spawn has no effect.
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::player::PlayerConfig;
///
/// App::new()
///     .insert_resource(PlayerConfig {
///         spawn_position: Vec3::new(0.0, 50.0, 150.0),
///         speed: 8.0,
///         fov_degrees: 80.0,
///         ..Default::default()
///     });
/// ```
///
/// # Default values
///
/// | Field           | Default                   |
/// |-----------------|---------------------------|
/// | `spawn_position`| `(0.0, 0.0, 30.0)`        |
/// | `speed`         | `4.0` wu/s                |
/// | `sensitivity`   | `1.0` (unitless multiplier) |
/// | `roll_speed`    | `1.5` rad/s               |
/// | `look_at`       | `Vec3::ZERO`              |
/// | `fov_degrees`   | `90.0`                    |
#[derive(Resource, Debug, Clone)]
pub struct PlayerConfig {
    /// World-space position at which the player entity is spawned.
    pub spawn_position: Vec3,
    /// Maximum flight speed in world units per second. Copied into
    /// [`Player::speed`] on spawn.
    pub speed: f32,
    /// Mouse sensitivity multiplier (dimensionless). Copied into
    /// [`Player::sensitivity`] on spawn. `1.0` = default "Minecraft-like" feel;
    /// see `MOUSE_SCALE` for the underlying rad/px rate.
    pub sensitivity: f32,
    /// Roll angular speed in radians per second. Copied into
    /// [`Player::roll_speed`] on spawn.
    pub roll_speed: f32,
    /// World-space point the camera looks toward immediately after spawning.
    /// Only affects the initial orientation; the player can look anywhere
    /// afterwards via mouse input.
    pub look_at: Vec3,
    /// Vertical field-of-view in degrees. Valid range: `50.0`–`120.0`.
    /// Converted to radians and stored in the [`PerspectiveProjection`] on
    /// spawn; runtime changes must be made directly on the [`Projection`]
    /// component (e.g., via the Settings menu).
    pub fov_degrees: f32,
    /// Movement model used by the player systems.
    ///
    /// Defaults to [`PlayerMode::Grounded`] (gravity 20, jump speed 8). Set
    /// [`PlayerMode::FreeFlightSixDof`] or [`PlayerMode::FreeFlightAnchored`]
    /// for free flight.
    pub mode: PlayerMode,
    /// Duration in seconds for a single snap-roll step animation (one hop to
    /// the next world-aligned up candidate).
    /// Copied into [`Player::snap_roll_duration`] on spawn. **Default: `0.5`.**
    pub snap_roll_duration_secs: f32,
    /// Easing curve for snap-roll animations.
    /// Copied into [`Player::snap_roll_easing`] on spawn.
    pub snap_roll_easing: SnapRollEasing,
    /// Id of the stat in the player's [`StatSet`] that is its health.
    /// [`PlayerPlugin`] registers [`default_health_stat`] under it when the
    /// game has not registered one. **Default: `"health"`.**
    pub health_stat: StatId,
    /// Landing speed (units per second) below which a fall deals no damage;
    /// above it each unit per second deals 2 points. **Default: `10.0`.**
    pub fall_safe_speed: f32,
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self {
            spawn_position: Vec3::new(0.0, 0.0, 30.0),
            speed: 4.0,
            sensitivity: 1.0,
            roll_speed: 1.5,
            look_at: Vec3::ZERO,
            fov_degrees: 90.0,
            mode: PlayerMode::default(),
            snap_roll_duration_secs: 0.5,
            snap_roll_easing: SnapRollEasing::EaseOutCubic,
            health_stat: StatId::new("health"),
            fall_safe_speed: 10.0,
        }
    }
}

// ─── Systems ──────────────────────────────────────────────────────────────────

/// Spawns the player camera entity configured by [`PlayerConfig`].
///
/// This system is **idempotent**: if a [`Player`] entity already exists in the
/// world it returns immediately without spawning a second one. This makes it
/// safe to register on `Startup` even when transitioning through `AppState`
/// variants that re-enter the startup flow.
///
/// Leaves the cursor free. A focused left click through [`player_cursor_system`]
/// activates native player input; pointer capture never grants keyboard focus.
///
/// Writes the spawn position to [`ViewerPosition`] when that resource exists,
/// so the world streams around the player before the first input.
pub fn spawn_player(
    mut commands: Commands,
    config: Res<PlayerConfig>,
    existing: Query<(), With<Player>>,
    spawn_point: Option<ResMut<PlayerSpawnPoint>>,
    viewer: Option<ResMut<ViewerPosition>>,
) {
    if !existing.is_empty() {
        return;
    }

    // Stream the world around the spawn from the first frame, before any
    // input makes the player move.
    if let Some(mut viewer) = viewer {
        viewer.position = config.spawn_position;
    }

    // Sync the spawn point with the configured spawn so respawn lands in the right place.
    if let Some(mut spawn_point) = spawn_point {
        spawn_point.0 = config.spawn_position;
    }

    let spawn = config.spawn_position;
    let look_at = config.look_at;
    let fov = config.fov_degrees.to_radians();
    let mode = config.mode.clone();

    // Build the transform first so the anchor axis can be derived from the
    // actual spawn orientation.
    let transform = Transform::from_translation(spawn).looking_at(look_at, Vec3::Y);

    commands.spawn((
        Player {
            speed: config.speed,
            sensitivity: config.sensitivity,
            roll_speed: config.roll_speed,
            velocity: Vec3::ZERO,
            mode,
            vertical_velocity: 0.0,
            on_ground: false,
            impact_speed: 0.0,
            footstep_timer: 0.0,
            world_loaded: false,
            frame_motion: Vec3::ZERO,
            spawn_immune: true,
            sprinting: false,
            crouching: false,
            snap_roll_duration: config.snap_roll_duration_secs,
            snap_roll_easing: config.snap_roll_easing,
            snap_anim: None,
            anchor_up: nearest_world_axis(*transform.up()),
            pending_anchor: None,
        },
        Camera3d::default(),
        crate::world::InteractionCamera,
        Projection::Perspective(PerspectiveProjection { fov, ..default() }),
        transform,
    ));
}

// ─── Snap roll helpers ──────────────────────────────────────────────────────

pub(crate) fn apply_easing(t: f32, easing: SnapRollEasing) -> f32 {
    match easing {
        SnapRollEasing::EaseOutCubic => 1.0 - (1.0 - t).powi(3),
        SnapRollEasing::EaseOutQuart => 1.0 - (1.0 - t).powi(4),
        SnapRollEasing::Smoothstep => t * t * (3.0 - 2.0 * t),
        SnapRollEasing::Linear => t,
    }
}

/// The 6 signed world axes in canonical order.
///
/// The order is load-bearing: it is the candidate iteration order of
/// [`world_lattice_candidates`] and the deterministic tie-break sequence of
/// [`nearest_world_axis`] (first-in-order wins).
pub(crate) const AXES: [Vec3; 6] = [
    Vec3::X,
    Vec3::NEG_X,
    Vec3::Y,
    Vec3::NEG_Y,
    Vec3::Z,
    Vec3::NEG_Z,
];

/// Like [`world_lattice_angles`] but returns `(angle δ, SOURCE signed world
/// axis)` per surviving candidate.
///
/// The candidate set is the 6 signed world axes ([`AXES`]) projected onto
/// the plane perpendicular to `local_z` and normalized. Axes whose projection
/// has length² < [`SNAP_MIN_PROJ_SQ`] are excluded — an axis within 45° of
/// the roll axis is "the one you are looking along" and would yield a
/// perceptually arbitrary up stop (at least 4 candidates always survive).
/// Each angle is `δ = atan2(cross(up, c) · local_z, up · c)` — the
/// [`Transform::rotate_local_z`] convention, so δ feeds it unmodified.
pub(crate) fn world_lattice_candidates(local_z: Vec3, up: Vec3) -> Vec<(f32, Vec3)> {
    let mut candidates = Vec::with_capacity(6);
    for axis in AXES {
        let proj = axis - axis.dot(local_z) * local_z;
        if proj.length_squared() < SNAP_MIN_PROJ_SQ {
            continue;
        }
        let c = proj.normalize();
        candidates.push((up.cross(c).dot(local_z).atan2(up.dot(c)), axis));
    }
    candidates
}

/// Signed roll angles δ ∈ (−π, π] from `up` to each surviving world-axis
/// candidate around the roll axis `local_z` (Bevy's BACK vector).
///
/// Thin wrapper over [`world_lattice_candidates`] that drops each candidate's
/// source axis — see that function for the lattice rule.
pub(crate) fn world_lattice_angles(local_z: Vec3, up: Vec3) -> Vec<f32> {
    world_lattice_candidates(local_z, up)
        .into_iter()
        .map(|(a, _)| a)
        .collect()
}

/// Next lattice step in press direction `dir` (+1 = Q / CCW, −1 = E / CW).
///
/// dir > 0 → min over `{δ > SNAP_EPS_ON ? δ : δ + TAU}`;
/// dir < 0 → max over `{δ < −SNAP_EPS_ON ? δ : δ − TAU}`.
/// Candidates within [`SNAP_EPS_ON`] of the reference up wrap a full turn
/// (EPS_ON rule), so the result is always a nonzero signed angle.
pub(crate) fn next_lattice_step(angles: &[f32], dir: i32) -> f32 {
    use std::f32::consts::TAU;
    if dir > 0 {
        angles
            .iter()
            .map(|&d| if d > SNAP_EPS_ON { d } else { d + TAU })
            .fold(f32::INFINITY, f32::min)
    } else {
        angles
            .iter()
            .map(|&d| if d < -SNAP_EPS_ON { d } else { d - TAU })
            .fold(f32::NEG_INFINITY, f32::max)
    }
}

/// Mirror of [`next_lattice_step`] carrying each candidate's source axis:
/// same [`SNAP_EPS_ON`] wrap, min (dir > 0) / max (dir < 0) by wrapped angle.
/// Returns the wrapped angle together with the winning candidate's SOURCE
/// signed world axis.
///
/// The caller guarantees a non-empty slice (the [`SNAP_MIN_PROJ_SQ`]
/// ≥4-candidate invariant); panics otherwise rather than returning garbage.
pub(crate) fn next_lattice_candidate(cands: &[(f32, Vec3)], dir: i32) -> (f32, Vec3) {
    use std::f32::consts::TAU;
    assert!(
        !cands.is_empty(),
        "next_lattice_candidate: empty candidate slice — SNAP_MIN_PROJ_SQ \
         guarantees at least 4 lattice candidates"
    );
    if dir > 0 {
        cands
            .iter()
            .map(|&(d, axis)| (if d > SNAP_EPS_ON { d } else { d + TAU }, axis))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
    } else {
        cands
            .iter()
            .map(|&(d, axis)| (if d < -SNAP_EPS_ON { d } else { d - TAU }, axis))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
    }
}

/// Builds (or retargets) a snap-roll animation toward the next world-aligned
/// up candidate in press direction `dir`.
///
/// `local_z` / `up` are `*transform.local_z()` / `*transform.up()` at press
/// time. Every press resolves through one primitive — "next candidate in
/// direction `dir` from a reference up" ([`world_lattice_angles`] +
/// [`next_lattice_step`]):
///
/// - **Fresh press** — reference = `up`; the animation starts at `0.0`
///   toward the first step.
/// - **Same direction mid-animation** — reference = the in-flight target up
///   (`up` advanced by the not-yet-applied residual; exact because
///   `up ⊥ local_z`); retargets one candidate further, resuming from the
///   currently applied angle.
/// - **Opposite direction mid-animation** — reference = `up`; reverses to
///   the nearest candidate behind, resuming from the currently applied angle.
///
/// The target is fixed here at press time and never re-resolved mid-flight.
/// Angles stay relative: [`advance_snap`] applies only differences via
/// `rotate_local_z`, so the animation lands exactly on the world candidate
/// computed from `local_z` / `up`.
pub(crate) fn start_or_retarget_snap(
    existing: Option<SnapRollAnim>,
    local_z: Vec3,
    up: Vec3,
    dir: i32,
    duration: f32,
    easing: SnapRollEasing,
) -> SnapRollAnim {
    match existing {
        None => {
            let step = next_lattice_step(&world_lattice_angles(local_z, up), dir);
            SnapRollAnim {
                start_angle: 0.0,
                target_angle: step,
                elapsed: 0.0,
                duration,
                easing,
                current_applied: 0.0,
            }
        }
        Some(anim) => {
            let same_dir = (dir > 0 && anim.target_angle > anim.start_angle)
                || (dir < 0 && anim.target_angle < anim.start_angle);

            if same_dir {
                // Reference = in-flight target up: advance `up` by the
                // not-yet-applied residual, then extend one candidate further.
                let residual = anim.target_angle - anim.current_applied;
                let ref_up = Quat::from_axis_angle(local_z, residual) * up;
                let step = next_lattice_step(&world_lattice_angles(local_z, ref_up), dir);
                SnapRollAnim {
                    start_angle: anim.current_applied,
                    target_angle: anim.target_angle + step,
                    elapsed: 0.0,
                    duration,
                    easing,
                    current_applied: anim.current_applied,
                }
            } else {
                // Opposite direction: nearest candidate behind current up.
                let step = next_lattice_step(&world_lattice_angles(local_z, up), dir);
                SnapRollAnim {
                    start_angle: anim.current_applied,
                    target_angle: anim.current_applied + step,
                    elapsed: 0.0,
                    duration,
                    easing,
                    current_applied: anim.current_applied,
                }
            }
        }
    }
}

/// The reference up [`start_or_retarget_snap`] resolves candidates from,
/// replicated as a pure helper so the Anchored arm can compute the SOURCE
/// axis of the exact candidate the animation will land on:
///
/// - Same direction mid-animation → `up` advanced by the not-yet-applied
///   residual (`Quat::from_axis_angle(local_z, target − applied) * up`).
/// - Fresh press or opposite direction → `up` unchanged.
pub(crate) fn snap_reference_up(
    existing: Option<SnapRollAnim>,
    local_z: Vec3,
    up: Vec3,
    dir: i32,
) -> Vec3 {
    match existing {
        Some(anim) => {
            let same_dir = (dir > 0 && anim.target_angle > anim.start_angle)
                || (dir < 0 && anim.target_angle < anim.start_angle);
            if same_dir {
                let residual = anim.target_angle - anim.current_applied;
                Quat::from_axis_angle(local_z, residual) * up
            } else {
                up
            }
        }
        None => up,
    }
}

/// Clamps a pitch delta so `asin(forward · anchor_up)` stays within ±89°.
///
/// `pitch = asin(clamp(forward · anchor_up, −1, 1))`; returns
/// `clamp(pitch + pitch_d, ±89°) − pitch`. The clamp-then-subtract form gives
/// exact truncation at the poles for free: at the limit, outward deltas
/// return 0 while inward deltas pass through. Pure and NaN-free (the dot is
/// clamped to asin's domain).
pub(crate) fn clamp_pitch_delta(forward: Vec3, anchor_up: Vec3, pitch_d: f32) -> f32 {
    let limit = 89_f32.to_radians();
    let pitch = forward.dot(anchor_up).clamp(-1.0, 1.0).asin();
    (pitch + pitch_d).clamp(-limit, limit) - pitch
}

/// Signed world axis with the maximum dot product against `v`.
///
/// Iterates [`AXES`] in canonical order keeping the max with strict `>`, so
/// ties break deterministically toward the first axis in the order
/// `[X, NEG_X, Y, NEG_Y, Z, NEG_Z]`. Used to initialize
/// [`Player::anchor_up`] at spawn.
pub(crate) fn nearest_world_axis(v: Vec3) -> Vec3 {
    let mut best = AXES[0];
    let mut best_dot = v.dot(AXES[0]);
    for axis in AXES.into_iter().skip(1) {
        let d = v.dot(axis);
        if d > best_dot {
            best = axis;
            best_dot = d;
        }
    }
    best
}

pub(crate) fn advance_snap(anim: &mut SnapRollAnim, dt: f32) -> (f32, bool) {
    anim.elapsed += dt;
    let t = (anim.elapsed / anim.duration).clamp(0.0, 1.0);
    let eased = apply_easing(t, anim.easing);
    let total = anim.start_angle + (anim.target_angle - anim.start_angle) * eased;
    let delta = total - anim.current_applied;
    anim.current_applied = total;
    let finished = anim.elapsed >= anim.duration;
    if finished {
        // Snap exactly to target to avoid FP residue
        let correction = anim.target_angle - anim.current_applied;
        anim.current_applied = anim.target_angle;
        return (delta + correction, true);
    }
    (delta, false)
}

/// Updates the player orientation from mouse movement and Q/E roll keys.
///
/// Implements **true 6DOF rotation** with no pitch clamp. Each axis rotates
/// around the entity's *local* frame:
///
/// - Mouse X → `rotate_local_y` (yaw relative to current up)
/// - Mouse Y → `rotate_local_x` (pitch relative to current right)
/// - Q / E   → `rotate_local_z` (roll at [`Player::roll_speed`] rad/s)
///
/// Rotating in local space means all three axes compose correctly regardless
/// of the accumulated orientation — the player can pitch past vertical, roll
/// upside-down, and continue steering intuitively without gimbal lock.
///
/// All [`MouseMotion`] events for the frame are accumulated into a single
/// delta before applying rotation, preventing inter-frame jitter at high
/// polling rates.
pub fn player_look(
    mut query: Query<(&mut Player, &mut Transform)>,
    mut mouse_motion: MessageReader<MouseMotion>,
    input: crate::world::ActionInput,
    time: Res<Time>,
    windows: Query<(&Window, &CursorOptions), With<PrimaryWindow>>,
) {
    if !player_input_active(windows) {
        mouse_motion.clear();
        return;
    }
    let Ok((mut player, mut transform)) = query.single_mut() else {
        return;
    };

    // Accumulate mouse delta for this frame.
    let mut delta = Vec2::ZERO;
    for event in mouse_motion.read() {
        delta += event.delta;
    }

    match &player.mode {
        PlayerMode::FreeFlightSixDof { roll_mode } => {
            if delta != Vec2::ZERO {
                let yaw_d = -delta.x * MOUSE_SCALE * player.sensitivity;
                let pitch_d = -delta.y * MOUSE_SCALE * player.sensitivity;
                // Rotate around LOCAL axes — preserves 6DOF orientation.
                transform.rotate_local_y(yaw_d);
                transform.rotate_local_x(pitch_d);
            }

            // Q / E roll.
            match roll_mode {
                RollMode::Continuous => {
                    let mut roll = 0.0_f32;
                    if input.pressed(InputAction::RollLeft) {
                        roll += 1.0;
                    }
                    if input.pressed(InputAction::RollRight) {
                        roll -= 1.0;
                    }
                    if roll != 0.0 {
                        transform.rotate_local_z(roll * player.roll_speed * time.delta_secs());
                    }
                }
                RollMode::Snap => {
                    if input.just_pressed(InputAction::RollLeft) {
                        player.snap_anim = Some(start_or_retarget_snap(
                            player.snap_anim,
                            *transform.local_z(),
                            *transform.up(),
                            1,
                            player.snap_roll_duration,
                            player.snap_roll_easing,
                        ));
                    }
                    if input.just_pressed(InputAction::RollRight) {
                        player.snap_anim = Some(start_or_retarget_snap(
                            player.snap_anim,
                            *transform.local_z(),
                            *transform.up(),
                            -1,
                            player.snap_roll_duration,
                            player.snap_roll_easing,
                        ));
                    }
                    if let Some(ref mut anim) = player.snap_anim {
                        let (delta, finished) = advance_snap(anim, time.delta_secs());
                        transform.rotate_local_z(delta);
                        if finished {
                            player.snap_anim = None;
                        }
                    }
                }
            }
        }
        PlayerMode::FreeFlightAnchored => {
            if delta != Vec2::ZERO {
                let yaw_d = -delta.x * MOUSE_SCALE * player.sensitivity;
                let pitch_d = -delta.y * MOUSE_SCALE * player.sensitivity;
                // Yaw: WORLD-space rotation around the anchor axis. While a
                // switch animation runs this is still the OLD anchor —
                // pending_anchor is only committed on finish.
                transform.rotate(Quat::from_axis_angle(player.anchor_up, yaw_d));
                // Pitch: local-X rotation, clamped so the elevation against
                // the anchor stays within ±89°.
                let clamped = clamp_pitch_delta(*transform.forward(), player.anchor_up, pitch_d);
                transform.rotate_local_x(clamped);
            }

            // Q / E: switch the anchor to the next lattice candidate
            // (RollMode is ignored in Anchored look).
            if input.just_pressed(InputAction::RollLeft) {
                let local_z = *transform.local_z();
                let up = *transform.up();
                let ref_up = snap_reference_up(player.snap_anim, local_z, up, 1);
                let (_, axis) =
                    next_lattice_candidate(&world_lattice_candidates(local_z, ref_up), 1);
                player.pending_anchor = Some(axis);
                player.snap_anim = Some(start_or_retarget_snap(
                    player.snap_anim,
                    local_z,
                    up,
                    1,
                    player.snap_roll_duration,
                    player.snap_roll_easing,
                ));
            }
            if input.just_pressed(InputAction::RollRight) {
                let local_z = *transform.local_z();
                let up = *transform.up();
                let ref_up = snap_reference_up(player.snap_anim, local_z, up, -1);
                let (_, axis) =
                    next_lattice_candidate(&world_lattice_candidates(local_z, ref_up), -1);
                player.pending_anchor = Some(axis);
                player.snap_anim = Some(start_or_retarget_snap(
                    player.snap_anim,
                    local_z,
                    up,
                    -1,
                    player.snap_roll_duration,
                    player.snap_roll_easing,
                ));
            }
            if let Some(ref mut anim) = player.snap_anim {
                let (delta, finished) = advance_snap(anim, time.delta_secs());
                transform.rotate_local_z(delta);
                if finished {
                    // Commit the pure signed world axis, then renormalize
                    // the frame: look_to preserves forward and snaps
                    // screen-up onto the new anchor's projection, absorbing
                    // any roll accumulated vs. the new axis mid-animation.
                    if let Some(anchor) = player.pending_anchor.take() {
                        player.anchor_up = anchor;
                    }
                    let fwd = *transform.forward();
                    transform.look_to(fwd, player.anchor_up);
                    player.snap_anim = None;
                }
            }
        }
        PlayerMode::Grounded { .. } => {
            if delta != Vec2::ZERO {
                let yaw_d = -delta.x * MOUSE_SCALE * player.sensitivity;
                let pitch_d = -delta.y * MOUSE_SCALE * player.sensitivity;

                // Yaw: rotate around WORLD Y so the player stays upright.
                transform.rotate_y(yaw_d);

                // Pitch: decompose current rotation, apply clamped pitch.
                let (yaw, pitch, _roll) = transform.rotation.to_euler(EulerRot::YXZ);
                let new_pitch = (pitch + pitch_d).clamp(-89_f32.to_radians(), 89_f32.to_radians());
                transform.rotation = Quat::from_euler(EulerRot::YXZ, yaw, new_pitch, 0.0);
            }
            // No roll in grounded mode.
        }
    }
}

/// Translates the player based on keyboard input and updates [`ViewerPosition`].
///
/// Movement axes are derived from the current entity rotation, so all six
/// directions (forward, back, left, right, up, down) are always relative to
/// wherever the player is currently looking — including after roll and pitch.
///
/// **Velocity smoothing** uses exponential lerp clamped to `[0, 1]`:
///
/// ```text
/// factor = if moving { acceleration } else { deceleration }  // PlayerMovementConfig
/// velocity = lerp(velocity, target, (factor * dt).min(1.0))
/// ```
///
/// This is frame-rate-independent for reasonable frame times and produces a
/// snappy start with a natural coast-to-stop deceleration.
///
/// With [`PlayerMovementConfig::wait_for_chunks`] the translation of a frame
/// is dropped when it would put the player where a chunk is not loaded yet.
///
/// While [`player_input_active`] is false (the primary window is not focused,
/// or its cursor is not captured) the system clears the velocity and does
/// nothing else. That includes gravity: a [`PlayerMode::Grounded`] player in
/// the air stays where it is until the window owns the input again.
///
/// After translating the entity, the system writes the new world position to
/// [`ViewerPosition`] so the chunk streaming system can load/unload chunks
/// around the player without querying the player transform directly.
pub fn player_move<V: VoxelType>(
    mut query: Query<(&mut Player, &mut Transform)>,
    input: crate::world::ActionInput,
    time: Res<Time>,
    mut viewer: ResMut<ViewerPosition>,
    manager: Res<ChunkManager>,
    chunks: Query<&Chunk<V>>,
    mut crouch_res: ResMut<PlayerCrouching>,
    modifiers: Option<Res<PlayerModifiers>>,
    windows: Query<(&Window, &CursorOptions), With<PrimaryWindow>>,
    movement: Option<Res<PlayerMovementConfig>>,
) {
    let Ok((mut player, mut transform)) = query.single_mut() else {
        return;
    };

    player.frame_motion = Vec3::ZERO;
    if !player_input_active(windows) {
        player.velocity = Vec3::ZERO;
        return;
    }
    let dt = time.delta_secs();
    let accel = PlayerMovementConfig::acceleration_rate(movement.as_deref());
    let decel = PlayerMovementConfig::deceleration_rate(movement.as_deref());
    let wait_for_chunks = movement.as_deref().is_some_and(|m| m.wait_for_chunks);
    let start = transform.translation;

    match player.mode.clone() {
        PlayerMode::FreeFlightSixDof { .. } | PlayerMode::FreeFlightAnchored => {
            // Sprint/crouch are not applicable in FreeFlight.
            player.sprinting = false;
            player.crouching = false;
            crouch_res.0 = false;

            // Local-space axes — full 6DOF.
            let forward = transform.rotation * Vec3::NEG_Z;
            let right = transform.rotation * Vec3::X;
            let up = transform.rotation * Vec3::Y;

            let mut direction = Vec3::ZERO;
            if input.pressed(InputAction::MoveForward) {
                direction += forward;
            }
            if input.pressed(InputAction::MoveBackward) {
                direction -= forward;
            }
            if input.pressed(InputAction::MoveLeft) {
                direction -= right;
            }
            if input.pressed(InputAction::MoveRight) {
                direction += right;
            }
            if input.pressed(InputAction::Ascend) {
                direction += up;
            }
            if input.pressed(InputAction::Descend) {
                direction -= up;
            }

            let target = if direction != Vec3::ZERO {
                direction.normalize() * player.speed
            } else {
                Vec3::ZERO
            };

            let factor = if direction != Vec3::ZERO {
                accel
            } else {
                decel
            };
            player.velocity = player.velocity.lerp(target, (factor * dt).min(1.0));
            transform.translation += player.velocity * dt;
        }
        PlayerMode::Grounded {
            gravity,
            jump_speed,
        } => {
            // Horizontal movement on XZ using yaw-only orientation.
            let yaw = transform.rotation.to_euler(EulerRot::YXZ).0;
            let forward = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
            let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());

            let mut h_dir = Vec3::ZERO;
            if input.pressed(InputAction::MoveForward) {
                h_dir += forward;
            }
            if input.pressed(InputAction::MoveBackward) {
                h_dir -= forward;
            }
            if input.pressed(InputAction::MoveLeft) {
                h_dir -= right;
            }
            if input.pressed(InputAction::MoveRight) {
                h_dir += right;
            }

            // Sprint (Shift by default) and crouch (Ctrl) speed multipliers.
            // Crouch takes priority over sprint if both are held.
            // Sprint only activates when on solid ground (no air-sprinting).
            let crouching = input.pressed(InputAction::Crouch);
            let sprinting = !crouching && player.on_ground && input.pressed(InputAction::Sprint);
            player.crouching = crouching;
            player.sprinting = sprinting;
            crouch_res.0 = crouching;
            let speed_mult = if crouching {
                0.5
            } else if sprinting {
                SPRINT_MULTIPLIER
            } else {
                1.0
            };

            // Sample the block under the player's feet to get movement modifiers.
            let foot_pos = transform.translation - Vec3::Y * (PLAYER_HALF_HEIGHT + 0.3);
            let modifier = get_voxel_at::<V>(foot_pos, &manager, &chunks)
                .map(|v| v.movement_modifier())
                .unwrap_or_default();

            let game = modifiers.as_deref().copied().unwrap_or_default();
            let effect_speed = game.speed;
            let h_target = if h_dir != Vec3::ZERO {
                h_dir.normalize() * player.speed * speed_mult * modifier.speed_mult * effect_speed
            } else {
                Vec3::ZERO
            };

            let effective_decel = decel * modifier.friction_mult;
            let factor = if h_dir != Vec3::ZERO {
                accel
            } else {
                effective_decel
            };
            player.velocity = player.velocity.lerp(h_target, (factor * dt).min(1.0));

            // Freeze gravity until the initial chunk load completes so the
            // player does not fall through un-loaded terrain on startup.
            if !player.world_loaded {
                player.vertical_velocity = 0.0;
                transform.translation += player.velocity * dt;
                if wait_for_chunks && !player_chunks_loaded(transform.translation, &manager) {
                    transform.translation = start;
                }
                player.frame_motion = transform.translation - start;
                viewer.position = transform.translation;
                return;
            }

            // Jump impulse (only when on the ground; disabled while crouching).
            if input.just_pressed(InputAction::Jump) && player.on_ground && !crouching {
                player.vertical_velocity = jump_speed * modifier.jump_mult * game.jump;
            }

            // Apply gravity.
            player.vertical_velocity -= gravity * modifier.gravity_mult * game.gravity * dt;

            // Water buoyancy: if the player's center voxel is transparent (e.g.
            // water), apply a gentle upward push each frame to make them float
            // toward the surface. The movement_modifier already reduces gravity
            // via gravity_mult; buoyancy adds a positive upward impulse.
            let center_voxel = get_voxel_at::<V>(transform.translation, &manager, &chunks);
            if center_voxel.map(|v| v.alpha() < 1.0).unwrap_or(false) {
                player.vertical_velocity += jump_speed * 0.3 * dt;
            }

            // Translate: horizontal from smoothed velocity + vertical from gravity.
            transform.translation += player.velocity * dt;
            transform.translation.y += player.vertical_velocity * dt;
        }
    }

    // Missing chunks are unknown, not empty: stay in place until they load.
    // The viewer stays on the player, which is what requests them.
    if wait_for_chunks && !player_chunks_loaded(transform.translation, &manager) {
        transform.translation = start;
        // Gravity must not pile up into one big fall while waiting.
        player.vertical_velocity = 0.0;
    }

    player.frame_motion = transform.translation - start;
    // Keep the streaming origin at the player position.
    viewer.position = transform.translation;
}

/// Resolves capsule-vs-voxel AABB collisions and repositions the player.
///
/// The collision shape is a capsule whose spine runs along the player's **local
/// Y axis** between `±PLAYER_HALF_HEIGHT`. Because the spine follows the
/// entity rotation, roll and pitch do not break collision detection — the
/// capsule tilts with the player.
///
/// **Algorithm (per chunk, per solid voxel in the AABB):**
///
/// 1. Compute the axis-aligned bounding box of the capsule in chunk-local space.
/// 2. Clamp the AABB to the chunk bounds to skip out-of-range voxels.
/// 3. For each solid voxel in the range, call `push_capsule_out` which:
///    a. Finds the closest point on the capsule spine to the voxel AABB center.
///    b. Treats that point as a sphere center of radius [`PLAYER_RADIUS`].
///    c. Computes the minimum separation vector from the sphere to the voxel AABB.
///    d. Accumulates the push into the running position.
///
/// The final corrected position is written back to the player transform. This
/// system should always run **after** [`player_move`] in the same frame.
///
/// **Fast movement.** When [`player_move`] moved the player further than half
/// of [`PLAYER_RADIUS`] in the frame (a long fall, a low frame rate), the
/// steps above run several times along that movement instead of once where it
/// ends, so the capsule stops at the first surface it meets instead of being
/// pushed out of wherever it ended. In [`PlayerMode::Grounded`] the rest of
/// the fall is dropped after the landing. Within each step the faces of the
/// voxels are resolved before their edges and corners, so a flat surface
/// pushes only along its normal.
///
/// When the player arrives at a surface faster than
/// [`PlayerMovementConfig::impact_speed_threshold`], one [`PlayerImpact`] is
/// written (if the message is registered). The player's velocity is not
/// changed by the collision.
pub fn player_resolve_collision<V: VoxelType>(
    mut player_q: Query<(&mut Player, &mut Transform)>,
    chunk_q: Query<(&Chunk<V>, &Transform), Without<Player>>,
    manager: Res<ChunkManager>,
    movement: Option<Res<PlayerMovementConfig>>,
    impacts: Option<ResMut<Messages<PlayerImpact>>>,
    mut was_impacting: Local<bool>,
) {
    let Ok((mut player, mut player_tf)) = player_q.single_mut() else {
        return;
    };

    // Grounded mode tracks whether the player is standing on solid ground.
    let is_grounded = matches!(player.mode, PlayerMode::Grounded { .. });
    // Velocity the player arrives with, before landing zeroes the vertical part.
    let incoming_velocity = if is_grounded {
        player.velocity + Vec3::Y * player.vertical_velocity
    } else {
        player.velocity
    };
    let start_pos = player_tf.translation;
    let motion = std::mem::take(&mut player.frame_motion);
    if is_grounded {
        player.on_ground = false;
        player.impact_speed = 0.0; // reset each frame; set below on landing
    }

    // Use reduced capsule height when crouching so the player fits through
    // 1-block-tall gaps. In FreeFlight mode crouching is always false.
    let half_height = if player.crouching {
        CROUCH_HALF_HEIGHT
    } else {
        PLAYER_HALF_HEIGHT
    };

    // Enable gravity only once the chunk containing the player's feet is
    // registered in ChunkManager — meaning the generator has actually produced
    // terrain data for that chunk.  Checking a distant chunk being present
    // (chunk_q.is_empty) is not sufficient: it fires too early.
    if !player.world_loaded {
        let feet = player_tf.translation - Vec3::Y * half_height;
        let coord = crate::chunk::world_to_chunk_coord(feet);
        if manager.is_loaded(coord) {
            player.world_loaded = true;
        }
    }

    // A long movement is resolved in sub-steps, so the capsule never ends a
    // step deeper in a voxel than the push-out can undo in the direction it
    // came from. A movement shorter than one sub-step is resolved once, where
    // it ends.
    let sub_steps = collision_sub_steps(motion);
    let mut step = motion / sub_steps as f32;
    let mut pos = if sub_steps > 1 {
        player_tf.translation - motion
    } else {
        player_tf.translation
    };
    // FreeFlight: capsule spine follows entity rotation (true 6DOF).
    // Grounded: spine is always world-vertical (Vec3::Y) so the capsule stands upright.
    let up = if is_grounded {
        Vec3::Y
    } else {
        player_tf.rotation * Vec3::Y
    };

    let extent = half_height + PLAYER_RADIUS;
    let voxel_size = VOXEL_SIZE;

    for _ in 0..sub_steps {
        if sub_steps > 1 {
            pos += step;
        }
        let was_on_ground = player.on_ground;
        // Faces first: once the capsule is off the face it rests or leans
        // on, the neighboring voxels of that face no longer overlap it, so
        // their edges do not push it along the face.
        for faces_only in [true, false] {
            for (chunk, chunk_tf) in &chunk_q {
                let chunk_pos = chunk_tf.translation;
                let local = pos - chunk_pos;

                // AABB of voxels that could possibly overlap the capsule.
                let min_vox = IVec3::new(
                    ((local.x - extent) / voxel_size).floor() as i32,
                    ((local.y - extent) / voxel_size).floor() as i32,
                    ((local.z - extent) / voxel_size).floor() as i32,
                );
                let max_vox = IVec3::new(
                    ((local.x + extent) / voxel_size).ceil() as i32,
                    ((local.y + extent) / voxel_size).ceil() as i32,
                    ((local.z + extent) / voxel_size).ceil() as i32,
                );

                // Clamp to chunk bounds for the loop — is_solid_at returns false for
                // out-of-range coords, but skipping them avoids pointless iterations.
                let lo = min_vox.max(IVec3::ZERO);
                let hi = max_vox.min(IVec3::splat(CHUNK_SIZE as i32 - 1));

                for vx in lo.x..=hi.x {
                    for vy in lo.y..=hi.y {
                        for vz in lo.z..=hi.z {
                            if !chunk.is_solid_at(vx as usize, vy as usize, vz as usize) {
                                continue;
                            }
                            let Some((delta, is_face)) =
                                capsule_push(pos, up, half_height, chunk_pos, vx, vy, vz)
                            else {
                                continue;
                            };
                            if faces_only && !is_face {
                                continue;
                            }
                            let new_pos = pos + delta;

                            // In grounded mode detect landing: a positive Y correction
                            // means the player was pushed upward off a solid surface.
                            if is_grounded && new_pos.y > pos.y + 0.001 {
                                if !player.on_ground {
                                    // First contact this frame — record impact speed for fall damage.
                                    player.impact_speed = player.vertical_velocity.abs();
                                }
                                player.on_ground = true;
                                player.vertical_velocity = 0.0;
                            }

                            pos = new_pos;
                        }
                    }
                }
            }
        }
        // After the landing the rest of the fall is not applied.
        if player.on_ground && !was_on_ground {
            step.y = step.y.max(0.0);
        }
    }

    player_tf.translation = pos;

    // Report an impact when the speed into the surface rises above the
    // threshold. The total push-out gives the surface normal.
    let push = pos - start_pos;
    let speed_into_surface = push
        .try_normalize()
        .map(|normal| (normal, (-incoming_velocity.dot(normal)).max(0.0)));
    let threshold = PlayerMovementConfig::impact_threshold(movement.as_deref());
    let is_impacting = speed_into_surface.is_some_and(|(_, speed)| speed > threshold);
    if is_impacting
        && !*was_impacting
        && let Some((normal, speed)) = speed_into_surface
        && let Some(mut impacts) = impacts
    {
        impacts.write(PlayerImpact {
            position: pos,
            normal,
            speed,
        });
    }
    *was_impacting = is_impacting;
}

// ─── Cursor grab ──────────────────────────────────────────────────────────────

/// Manages the primary window's cursor capture.
///
/// | Trigger | Cursor state before | Effect |
/// |---------|---------------------|--------|
/// | Window loses focus | Locked | Releases cursor, shows it |
/// | Left click in the focused window | Free (`None`) | Locks cursor, hides it |
/// | Escape | Locked | Releases cursor, shows it |
/// | Escape | Free | Despawns the window entity (closes the app) |
///
/// ## With the pause menu
///
/// When [`PauseState`] exists (added by
/// [`PausePlugin`](crate::pause::PausePlugin), which
/// [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin) adds) the owner of the
/// pause owns Escape: this system ignores the key, so Escape opens the menu
/// instead of releasing the cursor or closing the window. Click-to-capture and
/// focus-loss release keep working while the state is `Playing`, and clicks
/// are ignored while paused, so menu buttons never capture the cursor.
/// The two can be used together; [`PlayerPlugin`] does exactly that.
pub fn player_cursor_system(
    mut commands: Commands,
    input: crate::world::ActionInput,
    mut windows: Query<(Entity, &Window, &mut CursorOptions), With<PrimaryWindow>>,
    pause: Option<Res<State<PauseState>>>,
) {
    let pause_menu_installed = pause.is_some();
    let menu_open = pause.is_some_and(|state| *state.get() != PauseState::Playing);

    for (entity, window, mut cursor) in windows.iter_mut() {
        if !window.focused {
            if cursor.grab_mode != CursorGrabMode::None || !cursor.visible {
                cursor.grab_mode = CursorGrabMode::None;
                cursor.visible = true;
            }
            continue;
        }
        if menu_open {
            // The pause menu shows a free cursor; its clicks are for buttons.
            continue;
        }
        if input.just_pressed(InputAction::CaptureCursor)
            && cursor.grab_mode == bevy::window::CursorGrabMode::None
        {
            cursor.grab_mode = bevy::window::CursorGrabMode::Locked;
            cursor.visible = false;
        }

        // With the pause menu installed, Escape opens the menu instead.
        if !pause_menu_installed && input.just_pressed(InputAction::Pause) {
            if cursor.grab_mode != bevy::window::CursorGrabMode::None {
                cursor.grab_mode = bevy::window::CursorGrabMode::None;
                cursor.visible = true;
            } else {
                commands.entity(entity).despawn();
            }
        }
    }
}

/// Whether the primary window owns player input (focused and cursor captured).
/// No primary window preserves synthetic input for headless simulations.
///
/// [`PlayerPlugin`] runs [`GameplayInputSystems`](crate::world::GameplayInputSystems)
/// only while this is true. Useful as a run condition for other gameplay input
/// systems. Keep [`player_look`] scheduled: it discards inactive mouse deltas
/// itself.
/// This checks Bevy's current window state, not OS activation or grab success.
pub fn player_input_active(windows: Query<(&Window, &CursorOptions), With<PrimaryWindow>>) -> bool {
    match windows.single() {
        Ok((window, cursor)) => window.focused && cursor.grab_mode != CursorGrabMode::None,
        Err(_) => windows.is_empty(),
    }
}

/// Applies fall damage when the player lands after a significant drop.
///
/// Reads `Player::impact_speed` set by [`player_resolve_collision`] and
/// computes damage as `(impact_speed - fall_safe_speed).max(0) * 2.0`. The
/// damage is sent as a [`PlayerDamaged`] message: [`health_system`] takes it
/// from the health, like any other damage, and reports a death.
/// This system changes neither the health nor the position of the player.
///
/// Run this system **after** [`player_resolve_collision`] and before
/// [`health_system`].
pub fn player_fall_damage(
    mut player_q: Query<&mut Player>,
    config: Option<Res<PlayerConfig>>,
    mut damaged_writer: MessageWriter<PlayerDamaged>,
) {
    let Ok(mut player) = player_q.single_mut() else {
        return;
    };

    if player.impact_speed <= 0.0 {
        return;
    }

    // First landing after spawn or respawn is immune to fall damage so the
    // player doesn't die just because the spawn point is a few blocks above
    // the terrain surface.
    if player.spawn_immune {
        player.spawn_immune = false;
        player.impact_speed = 0.0;
        return;
    }

    let safe_speed = config.as_deref().map_or(10.0, |c| c.fall_safe_speed);
    let damage = (player.impact_speed - safe_speed).max(0.0) * 2.0;
    player.impact_speed = 0.0;

    if damage <= 0.0 {
        return;
    }

    // `health_system` applies it. Taking it from the health here as well
    // would count every fall twice.
    damaged_writer.write(PlayerDamaged { amount: damage });
}

/// Processes incoming damage messages and runs the death check, on the
/// player's health stat ([`PlayerConfig::health_stat`] in its [`StatSet`]).
///
/// Each [`PlayerDamaged`] amount, times [`PlayerModifiers::damage_taken`], is
/// drained from the stat and reported with [`StatChanged`]. When the health
/// is at the stat's minimum, from that damage or because a game system set
/// it, a [`PlayerDied`] message is sent and the health is filled to the
/// stat's maximum. [`respawn_system`] does the rest of the respawn.
///
/// The framework never changes the health over time: regeneration and poison
/// are game systems. Without a player entity or the stat definition the
/// damage messages are dropped.
///
/// Run this system **every frame**, regardless of pause state.
pub fn health_system(
    modifiers: Option<Res<PlayerModifiers>>,
    config: Option<Res<PlayerConfig>>,
    registry: Option<Res<StatRegistry>>,
    mut players: Query<&mut StatSet, With<Player>>,
    mut damaged_reader: bevy::ecs::message::MessageReader<PlayerDamaged>,
    mut changed: MessageWriter<StatChanged>,
    mut died_writer: MessageWriter<PlayerDied>,
) {
    let default_id;
    let id = match config.as_deref() {
        Some(config) => &config.health_stat,
        None => {
            default_id = StatId::new("health");
            &default_id
        }
    };
    let (Some(registry), Ok(mut stats)) = (registry, players.single_mut()) else {
        damaged_reader.clear();
        return;
    };
    let Ok(definition) = registry.require(id.as_str()) else {
        damaged_reader.clear();
        return;
    };

    let damage_taken = modifiers
        .as_deref()
        .map_or(1.0, |m| m.damage_taken.max(0.0));
    for event in damaged_reader.read() {
        let _ = crate::stats::drain_stat(
            id.as_str(),
            event.amount * damage_taken,
            &registry,
            &mut stats,
            &mut changed,
        );
    }

    // Death check. Health is restored here so the check fires once per death;
    // the move to the spawn point is done by `respawn_system`.
    if stats.is_min(id.as_str(), &registry).unwrap_or(false) {
        let _ = crate::stats::set_stat(
            id.as_str(),
            definition.max_value(),
            &registry,
            &mut stats,
            &mut changed,
        );
        died_writer.write(PlayerDied);
    }
}

/// Respawns the player for every death.
///
/// For a frame with at least one [`PlayerDied`] message, whoever sent it:
///
/// 1. The player's health stat is filled to its maximum.
/// 2. The [`Player`] entity moves to [`PlayerSpawnPoint`] and
///    comes to rest. Its orientation is kept. Gravity stays suppressed until
///    the terrain under the spawn point is loaded, and the next landing deals
///    no fall damage.
/// 3. [`ViewerPosition`] moves to the same place, so chunks start loading
///    there in this frame.
/// 4. One [`PlayerRespawned`] message reports where the death happened.
///
/// [`PlayerPlugin`] runs it after [`health_system`] and
/// [`player_fall_damage`], before [`player_sync_viewer`], also while a menu
/// is open; both are in [`PlayerRespawnSystems`], the set a game orders its
/// own causes of death before.
///
/// Every parameter except the death messages is optional, for an app that
/// composes the player systems by hand. Without [`PlayerSpawnPoint`] the spawn
/// point is [`PlayerConfig::spawn_position`], and without both, the origin.
/// Without a [`Player`] entity only the viewer moves, and its previous
/// position is reported as the place of death.
pub fn respawn_system(
    mut died_reader: bevy::ecs::message::MessageReader<PlayerDied>,
    mut player_q: Query<(&mut Player, &mut Transform, &mut StatSet)>,
    spawn_point: Option<Res<PlayerSpawnPoint>>,
    registry: Option<Res<StatRegistry>>,
    config: Option<Res<PlayerConfig>>,
    viewer: Option<ResMut<ViewerPosition>>,
    respawned: Option<ResMut<Messages<PlayerRespawned>>>,
) {
    // Several deaths in one frame are one death: a second respawn would
    // report the spawn point as the place of death.
    if died_reader.read().count() == 0 {
        return;
    }

    let respawn_at = match (&spawn_point, &config) {
        (Some(spawn_point), _) => spawn_point.0,
        (None, Some(config)) => config.spawn_position,
        (None, None) => Vec3::ZERO,
    };

    let mut died_at = viewer.as_ref().map(|viewer| viewer.position);
    if let Ok((mut player, mut transform, mut stats)) = player_q.single_mut() {
        let id = config
            .as_deref()
            .map_or("health", |config| config.health_stat.as_str());
        if let Some(definition) = registry.as_deref().and_then(|r| r.get(id)) {
            let _ = stats.set(id, definition.max_value(), registry.as_deref().unwrap());
        }
        died_at = Some(transform.translation);
        transform.translation = respawn_at;
        // The player must not keep the momentum it died with.
        player.velocity = Vec3::ZERO;
        player.vertical_velocity = 0.0;
        player.impact_speed = 0.0;
        player.world_loaded = false; // freeze gravity until the feet chunk loads
        player.spawn_immune = true; // the first landing after a respawn is free
    }
    if let Some(mut viewer) = viewer {
        viewer.position = respawn_at;
    }

    if let Some(mut respawned) = respawned {
        respawned.write(PlayerRespawned {
            died_at: died_at.unwrap_or(respawn_at),
            respawn_at,
        });
    }
}

// ─── Push helper ─────────────────────────────────────────────────────────────

/// Longest movement resolved in one step: half the capsule radius, so the
/// spine never enters a voxel it was outside of before the step.
const COLLISION_SUB_STEP: f32 = PLAYER_RADIUS * 0.5;
/// Upper bound of sub-steps in one frame. Above it the steps get longer.
const MAX_COLLISION_SUB_STEPS: u32 = 64;

/// Number of collision steps for a frame that moved the player by `motion`.
fn collision_sub_steps(motion: Vec3) -> u32 {
    let steps = (motion.length() / COLLISION_SUB_STEP).ceil();
    if steps.is_finite() {
        (steps as u32).clamp(1, MAX_COLLISION_SUB_STEPS)
    } else {
        1
    }
}

/// The corrected capsule-center position after pushing out of one solid voxel.
#[cfg(test)]
fn push_capsule_out(
    pos: Vec3,
    up: Vec3,
    half_height: f32,
    chunk_pos: Vec3,
    vx: i32,
    vy: i32,
    vz: i32,
) -> Vec3 {
    capsule_push(pos, up, half_height, chunk_pos, vx, vy, vz).map_or(pos, |(delta, _)| pos + delta)
}

/// The push that takes the capsule out of one voxel, or `None` when they do
/// not overlap. The flag says whether the capsule meets a face of the voxel
/// (or is inside it) rather than one of its edges or corners.
///
/// The algorithm treats the capsule as a swept sphere along the spine segment
/// `[pos − up*half_height, pos + up*half_height]`:
///
/// 1. Find the point on the spine segment closest to the voxel AABB center
///    (clamped parametric projection, `t ∈ [0, 1]`).
/// 2. Treat that spine point as a sphere center `sphere_c` with radius
///    [`PLAYER_RADIUS`].
/// 3. Find the point on the voxel AABB closest to `sphere_c`.
/// 4. If the sphere overlaps the AABB (distance² < `PLAYER_RADIUS²`), compute
///    the minimum translation vector.
///
/// A degenerate case (sphere center exactly inside the voxel) is handled by
/// pushing along the dominant axis of the relative offset to avoid a zero-
/// length normal.
fn capsule_push(
    pos: Vec3,
    up: Vec3,
    half_height: f32,
    chunk_pos: Vec3,
    vx: i32,
    vy: i32,
    vz: i32,
) -> Option<(Vec3, bool)> {
    let vmin = chunk_pos + Vec3::new(vx as f32, vy as f32, vz as f32) * VOXEL_SIZE;
    let vmax = vmin + Vec3::splat(VOXEL_SIZE);

    // Capsule spine endpoints.
    let p0 = pos - up * half_height;
    let p1 = pos + up * half_height;
    let spine = p1 - p0;

    // Closest point on spine to the voxel center.
    let vox_center = (vmin + vmax) * 0.5;
    let len_sq = spine.length_squared();
    let sphere_c = if len_sq > f32::EPSILON {
        let t = ((vox_center - p0).dot(spine) / len_sq).clamp(0.0, 1.0);
        p0 + spine * t
    } else {
        pos
    };

    // Sphere-AABB collision.
    let closest = sphere_c.clamp(vmin, vmax);
    let diff = sphere_c - closest;
    let dist_sq = diff.length_squared();

    if dist_sq >= PLAYER_RADIUS * PLAYER_RADIUS {
        return None;
    }
    // A face contact separates along one axis only.
    let is_face = diff.abs().cmpgt(Vec3::splat(1e-6)).bitmask().count_ones() <= 1;

    let delta = if dist_sq > f32::EPSILON {
        let dist = dist_sq.sqrt();
        (diff / dist) * (PLAYER_RADIUS - dist)
    } else {
        // Degenerate: center exactly inside voxel — push along dominant axis.
        let rel = sphere_c - vox_center;
        let abs_rel = rel.abs();
        let half = VOXEL_SIZE * 0.5 + PLAYER_RADIUS;
        if abs_rel.x >= abs_rel.y && abs_rel.x >= abs_rel.z {
            Vec3::new(half * rel.x.signum() - rel.x, 0.0, 0.0)
        } else if abs_rel.y >= abs_rel.z {
            Vec3::new(0.0, half * rel.y.signum() - rel.y, 0.0)
        } else {
            Vec3::new(0.0, 0.0, half * rel.z.signum() - rel.z)
        }
    };

    Some((delta, is_face))
}

/// Emits [`SfxRequest`] footstep sounds when the player walks on solid ground.
///
/// Samples the voxel directly below the player's feet and passes its byte
/// representation as [`SfxEvent::Footstep`] so games can map surface types to
/// different audio assets. The step interval scales with horizontal speed.
pub fn player_footstep_system<V: VoxelType>(
    mut query: Query<(&mut Player, &Transform)>,
    time: Res<Time>,
    manager: Res<ChunkManager>,
    chunks: Query<&Chunk<V>>,
    mut sfx: MessageWriter<SfxRequest>,
) {
    let Ok((mut player, transform)) = query.single_mut() else {
        return;
    };

    if !matches!(player.mode, PlayerMode::Grounded { .. }) || !player.on_ground {
        return;
    }

    let h_speed = Vec3::new(player.velocity.x, 0.0, player.velocity.z).length();
    if h_speed < 0.5 {
        player.footstep_timer = 0.0;
        return;
    }

    // Step interval: shorter at higher speeds (clamped between 0.2–0.5s).
    let step_interval = (0.5 / h_speed).clamp(0.2, 0.5);
    player.footstep_timer += time.delta_secs();

    if player.footstep_timer < step_interval {
        return;
    }
    player.footstep_timer = 0.0;

    // Sample voxel just below the player's feet.
    let foot_pos = transform.translation - Vec3::Y * (PLAYER_HALF_HEIGHT + 0.3);
    let voxel_byte = get_voxel_at::<V>(foot_pos, &manager, &chunks)
        .map(|v| v.to_byte())
        .unwrap_or(0);

    sfx.write(SfxRequest {
        event: SfxEvent::Footstep(voxel_byte),
        position: None,
    });
}

// ─── Spawn persistence ────────────────────────────────────────────────────────

/// Startup system that applies a persisted spawn position to [`PlayerConfig`]
/// and [`PlayerSpawnPoint`] before the player entity is spawned.
///
/// Reads `player_data.json` from [`WorldStorage::world_dir`]. Without the file
/// the configured spawn is written; with a disabled storage nothing is read
/// or written.
fn load_spawn_on_startup(
    mut config: ResMut<PlayerConfig>,
    mut spawn_point: ResMut<PlayerSpawnPoint>,
    storage: Res<WorldStorage>,
) {
    let Some(data_dir) = storage.world_dir() else {
        return;
    };
    if let Some(pos) = persistence::load_spawn_position(&data_dir) {
        config.spawn_position = pos;
        spawn_point.0 = pos;
    } else {
        // First run: persist the configured default so subsequent runs reload it.
        if let Err(error) = persistence::save_spawn_position(config.spawn_position, &data_dir) {
            tracing::warn!(
                "failed to save the spawn point in '{}': {error}",
                data_dir.display()
            );
        }
    }
}

/// System that saves [`PlayerSpawnPoint`] to disk on [`AppExit`].
///
/// This preserves a custom spawn set at runtime (e.g. sleeping in a bed)
/// across sessions.  The [`PlayerConfig::spawn_position`] default is used as
/// fallback when no file exists.
fn save_spawn_on_exit(
    spawn_point: Res<PlayerSpawnPoint>,
    storage: Res<WorldStorage>,
    mut exit_reader: bevy::ecs::message::MessageReader<AppExit>,
) {
    for _ in exit_reader.read() {
        if let Some(data_dir) = storage.world_dir()
            && let Err(error) = persistence::save_spawn_position(spawn_point.0, &data_dir)
        {
            tracing::warn!(
                "failed to save the spawn point in '{}': {error}",
                data_dir.display()
            );
        }
    }
}

// ─── Run condition ────────────────────────────────────────────────────────────

/// Returns `true` when every chunk the player's capsule can touch at
/// `position` is loaded.
///
/// The volume is a cube around `position` with half side
/// [`PLAYER_HALF_HEIGHT`]` + `[`PLAYER_RADIUS`], which encloses the capsule in
/// any orientation. A chunk counts as loaded once it is registered in the
/// [`ChunkManager`], also when it is all air.
///
/// [`player_move`] uses it for [`PlayerMovementConfig::wait_for_chunks`]. A
/// game can call it for its own rules, for example to delay a teleport.
pub fn player_chunks_loaded(position: Vec3, manager: &ChunkManager) -> bool {
    let extent = Vec3::splat(PLAYER_HALF_HEIGHT + PLAYER_RADIUS);
    let min = world_to_chunk_coord(position - extent);
    let max = world_to_chunk_coord(position + extent);
    (min.x..=max.x).all(|x| {
        (min.y..=max.y).all(|y| (min.z..=max.z).all(|z| manager.is_loaded(IVec3::new(x, y, z))))
    })
}

/// Copies the player's position to [`ViewerPosition`].
///
/// [`player_move`] writes the viewer position only on the frames where it
/// moves the player: not while the cursor is free and not while a menu is
/// open. This system covers every frame, so the world streams around the
/// player from the spawn on, and also after collision resolution or a game
/// system moved the player.
///
/// [`PlayerPlugin`] runs it in [`PlayerSystems`] after
/// [`player_resolve_collision`] and before the streaming system, without the
/// pause condition. It does nothing without exactly one [`Player`] or without
/// a [`ViewerPosition`] resource.
pub fn player_sync_viewer(
    player: Query<&Transform, With<Player>>,
    viewer: Option<ResMut<ViewerPosition>>,
) {
    let (Ok(transform), Some(mut viewer)) = (player.single(), viewer) else {
        return;
    };
    // Avoid marking the resource as changed on every frame.
    if viewer.position != transform.translation {
        viewer.position = transform.translation;
    }
}

/// Brings the player to rest: zeroes [`Player::velocity`] and
/// [`Player::vertical_velocity`].
///
/// [`PlayerPlugin`] runs it in [`PlayerSystems`] on the frames where gameplay
/// is paused ([`PauseState::Paused`]). The movement systems do not run on
/// those frames, so without it the player would resume with the velocity it
/// had when the pause started and coast with no key held. Apps without
/// [`PauseState`] never run it.
pub fn player_rest_while_paused(mut players: Query<&mut Player>) {
    for mut player in &mut players {
        // Compare first: writing would mark the component as changed on
        // every paused frame.
        if player.velocity != Vec3::ZERO {
            player.velocity = Vec3::ZERO;
        }
        if player.vertical_velocity != 0.0 {
            player.vertical_velocity = 0.0;
        }
    }
}

// ─── System set ───────────────────────────────────────────────────────────────

/// System set containing every `Update` system that [`PlayerPlugin`] adds.
///
/// Use it to order the player against your own systems or to add a run
/// condition without registering the player systems by hand:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// #[derive(States, Default, Clone, PartialEq, Eq, Hash, Debug)]
/// enum AppState { #[default] Menu, InGame }
///
/// App::new()
///     .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
///     .configure_sets(Update, PlayerSystems.run_if(in_state(AppState::InGame)));
/// ```
///
/// Conditions added here combine with the plugin's own pause gating.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlayerSystems;

/// System set holding [`health_system`] and [`respawn_system`], the systems
/// that turn damage into death and death into a respawn.
///
/// A game system that sends [`PlayerDamaged`] or [`PlayerDied`] and runs
/// `.before(PlayerRespawnSystems)` has the death and the respawn in the same
/// frame, without ordering against the player's internal systems:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// // The game's own rule: the player dies when its oxygen runs out.
/// fn suffocate(mut changed: MessageReader<StatChanged>, mut died: MessageWriter<PlayerDied>) {
///     for change in changed.read() {
///         if change.id.as_str() == "oxygen" && change.reached_min() {
///             died.write(PlayerDied);
///         }
///     }
/// }
///
/// # fn drain_oxygen() {}
/// App::new()
///     .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
///     .add_systems(Update, (drain_oxygen, suffocate).chain().before(PlayerRespawnSystems));
/// ```
///
/// The set is inside [`PlayerSystems`]; it is not gated by the pause menu.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlayerRespawnSystems;

// ─── Plugin ───────────────────────────────────────────────────────────────────

/// Plugin that wires up the complete 6DOF player controller.
///
/// Registers [`PlayerConfig`] as an init resource, spawns the player camera
/// on `Startup`, and chains the three frame-update systems in the correct
/// dependency order every `Update`:
///
/// ```text
/// player_look → player_move → player_resolve_collision<V>
/// ```
///
/// [`camera_response_restore`] runs before that chain and
/// [`camera_response_apply`] after it; both do nothing with the default
/// [`CameraResponseConfig`], which the plugin initializes.
///
/// [`player_cursor_system`] is added as a separate, un-chained `Update` system
/// so cursor events are processed independently of the movement pipeline.
///
/// ## Pause menu
///
/// The plugin reads [`PauseState`]: when it exists (added by
/// [`PausePlugin`](crate::pause::PausePlugin), for example through
/// [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin)), look, movement and
/// collision run only in `PauseState::Playing`, and Escape is left to the
/// owner of the pause. The cursor system, health and respawn keep running
/// while paused; the cursor system then only releases the cursor on focus
/// loss. Without the state everything runs every frame.
///
/// ## Player data
///
/// The spawn point is read from `player_data.json` in
/// [`WorldStorage::world_dir`] at startup (the configured spawn is written
/// when the file is missing) and written on [`AppExit`]. The plugin
/// initializes the default [`WorldStorage`] (`worlds/world`) when the game
/// inserted none. With [`WorldStorage::disabled`] no file is read or written
/// and the player spawns at [`PlayerConfig::spawn_position`].
///
/// ## Gameplay input
///
/// The plugin runs [`GameplayInputSystems`](crate::world::GameplayInputSystems)
/// (mining, placement and hotbar input) only while [`player_input_active`] is
/// true, the condition look and movement follow: the primary window is focused
/// and its cursor is captured, or there is no primary window. Conditions the
/// game or the pause menu put on that set still apply.
///
/// ## Extra conditions and ordering
///
/// All `Update` systems of the plugin are in [`PlayerSystems`]. Configure that
/// set to gate the player on your own state or to order it against your
/// systems. Registering the systems manually is still possible:
///
/// ```rust,no_run
/// # use bevy::prelude::*;
/// # use voxel_framework::player::{spawn_player, player_look, player_move,
/// #     player_resolve_collision};
/// # use voxel_framework::voxel::DefaultVoxel;
/// # #[derive(States, Default, Clone, PartialEq, Eq, Hash, Debug)]
/// # enum AppState { #[default] Playing }
/// App::new()
///     .add_systems(Startup, spawn_player)
///     .add_systems(Update,
///         (player_look, player_move::<DefaultVoxel>, player_resolve_collision::<DefaultVoxel>)
///             .chain()
///             .run_if(in_state(AppState::Playing)),
///     );
/// ```
///
/// The generic parameter `V` must match the [`VoxelType`] used by the loaded
/// [`Chunk`] entities so the collision system can read
/// solid-voxel data.
pub struct PlayerPlugin<V: VoxelType> {
    _marker: std::marker::PhantomData<V>,
}

impl<V: VoxelType> PlayerPlugin<V> {
    /// Creates a `PlayerPlugin`. Its data is stored in the world chosen by
    /// [`WorldStorage`].
    pub fn new() -> Self {
        Self {
            _marker: std::marker::PhantomData,
        }
    }
}

impl<V: VoxelType> Default for PlayerPlugin<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: VoxelType> Plugin for PlayerPlugin<V> {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldStorage>();
        app.init_resource::<PlayerConfig>();
        app.init_resource::<PlayerSpawnPoint>();
        app.init_resource::<PlayerModifiers>();
        app.init_resource::<StatRegistry>();
        app.add_message::<StatChanged>();
        crate::stats::add_stat_sync(app);
        // The health stat of the config present now; `Startup` does it again
        // for a config inserted after the plugin.
        let health_stat = app.world().resource::<PlayerConfig>().health_stat.clone();
        ensure_health_stat(
            &mut app.world_mut().resource_mut::<StatRegistry>(),
            &health_stat,
        );
        app.init_resource::<PlayerCrouching>();
        app.add_message::<PlayerDamaged>();
        app.add_message::<PlayerDied>();
        app.add_message::<PlayerRespawned>();
        app.init_resource::<PlayerMovementConfig>();
        app.init_resource::<crate::world::InputBindings>();
        app.add_message::<PlayerImpact>();
        // `player_footstep_system` writes it. `SfxPlugin` registers it too,
        // but this plugin must also run in an app without audio.
        app.add_message::<SfxRequest>();
        app.init_resource::<CameraResponseConfig>();
        app.add_systems(
            Startup,
            (
                ensure_health_stat_system,
                load_spawn_on_startup,
                spawn_player,
            )
                .chain(),
        );
        app.add_systems(
            Update,
            (
                camera_response_restore,
                player_look,
                player_move::<V>,
                player_resolve_collision::<V>,
                player_fall_damage,
                player_footstep_system::<V>,
            )
                .chain()
                .run_if(gameplay_active)
                .in_set(PlayerSystems),
        );
        // health_system and respawn_system are not gated by pause. They run
        // after the fall damage of the frame, so a hard landing hurts, kills
        // and respawns in the frame it happens.
        app.add_systems(
            Update,
            (
                health_system.after(player_fall_damage),
                respawn_system.before(player_sync_viewer),
            )
                .chain()
                .in_set(PlayerRespawnSystems)
                .in_set(PlayerSystems),
        );
        app.add_systems(
            Update,
            // Not gated by pause: the system ignores clicks and Escape itself
            // while a menu is open, and must still release on focus loss.
            player_cursor_system
                .before(player_look)
                .in_set(PlayerSystems),
        );
        app.add_systems(
            Update,
            // Not gated by pause: while a menu is open the system puts the
            // camera back to its base field of view and orientation, so the
            // settings screen reads and edits the base value.
            camera_response_apply
                .after(player_footstep_system::<V>)
                .in_set(PlayerSystems),
        );
        app.add_systems(
            Update,
            // Not gated by pause or by input: the viewer is where the player
            // is, whether or not the player moved this frame.
            player_sync_viewer
                .after(player_resolve_collision::<V>)
                .before(crate::world::systems::streaming_system)
                .in_set(PlayerSystems),
        );
        app.add_systems(
            Update,
            // The movement chain above does not run while a menu is open, so
            // nothing else brings the velocity down before the resume.
            player_rest_while_paused
                .run_if(not(gameplay_active))
                .in_set(PlayerSystems),
        );
        // The gameplay input adapters (mining, placement, hotbar) stop under
        // the same window condition as look and movement.
        app.configure_sets(
            Update,
            crate::world::GameplayInputSystems.run_if(player_input_active),
        );
        app.add_systems(PostUpdate, save_spawn_on_exit);
    }
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    #[test]
    fn the_default_player_walks_on_the_ground() {
        assert!(matches!(
            PlayerMode::default(),
            PlayerMode::Grounded { gravity, jump_speed } if gravity == 20.0 && jump_speed == 8.0
        ));
        assert!(matches!(
            PlayerConfig::default().mode,
            PlayerMode::Grounded { .. }
        ));
    }

    use super::*;

    #[test]
    fn player_default_values() {
        let p = Player::default();
        assert_eq!(p.speed, 4.0);
        assert_eq!(p.sensitivity, 1.0);
        assert_eq!(p.roll_speed, 1.5);
        assert_eq!(p.velocity, Vec3::ZERO);
    }

    #[test]
    fn player_config_default_values() {
        let c = PlayerConfig::default();
        assert_eq!(c.speed, 4.0);
        assert_eq!(c.fov_degrees, 90.0);
        assert!(matches!(
            c.mode,
            PlayerMode::Grounded { gravity, jump_speed } if gravity == 20.0 && jump_speed == 8.0
        ));
        assert!((c.snap_roll_duration_secs - 0.5).abs() < f32::EPSILON);
        assert_eq!(c.snap_roll_easing, SnapRollEasing::EaseOutCubic);
    }

    #[test]
    fn snap_roll_completes_to_90deg() {
        let mut anim = start_or_retarget_snap(
            None,
            Vec3::Z,
            Vec3::Y,
            1,
            0.18,
            SnapRollEasing::EaseOutCubic,
        );
        let (delta, finished) = advance_snap(&mut anim, 0.18);
        assert!(finished);
        assert!(
            (delta - std::f32::consts::FRAC_PI_2).abs() < 1e-4,
            "Expected ~PI/2, got {delta}"
        );
    }

    #[test]
    fn snap_roll_easing_monotonic() {
        let mut anim = start_or_retarget_snap(
            None,
            Vec3::Z,
            Vec3::Y,
            1,
            0.18,
            SnapRollEasing::EaseOutCubic,
        );
        let step = 0.045;
        let mut deltas = Vec::new();
        for _ in 0..4 {
            let (d, _) = advance_snap(&mut anim, step);
            assert!(d > 0.0, "Delta should be positive, got {d}");
            deltas.push(d);
        }
        let total: f32 = deltas.iter().sum();
        assert!(
            (total - std::f32::consts::FRAC_PI_2).abs() < 1e-3,
            "Sum should be ~PI/2, got {total}"
        );
        // Ease-out: deltas should be non-increasing (each <= previous)
        for i in 1..deltas.len() {
            assert!(
                deltas[i] <= deltas[i - 1] + 1e-6,
                "Easing not monotonically decreasing: {:?}",
                deltas
            );
        }
    }

    #[test]
    fn snap_roll_same_direction_extends_target() {
        let mut anim = start_or_retarget_snap(
            None,
            Vec3::Z,
            Vec3::Y,
            1,
            0.18,
            SnapRollEasing::EaseOutCubic,
        );
        // Advance ~30%
        advance_snap(&mut anim, 0.054);
        let prev_applied = anim.current_applied;
        // The transform has rotated with the animation: up at press time
        // reflects the applied angle (world-aligned start).
        let up = Quat::from_axis_angle(Vec3::Z, anim.current_applied) * Vec3::Y;
        let new_anim = start_or_retarget_snap(
            Some(anim),
            Vec3::Z,
            up,
            1,
            0.18,
            SnapRollEasing::EaseOutCubic,
        );
        assert!((new_anim.start_angle - prev_applied).abs() < 1e-6);
        assert!(
            (new_anim.target_angle - std::f32::consts::PI).abs() < 1e-4,
            "Expected target ~PI (2x90°), got {}",
            new_anim.target_angle
        );
    }

    #[test]
    fn snap_roll_opposite_direction_reverses_to_lattice() {
        let mut anim = start_or_retarget_snap(
            None,
            Vec3::Z,
            Vec3::Y,
            1,
            0.18,
            SnapRollEasing::EaseOutCubic,
        );
        // Advance ~30% (heading to PI/2 ≈ 1.571)
        advance_snap(&mut anim, 0.054);
        let current = anim.current_applied;
        assert!(current > 0.0 && current < std::f32::consts::FRAC_PI_2);
        // The transform has rotated with the animation: up at press time
        // reflects the applied angle (world-aligned start).
        let up = Quat::from_axis_angle(Vec3::Z, current) * Vec3::Y;
        let new_anim = start_or_retarget_snap(
            Some(anim),
            Vec3::Z,
            up,
            -1,
            0.18,
            SnapRollEasing::EaseOutCubic,
        );
        // Should target 0.0 (nearest lattice below current in negative direction)
        assert!(
            new_anim.target_angle.abs() < 1e-6,
            "Expected target ~0, got {}",
            new_anim.target_angle
        );
    }

    #[test]
    fn continuous_mode_unchanged() {
        assert_eq!(RollMode::default(), RollMode::Continuous);
        let player = Player::default();
        assert!(matches!(player.mode, PlayerMode::Grounded { .. }));
        assert!(player.snap_anim.is_none());
    }

    #[test]
    fn snap_roll_config_copies_to_player() {
        let config = PlayerConfig {
            mode: PlayerMode::FreeFlightSixDof {
                roll_mode: RollMode::Snap,
            },
            snap_roll_duration_secs: 0.3,
            snap_roll_easing: SnapRollEasing::Smoothstep,
            ..default()
        };
        let player = Player {
            mode: config.mode.clone(),
            snap_roll_duration: config.snap_roll_duration_secs,
            snap_roll_easing: config.snap_roll_easing,
            ..default()
        };
        assert!(matches!(
            player.mode,
            PlayerMode::FreeFlightSixDof {
                roll_mode: RollMode::Snap
            }
        ));
        assert!((player.snap_roll_duration - 0.3).abs() < f32::EPSILON);
        assert_eq!(player.snap_roll_easing, SnapRollEasing::Smoothstep);
    }

    #[test]
    fn snap_roll_start_from_none_is_independent() {
        let anim1 = start_or_retarget_snap(
            None,
            Vec3::Z,
            Vec3::Y,
            1,
            0.18,
            SnapRollEasing::EaseOutCubic,
        );
        let anim2 = start_or_retarget_snap(
            None,
            Vec3::Z,
            Vec3::Y,
            1,
            0.18,
            SnapRollEasing::EaseOutCubic,
        );
        assert!((anim1.target_angle - anim2.target_angle).abs() < f32::EPSILON);
        assert!((anim1.start_angle - anim2.start_angle).abs() < f32::EPSILON);
    }

    #[test]
    fn lattice_axis_forward_yields_four_candidates_at_90deg() {
        // Looking straight down: local Z (back) parallel to world Y.
        let mut angles = world_lattice_angles(Vec3::Y, Vec3::Z);
        assert_eq!(angles.len(), 4, "Y axis pair must be excluded: {angles:?}");
        angles.sort_by(f32::total_cmp);
        for pair in angles.windows(2) {
            assert!(
                (pair[1] - pair[0] - std::f32::consts::FRAC_PI_2).abs() < 1e-5,
                "Candidates must be exactly 90° apart: {angles:?}"
            );
        }
    }

    #[test]
    fn lattice_near_axis_forward_still_yields_four_candidates() {
        // Playtest regression: view drifted a few degrees off a world axis
        // must NOT resurrect the near-forward axis pair as junk candidates
        // (6 stops with two perceptually arbitrary ones). 45° dominance rule.
        let local_z = Quat::from_axis_angle(Vec3::X, 8_f32.to_radians()) * Vec3::Z;
        let up = Quat::from_axis_angle(local_z, 5_f32.to_radians())
            * (Vec3::Y - Vec3::Y.dot(local_z) * local_z).normalize();

        let angles = world_lattice_angles(local_z, up);
        assert_eq!(
            angles.len(),
            4,
            "Near-axis view must exclude the ±Z pair, got {angles:?}"
        );

        // Exact 45° edge-on view: both axis families sit at proj² ≈ 0.5.
        // Float rounding must never exclude both (≥4 invariant) — the 0.49
        // threshold keeps the tie inclusive, so all 6 survive.
        let boundary_z = Vec3::new(0.0, 1.0, 1.0).normalize();
        let boundary_up = (Vec3::Y - Vec3::Y.dot(boundary_z) * boundary_z).normalize();
        assert_eq!(
            world_lattice_angles(boundary_z, boundary_up).len(),
            6,
            "At exactly 45° both axis families are equally valid"
        );
    }

    #[test]
    fn lattice_diagonal_forward_yields_six_candidates_cycling_2pi() {
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_3, TAU};
        // Forward = (1,1,1)/√3, so local Z (back) is the opposite diagonal.
        let local_z = -Vec3::ONE.normalize();
        // Start exactly on a candidate: world X projected onto the roll plane.
        let start = (Vec3::X - Vec3::X.dot(local_z) * local_z).normalize();

        let angles = world_lattice_angles(local_z, start);
        assert_eq!(
            angles.len(),
            6,
            "All 6 axes survive on a diagonal: {angles:?}"
        );

        // Six Q presses walk the hexagon: each step ~60° (never 90°),
        // the total is a full turn, and we return to the start candidate.
        let mut up = start;
        let mut total = 0.0_f32;
        for _ in 0..6 {
            let step = next_lattice_step(&world_lattice_angles(local_z, up), 1);
            assert!(
                (step - FRAC_PI_3).abs() < 1e-3,
                "Expected ~60° step, got {step}"
            );
            assert!(
                (step - FRAC_PI_2).abs() > 0.1,
                "Step must not be 90°, got {step}"
            );
            total += step;
            up = Quat::from_axis_angle(local_z, step) * up;
        }
        assert!(
            (total - TAU).abs() < 1e-3,
            "Six presses must sum to 2π, got {total}"
        );
        assert!(
            up.dot(start) > 0.9999,
            "Cycle must return to start, got {up:?}"
        );
    }

    #[test]
    fn lattice_drifted_up_travels_residual() {
        // Up rolled 10° off the Y candidate (CCW, rotate_local_z convention).
        let up = Quat::from_axis_angle(Vec3::Z, 10_f32.to_radians()) * Vec3::Y;
        let angles = world_lattice_angles(Vec3::Z, up);

        let q = next_lattice_step(&angles, 1);
        let e = next_lattice_step(&angles, -1);
        assert!(
            (q - 80_f32.to_radians()).abs() < 1e-4,
            "Q must travel ≈+80°, got {q}"
        );
        assert!(
            (e + 10_f32.to_radians()).abs() < 1e-4,
            "E must travel ≈−10°, got {e}"
        );

        // Both presses land within ε of a world candidate.
        let up_q = Quat::from_axis_angle(Vec3::Z, q) * up;
        let up_e = Quat::from_axis_angle(Vec3::Z, e) * up;
        assert!(
            up_q.dot(Vec3::NEG_X) > 0.9999,
            "Q must land on −X, got {up_q:?}"
        );
        assert!(
            up_e.dot(Vec3::Y) > 0.9999,
            "E must land on +Y, got {up_e:?}"
        );
    }

    #[test]
    fn lattice_eps_on_skips_exact_candidate() {
        // Up exactly on a candidate: the press must travel a full step, not ~0.
        let angles = world_lattice_angles(Vec3::Z, Vec3::Y);
        let q = next_lattice_step(&angles, 1);
        let e = next_lattice_step(&angles, -1);
        assert!(
            (q - std::f32::consts::FRAC_PI_2).abs() < 1e-5,
            "Q from an exact candidate must be +90°, got {q}"
        );
        assert!(
            (e + std::f32::consts::FRAC_PI_2).abs() < 1e-5,
            "E from an exact candidate must be −90°, got {e}"
        );
    }

    #[test]
    fn snap_retarget_drifted_frame_lands_on_candidates() {
        let local_z = Vec3::Z;
        // Start 10° off the Y candidate: fresh Q targets the −X candidate (+80°).
        let up0 = Quat::from_axis_angle(local_z, 10_f32.to_radians()) * Vec3::Y;

        // Same-direction press mid-flight extends to the NEXT candidate (−Y).
        let mut anim =
            start_or_retarget_snap(None, local_z, up0, 1, 0.18, SnapRollEasing::EaseOutCubic);
        advance_snap(&mut anim, 0.054);
        let up_mid = Quat::from_axis_angle(local_z, anim.current_applied) * up0;
        let extended = start_or_retarget_snap(
            Some(anim),
            local_z,
            up_mid,
            1,
            0.18,
            SnapRollEasing::EaseOutCubic,
        );
        let up_ext = Quat::from_axis_angle(local_z, extended.target_angle) * up0;
        assert!(
            up_ext.dot(Vec3::NEG_Y) > 0.9999,
            "Extend must land on −Y, got {up_ext:?}"
        );

        // Opposite press mid-flight reverses to the candidate behind (+Y).
        let mut anim =
            start_or_retarget_snap(None, local_z, up0, 1, 0.18, SnapRollEasing::EaseOutCubic);
        advance_snap(&mut anim, 0.054);
        let up_mid = Quat::from_axis_angle(local_z, anim.current_applied) * up0;
        let reversed = start_or_retarget_snap(
            Some(anim),
            local_z,
            up_mid,
            -1,
            0.18,
            SnapRollEasing::EaseOutCubic,
        );
        let up_rev = Quat::from_axis_angle(local_z, reversed.target_angle) * up0;
        assert!(
            up_rev.dot(Vec3::Y) > 0.9999,
            "Reverse must land on +Y, got {up_rev:?}"
        );
    }

    #[test]
    fn push_capsule_no_collision() {
        // Voxel at origin, player far away — should not move.
        let pos = Vec3::new(10.0, 10.0, 10.0);
        let result = push_capsule_out(pos, Vec3::Y, PLAYER_HALF_HEIGHT, Vec3::ZERO, 0, 0, 0);
        assert_eq!(result, pos);
    }

    #[test]
    fn push_capsule_resolves_overlap() {
        // Player center directly on top of a voxel — must be pushed out.
        let pos = Vec3::new(0.5, 0.5, 0.5); // inside voxel [0,0,0]
        let result = push_capsule_out(pos, Vec3::Y, PLAYER_HALF_HEIGHT, Vec3::ZERO, 0, 0, 0);
        // After push, capsule sphere should clear the voxel.
        let vox_center = Vec3::splat(0.5);
        let closest = result.clamp(Vec3::ZERO, Vec3::ONE);
        let dist = (result - closest).length();
        assert!(
            dist >= PLAYER_RADIUS - 0.001,
            "dist={dist} must be >= PLAYER_RADIUS={PLAYER_RADIUS}"
        );
        let _ = vox_center; // silence unused warning
    }

    // ─── Anchored look: pitch clamp ──────────────────────────────────────────

    #[test]
    fn clamp_pitch_under_limit_passes_through() {
        // Level forward (pitch 0 vs +Y anchor): moderate deltas are untouched.
        let d = clamp_pitch_delta(Vec3::NEG_Z, Vec3::Y, 30_f32.to_radians());
        assert!((d - 30_f32.to_radians()).abs() < 1e-5, "got {d}");
        let d = clamp_pitch_delta(Vec3::NEG_Z, Vec3::Y, -30_f32.to_radians());
        assert!((d + 30_f32.to_radians()).abs() < 1e-5, "got {d}");
    }

    #[test]
    fn clamp_pitch_crossing_limit_truncates() {
        // From +80° elevation a +20° request truncates to +9° (lands at +89°).
        let f_hi = Vec3::new(0.0, 80_f32.to_radians().sin(), -(80_f32.to_radians().cos()));
        let d = clamp_pitch_delta(f_hi, Vec3::Y, 20_f32.to_radians());
        assert!(
            (d - 9_f32.to_radians()).abs() < 1e-4,
            "expected ~+9°, got {d}"
        );

        // Mirror: from −80° a −20° request truncates to −9° (lands at −89°).
        let f_lo = Vec3::new(
            0.0,
            -(80_f32.to_radians().sin()),
            -(80_f32.to_radians().cos()),
        );
        let d = clamp_pitch_delta(f_lo, Vec3::Y, -20_f32.to_radians());
        assert!(
            (d + 9_f32.to_radians()).abs() < 1e-4,
            "expected ~−9°, got {d}"
        );
    }

    #[test]
    fn clamp_pitch_at_limit_blocks_outward_allows_inward() {
        // Exactly at the +89° pole: outward is blocked, inward passes through.
        let f = Vec3::new(0.0, 89_f32.to_radians().sin(), -(89_f32.to_radians().cos()));
        let outward = clamp_pitch_delta(f, Vec3::Y, 5_f32.to_radians());
        assert!(
            outward.abs() < 1e-4,
            "outward delta at the pole must be ~0, got {outward}"
        );
        let inward = clamp_pitch_delta(f, Vec3::Y, -5_f32.to_radians());
        assert!(
            (inward + 5_f32.to_radians()).abs() < 1e-4,
            "inward delta must pass through, got {inward}"
        );
    }

    // ─── Anchored look: lattice candidates ───────────────────────────────────

    #[test]
    fn candidates_axis_forward_have_source_axes() {
        use std::f32::consts::FRAC_PI_2;
        // Axial view (local Z = world Z, up = Y): the ±Z pair is filtered, the
        // four survivors carry their source axes with the expected angles.
        let cands = world_lattice_candidates(Vec3::Z, Vec3::Y);
        assert_eq!(cands.len(), 4, "±Z must be excluded: {cands:?}");
        let angle_of = |axis: Vec3| {
            cands
                .iter()
                .find(|(_, a)| *a == axis)
                .unwrap_or_else(|| panic!("axis {axis:?} missing from {cands:?}"))
                .0
        };
        assert!(
            (angle_of(Vec3::X) + FRAC_PI_2).abs() < 1e-5,
            "X must sit at −π/2"
        );
        assert!(
            (angle_of(Vec3::NEG_X) - FRAC_PI_2).abs() < 1e-5,
            "−X must sit at +π/2"
        );
        assert!(angle_of(Vec3::Y).abs() < 1e-5, "Y must sit at 0");
        assert!(
            (angle_of(Vec3::NEG_Y).abs() - std::f32::consts::PI).abs() < 1e-5,
            "−Y must sit at ±π"
        );
    }

    #[test]
    fn candidates_diagonal_forward_yield_six_axes() {
        // Diagonal view: every signed world axis survives, each exactly once.
        let local_z = -Vec3::ONE.normalize();
        let up = (Vec3::X - Vec3::X.dot(local_z) * local_z).normalize();
        let cands = world_lattice_candidates(local_z, up);
        assert_eq!(
            cands.len(),
            6,
            "all 6 axes survive on a diagonal: {cands:?}"
        );
        for axis in AXES {
            assert_eq!(
                cands.iter().filter(|(_, a)| *a == axis).count(),
                1,
                "axis {axis:?} must appear exactly once: {cands:?}"
            );
        }
    }

    #[test]
    fn lattice_angles_equal_candidate_angles() {
        // The wrapper must be observably identical to the candidate angles.
        let diag_z = -Vec3::ONE.normalize();
        let diag_up = (Vec3::X - Vec3::X.dot(diag_z) * diag_z).normalize();
        for (local_z, up) in [(Vec3::Z, Vec3::Y), (diag_z, diag_up)] {
            let angles = world_lattice_angles(local_z, up);
            let cands = world_lattice_candidates(local_z, up);
            assert_eq!(angles.len(), cands.len());
            for (a, (c, _)) in angles.iter().zip(cands.iter()) {
                assert_eq!(a, c, "wrapper angle {a} != candidate angle {c}");
            }
        }
    }

    // ─── Anchored look: candidate stepping ───────────────────────────────────

    #[test]
    fn next_lattice_candidate_matches_next_lattice_step() {
        // Drifted up (10° off Y): the axis-carrying mirror must agree with the
        // locked next_lattice_step in both directions.
        let up = Quat::from_axis_angle(Vec3::Z, 10_f32.to_radians()) * Vec3::Y;
        let cands = world_lattice_candidates(Vec3::Z, up);
        let angles = world_lattice_angles(Vec3::Z, up);
        for dir in [1, -1] {
            let (cand_angle, _) = next_lattice_candidate(&cands, dir);
            let step = next_lattice_step(&angles, dir);
            assert_eq!(cand_angle, step, "dir {dir}: {cand_angle} != {step}");
        }
    }

    #[test]
    fn next_candidate_q_yields_neg_x_e_yields_x() {
        use std::f32::consts::FRAC_PI_2;
        // From (local_z = Z, up = Y): Q travels +90° to the −X candidate,
        // E travels −90° to the +X candidate.
        let cands = world_lattice_candidates(Vec3::Z, Vec3::Y);
        let (q_angle, q_axis) = next_lattice_candidate(&cands, 1);
        assert!(
            (q_angle - FRAC_PI_2).abs() < 1e-5,
            "Q must travel +π/2, got {q_angle}"
        );
        assert_eq!(q_axis, Vec3::NEG_X);
        let (e_angle, e_axis) = next_lattice_candidate(&cands, -1);
        assert!(
            (e_angle + FRAC_PI_2).abs() < 1e-5,
            "E must travel −π/2, got {e_angle}"
        );
        assert_eq!(e_axis, Vec3::X);
    }

    // ─── Anchored look: reference up and anchor commit ───────────────────────

    #[test]
    fn snap_reference_up_fresh_and_opposite_use_up() {
        let up = Quat::from_axis_angle(Vec3::Z, 10_f32.to_radians()) * Vec3::Y;
        // Fresh press: no animation → reference is the current up.
        assert_eq!(snap_reference_up(None, Vec3::Z, up, 1), up);
        // Opposite-direction press mid-animation → reference is still up.
        let mut anim =
            start_or_retarget_snap(None, Vec3::Z, up, 1, 0.18, SnapRollEasing::EaseOutCubic);
        advance_snap(&mut anim, 0.054);
        assert_eq!(snap_reference_up(Some(anim), Vec3::Z, up, -1), up);
    }

    #[test]
    fn snap_reference_up_same_dir_advances_residual() {
        let up0 = Vec3::Y;
        let mut anim =
            start_or_retarget_snap(None, Vec3::Z, up0, 1, 0.18, SnapRollEasing::EaseOutCubic);
        advance_snap(&mut anim, 0.054);
        // The transform rotated with the animation: up now reflects the
        // applied angle. Same-dir reference = up advanced by the residual,
        // i.e. the in-flight target up.
        let up_mid = Quat::from_axis_angle(Vec3::Z, anim.current_applied) * up0;
        let ref_up = snap_reference_up(Some(anim), Vec3::Z, up_mid, 1);
        let expected =
            Quat::from_axis_angle(Vec3::Z, anim.target_angle - anim.current_applied) * up_mid;
        assert!(
            ref_up.dot(expected) > 0.9999,
            "ref {ref_up:?} != target up {expected:?}"
        );
        // For this fresh anim the in-flight target is the −X candidate.
        assert!(
            ref_up.dot(Vec3::NEG_X) > 0.9999,
            "expected ~−X, got {ref_up:?}"
        );
    }

    #[test]
    fn anchor_commit_matches_pending_projection() {
        let local_z = Vec3::Z;
        let dur = 0.18;
        let ease = SnapRollEasing::EaseOutCubic;
        let up0 = Quat::from_axis_angle(local_z, 10_f32.to_radians()) * Vec3::Y;
        let proj = |axis: Vec3| (axis - axis.dot(local_z) * local_z).normalize();

        // Fresh Q: pending axis −X; the animation must land on its projection.
        let ref_up = snap_reference_up(None, local_z, up0, 1);
        let (_, axis) = next_lattice_candidate(&world_lattice_candidates(local_z, ref_up), 1);
        assert_eq!(axis, Vec3::NEG_X);
        let anim = start_or_retarget_snap(None, local_z, up0, 1, dur, ease);
        let landed = Quat::from_axis_angle(local_z, anim.target_angle) * up0;
        assert!(
            landed.dot(proj(axis)) > 0.9999,
            "fresh: {landed:?} != proj({axis:?})"
        );

        // Extend (same dir mid-anim): pending axis −Y, one candidate further.
        let mut anim = start_or_retarget_snap(None, local_z, up0, 1, dur, ease);
        advance_snap(&mut anim, 0.054);
        let up_mid = Quat::from_axis_angle(local_z, anim.current_applied) * up0;
        let ref_up = snap_reference_up(Some(anim), local_z, up_mid, 1);
        let (_, axis) = next_lattice_candidate(&world_lattice_candidates(local_z, ref_up), 1);
        assert_eq!(axis, Vec3::NEG_Y);
        let extended = start_or_retarget_snap(Some(anim), local_z, up_mid, 1, dur, ease);
        let landed = Quat::from_axis_angle(local_z, extended.target_angle) * up0;
        assert!(
            landed.dot(proj(axis)) > 0.9999,
            "extend: {landed:?} != proj({axis:?})"
        );

        // Reverse (opposite dir mid-anim): pending axis +Y, behind current up.
        let mut anim = start_or_retarget_snap(None, local_z, up0, 1, dur, ease);
        advance_snap(&mut anim, 0.054);
        let up_mid = Quat::from_axis_angle(local_z, anim.current_applied) * up0;
        let ref_up = snap_reference_up(Some(anim), local_z, up_mid, -1);
        let (_, axis) = next_lattice_candidate(&world_lattice_candidates(local_z, ref_up), -1);
        assert_eq!(axis, Vec3::Y);
        let reversed = start_or_retarget_snap(Some(anim), local_z, up_mid, -1, dur, ease);
        let landed = Quat::from_axis_angle(local_z, reversed.target_angle) * up0;
        assert!(
            landed.dot(proj(axis)) > 0.9999,
            "reverse: {landed:?} != proj({axis:?})"
        );
    }

    // ─── Anchored look: spawn anchor and defaults ────────────────────────────

    #[test]
    fn nearest_world_axis_snaps_biased_vectors() {
        assert_eq!(nearest_world_axis(Vec3::new(0.9, 0.1, 0.2)), Vec3::X);
        assert_eq!(nearest_world_axis(Vec3::new(-2.0, 0.5, 0.5)), Vec3::NEG_X);
        assert_eq!(nearest_world_axis(Vec3::new(0.1, -1.5, 0.3)), Vec3::NEG_Y);
        assert_eq!(nearest_world_axis(Vec3::new(-0.1, 0.2, 0.95)), Vec3::Z);
        assert_eq!(nearest_world_axis(Vec3::new(0.2, 0.3, -0.9)), Vec3::NEG_Z);
    }

    #[test]
    fn nearest_world_axis_tie_uses_axes_order() {
        // Strict `>` keeps the first max in AXES order [X, −X, Y, −Y, Z, −Z].
        assert_eq!(nearest_world_axis(Vec3::new(1.0, 1.0, 0.0)), Vec3::X);
        assert_eq!(nearest_world_axis(Vec3::new(0.0, 1.0, 1.0)), Vec3::Y);
        assert_eq!(nearest_world_axis(Vec3::new(-1.0, -1.0, -1.0)), Vec3::NEG_X);
    }

    #[test]
    fn player_mode_defaults_to_grounded() {
        let p = Player::default();
        assert!(matches!(p.mode, PlayerMode::Grounded { .. }));
        assert_eq!(p.anchor_up, Vec3::Y);
        assert!(p.pending_anchor.is_none());
        assert!(matches!(
            PlayerConfig::default().mode,
            PlayerMode::Grounded { .. }
        ));
    }

    #[test]
    fn anchored_mode_config_copies_to_player() {
        // Non-default value must propagate config → component.
        let config = PlayerConfig {
            mode: PlayerMode::FreeFlightAnchored,
            ..default()
        };
        let player = Player {
            mode: config.mode.clone(),
            ..default()
        };
        assert!(matches!(player.mode, PlayerMode::FreeFlightAnchored));
    }

    // ---- Frame-loop integration tests -------------------------------------
    //
    // Three Anchored behaviors are frame-loop properties, not pure functions:
    // a level horizon under diagonal input, mouse-look staying on the OLD
    // anchor while a switch animates, and `RollMode::Continuous` being inert.
    // These drive `player_look` through a headless `App`.

    /// Builds a headless app that runs `player_look` over one Anchored player
    /// starting from the identity transform (forward −Z, up +Y, right +X).
    fn anchored_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_message::<MouseMotion>();
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.insert_resource(Time::<()>::default());
        app.add_systems(Update, player_look);
        let entity = app
            .world_mut()
            .spawn((
                Player {
                    mode: PlayerMode::FreeFlightAnchored,
                    ..default()
                },
                Transform::default(),
            ))
            .id();
        (app, entity)
    }

    /// App running only [`player_cursor_system`], with a focused primary
    /// window and, optionally, a pause-menu state resource.
    fn cursor_app(pause: Option<PauseState>, locked: bool) -> (App, bevy::ecs::entity::Entity) {
        use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(Update, player_cursor_system);
        if let Some(state) = pause {
            app.insert_resource(State::new(state));
        }
        let window = app
            .world_mut()
            .spawn((
                Window {
                    focused: true,
                    ..default()
                },
                PrimaryWindow,
                CursorOptions {
                    grab_mode: if locked {
                        CursorGrabMode::Locked
                    } else {
                        CursorGrabMode::None
                    },
                    visible: !locked,
                    ..default()
                },
            ))
            .id();
        (app, window)
    }

    fn grab_mode(app: &App, window: bevy::ecs::entity::Entity) -> bevy::window::CursorGrabMode {
        app.world()
            .get::<bevy::window::CursorOptions>(window)
            .expect("window should still exist")
            .grab_mode
    }

    #[test]
    fn pause_menu_owns_escape_so_a_free_cursor_does_not_close_the_window() {
        let (mut app, window) = cursor_app(Some(PauseState::Playing), false);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);

        app.update();

        assert!(
            app.world().get_entity(window).is_ok(),
            "Escape belongs to the pause menu when it is installed"
        );
    }

    #[test]
    fn pause_menu_owns_escape_so_a_captured_cursor_is_not_released_here() {
        use bevy::window::CursorGrabMode;
        let (mut app, window) = cursor_app(Some(PauseState::Playing), true);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);

        app.update();

        // The pause menu releases it when it enters `Paused`.
        assert_eq!(grab_mode(&app, window), CursorGrabMode::Locked);
    }

    #[test]
    fn with_pause_menu_a_focused_click_captures_and_focus_loss_releases() {
        use bevy::window::CursorGrabMode;
        let (mut app, window) = cursor_app(Some(PauseState::Playing), false);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(grab_mode(&app, window), CursorGrabMode::Locked);

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        app.update();
        assert_eq!(grab_mode(&app, window), CursorGrabMode::None);
    }

    #[test]
    fn menu_clicks_do_not_capture_the_cursor_while_paused() {
        use bevy::window::CursorGrabMode;
        // The system is added without a run condition, as a game composing
        // the player systems by hand would.
        let (mut app, window) = cursor_app(Some(PauseState::Paused), false);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);

        app.update();

        assert_eq!(grab_mode(&app, window), CursorGrabMode::None);
    }

    #[test]
    fn player_systems_set_gates_the_plugin_systems() {
        use bevy::window::{CursorGrabMode, PrimaryWindow};
        let mut app = App::new();
        app.add_plugins(PlayerPlugin::<crate::voxel::DefaultVoxel>::new());
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>();
        // A game-owned condition on the whole plugin, without re-registering
        // its systems by hand.
        app.configure_sets(Update, PlayerSystems.run_if(|| false));
        let window = app
            .world_mut()
            .spawn((
                Window {
                    focused: true,
                    ..default()
                },
                PrimaryWindow,
            ))
            .id();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);

        // Only `Update`: the plugin's `Startup` systems touch the disk.
        app.world_mut().run_schedule(Update);

        assert_eq!(
            grab_mode(&app, window),
            CursorGrabMode::None,
            "a disabled PlayerSystems set must stop the cursor system"
        );
    }

    #[derive(Resource, Default)]
    struct GameplayInputRuns(u32);

    /// `PlayerPlugin` and a probe system in `GameplayInputSystems`. With
    /// `window`, a primary window with that focus and grab mode.
    fn gameplay_input_app(window: Option<(bool, bevy::window::CursorGrabMode)>) -> App {
        use bevy::window::{CursorOptions, PrimaryWindow};
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::input::InputPlugin)
            .add_plugins(crate::world::WorldPlugin)
            .add_plugins(PlayerPlugin::<crate::voxel::DefaultVoxel>::new());
        app.init_resource::<GameplayInputRuns>().add_systems(
            Update,
            (|mut runs: ResMut<GameplayInputRuns>| runs.0 += 1)
                .in_set(crate::world::GameplayInputSystems),
        );
        if let Some((focused, grab_mode)) = window {
            app.world_mut().spawn((
                Window {
                    focused,
                    ..default()
                },
                PrimaryWindow,
                CursorOptions {
                    grab_mode,
                    ..default()
                },
            ));
        }
        app
    }

    fn gameplay_input_ran(window: Option<(bool, bevy::window::CursorGrabMode)>) -> bool {
        let mut app = gameplay_input_app(window);
        // Only `Update`: the plugin's `Startup` systems touch the disk.
        app.world_mut().run_schedule(Update);
        app.world().resource::<GameplayInputRuns>().0 == 1
    }

    #[test]
    fn gameplay_input_runs_only_while_the_window_owns_input() {
        use bevy::window::CursorGrabMode;
        assert!(
            !gameplay_input_ran(Some((true, CursorGrabMode::None))),
            "free cursor"
        );
        assert!(
            !gameplay_input_ran(Some((false, CursorGrabMode::Locked))),
            "unfocused window"
        );
        assert!(
            gameplay_input_ran(Some((true, CursorGrabMode::Locked))),
            "captured"
        );
        assert!(gameplay_input_ran(None), "no primary window");
    }

    #[test]
    fn player_plugin_runs_without_the_audio_and_ui_plugins() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::input::InputPlugin)
            .add_plugins(crate::world::WorldPlugin)
            .add_plugins(PlayerPlugin::<crate::voxel::DefaultVoxel>::new());

        // `player_footstep_system` writes `SfxRequest`; an unregistered
        // message makes the schedule panic. Only `Update`: the plugin's
        // `Startup` systems touch the disk.
        app.world_mut().run_schedule(Update);
    }

    /// App with the whole [`PlayerPlugin`] whose world is `storage`,
    /// inserted after the plugin as a game would.
    fn storage_app(storage: crate::world::WorldStorage) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::input::InputPlugin)
            .add_plugins(crate::world::WorldPlugin)
            .add_plugins(PlayerPlugin::<crate::voxel::DefaultVoxel>::new())
            .insert_resource(storage);
        app.world_mut()
            .resource_mut::<PlayerConfig>()
            .spawn_position = Vec3::new(1.0, 2.0, 3.0);
        app
    }

    #[test]
    fn player_data_is_written_in_the_world_directory_of_the_storage() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = storage_app(crate::world::WorldStorage::new(dir.path(), "w"));

        app.update();

        assert_eq!(
            persistence::load_spawn_position(dir.path().join("w")),
            Some(Vec3::new(1.0, 2.0, 3.0))
        );
    }

    #[test]
    fn a_saved_spawn_is_read_from_the_world_directory_of_the_storage() {
        let dir = tempfile::tempdir().unwrap();
        persistence::save_spawn_position(Vec3::new(7.0, 8.0, 9.0), dir.path().join("w")).unwrap();
        let mut app = storage_app(crate::world::WorldStorage::new(dir.path(), "w"));

        app.update();

        assert_eq!(
            app.world().resource::<PlayerSpawnPoint>().0,
            Vec3::new(7.0, 8.0, 9.0)
        );
    }

    #[test]
    fn without_storage_the_player_reads_and_writes_no_file() {
        let dir = tempfile::tempdir().unwrap();
        persistence::save_spawn_position(Vec3::new(7.0, 8.0, 9.0), dir.path().join("w")).unwrap();
        let saved = std::fs::read(dir.path().join("w").join("player_data.json")).unwrap();
        let mut app = storage_app(crate::world::WorldStorage::new(dir.path(), "w"));
        app.insert_resource(crate::world::WorldStorage::disabled());

        app.update();
        app.world_mut().resource_mut::<PlayerSpawnPoint>().0 = Vec3::new(4.0, 5.0, 6.0);
        app.world_mut().write_message(AppExit::Success);
        app.update();

        // The spawn comes from the configuration, not from a file.
        assert_eq!(
            app.world().resource::<PlayerConfig>().spawn_position,
            Vec3::new(1.0, 2.0, 3.0)
        );
        assert_eq!(
            std::fs::read(dir.path().join("w").join("player_data.json")).unwrap(),
            saved
        );
    }

    #[test]
    fn focus_loss_releases_the_cursor_even_while_a_menu_is_open() {
        use bevy::window::CursorGrabMode;
        let (mut app, window) = cursor_app(Some(PauseState::Paused), true);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;

        app.update();

        assert_eq!(grab_mode(&app, window), CursorGrabMode::None);
    }

    #[test]
    fn without_pause_menu_escape_keeps_its_two_stage_behavior() {
        use bevy::window::CursorGrabMode;
        let (mut app, window) = cursor_app(None, true);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert_eq!(grab_mode(&app, window), CursorGrabMode::None);

        // Still held as "just pressed": the second stage closes the window.
        app.update();
        assert!(app.world().get_entity(window).is_err());
    }

    #[test]
    fn focus_loss_releases_capture_and_ignores_unfocused_click_and_escape() {
        use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(Update, player_cursor_system);
        let window = app
            .world_mut()
            .spawn((
                Window {
                    focused: false,
                    ..default()
                },
                PrimaryWindow,
                CursorOptions {
                    grab_mode: CursorGrabMode::Locked,
                    visible: false,
                    ..default()
                },
            ))
            .id();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        let cursor = app
            .world()
            .get::<CursorOptions>(window)
            .expect("unfocused Escape must not close the window");
        assert_eq!(cursor.grab_mode, CursorGrabMode::None);
        assert!(cursor.visible);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        app.update();
        assert_eq!(
            app.world().get::<CursorOptions>(window).unwrap().grab_mode,
            CursorGrabMode::None
        );
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(
            app.world().get::<CursorOptions>(window).unwrap().grab_mode,
            CursorGrabMode::Locked
        );
    }

    #[test]
    fn inactive_primary_window_discards_look_without_replaying_it() {
        use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
        let (mut app, player) = anchored_app();
        let window = app
            .world_mut()
            .spawn((
                Window {
                    focused: false,
                    ..default()
                },
                PrimaryWindow,
            ))
            .id();
        step(&mut app, Vec2::new(100.0, 20.0), &[KeyCode::KeyQ], 0.1);
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().rotation,
            Quat::IDENTITY
        );
        assert!(
            app.world()
                .get::<Player>(player)
                .unwrap()
                .snap_anim
                .is_none()
        );
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        app.world_mut()
            .get_mut::<CursorOptions>(window)
            .unwrap()
            .grab_mode = CursorGrabMode::Locked;
        step(&mut app, Vec2::ZERO, &[], 0.1);
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().rotation,
            Quat::IDENTITY
        );
        step(&mut app, Vec2::new(10.0, 0.0), &[], 0.1);
        assert_ne!(
            app.world().get::<Transform>(player).unwrap().rotation,
            Quat::IDENTITY
        );
    }

    #[test]
    fn spawning_player_leaves_cursor_free_until_focused_click() {
        use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
        let mut app = App::new();
        app.init_resource::<PlayerConfig>()
            .add_systems(Startup, spawn_player);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.update();
        let cursor = app.world().get::<CursorOptions>(window).unwrap();
        assert_eq!(cursor.grab_mode, CursorGrabMode::None);
        assert!(cursor.visible);
    }

    #[test]
    fn spawn_player_puts_the_viewer_at_the_spawn_position() {
        let spawn = Vec3::new(500.0, 20.0, -300.0);
        let mut app = App::new();
        app.insert_resource(PlayerConfig {
            spawn_position: spawn,
            ..default()
        })
        .init_resource::<ViewerPosition>()
        .add_systems(Startup, spawn_player);

        app.update();

        assert_eq!(app.world().resource::<ViewerPosition>().position, spawn);
    }

    #[test]
    fn spawn_player_works_without_a_viewer_position() {
        let mut app = App::new();
        app.init_resource::<PlayerConfig>()
            .add_systems(Startup, spawn_player);

        app.update();

        let mut players = app.world_mut().query::<&Player>();
        assert_eq!(players.iter(app.world()).count(), 1);
    }

    #[test]
    fn the_player_camera_is_the_interaction_camera() {
        let mut app = App::new();
        app.init_resource::<PlayerConfig>()
            .add_systems(Startup, spawn_player);
        app.update();
        let mut marked = app.world_mut().query_filtered::<(), (
            With<Player>,
            With<Camera3d>,
            With<crate::world::InteractionCamera>,
        )>();
        assert_eq!(marked.iter(app.world()).count(), 1);
    }

    #[test]
    fn rebinding_movement_changes_what_moves_the_player() {
        use crate::world::{InputAction, InputBindings};
        let mut bindings = InputBindings::default();
        bindings.set(InputAction::MoveForward, [KeyCode::ArrowUp]);

        let (mut app, player) = movement_app(None, Vec3::ZERO);
        app.insert_resource(bindings.clone());
        assert_eq!(speed_after_step(&mut app, player, &[KeyCode::KeyW]), 0.0);

        let (mut app, player) = movement_app(None, Vec3::ZERO);
        app.insert_resource(bindings);
        assert!(speed_after_step(&mut app, player, &[KeyCode::ArrowUp]) > 0.0);
    }

    /// App with the whole [`PlayerPlugin`] and one player placed by hand.
    /// Runs only `Update`: the plugin's `Startup` systems touch the disk.
    fn plugin_app_with_player(position: Vec3) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::input::InputPlugin)
            .add_plugins(crate::world::WorldPlugin)
            .add_plugins(PlayerPlugin::<crate::voxel::DefaultVoxel>::new());
        let player = app
            .world_mut()
            .spawn((Player::default(), Transform::from_translation(position)))
            .id();
        (app, player)
    }

    fn health(app: &App, player: Entity) -> f32 {
        let registry = app.world().resource::<crate::stats::StatRegistry>();
        app.world()
            .get::<crate::stats::StatSet>(player)
            .unwrap()
            .get("health", registry)
            .unwrap()
    }

    fn max_health(app: &App) -> f32 {
        app.world()
            .resource::<crate::stats::StatRegistry>()
            .require("health")
            .unwrap()
            .max_value()
    }

    fn set_health(app: &mut App, player: Entity, value: f32) {
        app.world_mut()
            .resource_scope(|world, registry: Mut<crate::stats::StatRegistry>| {
                world
                    .get_mut::<crate::stats::StatSet>(player)
                    .unwrap()
                    .set("health", value, &registry)
                    .unwrap();
            });
    }

    fn spawn_point(app: &App) -> Vec3 {
        app.world().resource::<PlayerSpawnPoint>().0
    }

    #[test]
    fn a_death_by_damage_brings_the_player_to_the_spawn_point_at_rest() {
        let spawn = Vec3::new(40.0, 12.0, -8.0);
        let (mut app, player) = plugin_app_with_player(Vec3::new(900.0, -70.0, 300.0));
        app.insert_resource(PlayerSpawnPoint(spawn));
        app.world_mut().get_mut::<Player>(player).unwrap().velocity = Vec3::new(6.0, 0.0, -2.0);
        app.world_mut()
            .write_message(PlayerDamaged { amount: 1000.0 });

        // One frame: the death is resolved in the frame it happens.
        app.world_mut().run_schedule(Update);

        let world = app.world();
        assert_eq!(world.get::<Transform>(player).unwrap().translation, spawn);
        assert_eq!(world.get::<Player>(player).unwrap().velocity, Vec3::ZERO);
        assert_eq!(world.resource::<ViewerPosition>().position, spawn);
        assert_eq!(health(&app, player), max_health(&app));
    }

    fn respawns(app: &mut App) -> Vec<PlayerRespawned> {
        app.world_mut()
            .resource_mut::<Messages<PlayerRespawned>>()
            .drain()
            .collect()
    }

    #[test]
    fn a_death_reports_where_the_player_died() {
        let died_at = Vec3::new(900.0, -70.0, 300.0);
        let (mut app, _) = plugin_app_with_player(died_at);
        let spawn = spawn_point(&app);
        app.world_mut()
            .write_message(PlayerDamaged { amount: 1000.0 });

        app.world_mut().run_schedule(Update);

        assert_eq!(
            respawns(&mut app),
            vec![PlayerRespawned {
                died_at,
                respawn_at: spawn
            }]
        );
    }

    #[test]
    fn a_death_sent_by_the_game_respawns_the_player() {
        let (mut app, player) = plugin_app_with_player(Vec3::new(0.0, 0.0, 500.0));
        let spawn = spawn_point(&app);
        set_health(&mut app, player, 3.0);
        app.world_mut().write_message(PlayerDied);

        app.world_mut().run_schedule(Update);

        let world = app.world();
        assert_eq!(world.get::<Transform>(player).unwrap().translation, spawn);
        assert_eq!(health(&app, player), max_health(&app));
    }

    #[test]
    fn health_set_to_zero_by_the_game_respawns_the_player() {
        let (mut app, player) = plugin_app_with_player(Vec3::new(0.0, 0.0, 500.0));
        let spawn = spawn_point(&app);
        set_health(&mut app, player, 0.0);

        app.world_mut().run_schedule(Update);

        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            spawn
        );
        assert_eq!(respawns(&mut app).len(), 1);
    }

    #[test]
    fn a_game_stat_at_its_minimum_kills_and_respawns_in_the_same_frame() {
        let (mut app, player) = plugin_app_with_player(Vec3::new(0.0, 0.0, 500.0));
        let spawn = spawn_point(&app);
        app.world_mut()
            .resource_mut::<crate::stats::StatRegistry>()
            .register(crate::stats::StatDefinition::new("oxygen", 1.0).bounds(0.0, 1.0))
            .unwrap();

        fn drain_oxygen(
            registry: Res<crate::stats::StatRegistry>,
            mut players: Query<&mut crate::stats::StatSet, With<Player>>,
            mut changed: MessageWriter<crate::stats::StatChanged>,
        ) {
            for mut stats in &mut players {
                crate::stats::drain_stat("oxygen", 5.0, &registry, &mut stats, &mut changed)
                    .unwrap();
            }
        }
        fn suffocate(
            mut changed: bevy::ecs::message::MessageReader<crate::stats::StatChanged>,
            mut died: MessageWriter<PlayerDied>,
        ) {
            for change in changed.read() {
                if change.id.as_str() == "oxygen" && change.reached_min() {
                    died.write(PlayerDied);
                }
            }
        }
        app.add_systems(
            Update,
            (drain_oxygen, suffocate)
                .chain()
                .before(PlayerRespawnSystems),
        );

        app.world_mut().run_schedule(Update);

        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            spawn
        );
        assert_eq!(respawns(&mut app).len(), 1);
    }

    #[test]
    fn a_respawn_keeps_where_the_player_was_looking() {
        let (mut app, player) = plugin_app_with_player(Vec3::new(0.0, 0.0, 500.0));
        let looking = Quat::from_rotation_y(1.2);
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .rotation = looking;
        app.world_mut().write_message(PlayerDied);

        app.world_mut().run_schedule(Update);

        assert_eq!(
            app.world().get::<Transform>(player).unwrap().rotation,
            looking
        );
    }

    #[test]
    fn a_respawn_goes_to_the_point_the_game_moved_at_runtime() {
        let checkpoint = Vec3::new(-250.0, 64.0, 75.0);
        let (mut app, player) = plugin_app_with_player(Vec3::new(0.0, 0.0, 500.0));
        // `PlayerConfig::spawn_position` keeps its default.
        app.insert_resource(PlayerSpawnPoint(checkpoint));
        app.world_mut().write_message(PlayerDied);

        app.world_mut().run_schedule(Update);

        let world = app.world();
        assert_eq!(
            world.get::<Transform>(player).unwrap().translation,
            checkpoint
        );
        assert_eq!(world.resource::<ViewerPosition>().position, checkpoint);
    }

    #[test]
    fn two_deaths_in_one_frame_are_one_respawn_with_the_real_place() {
        let died_at = Vec3::new(12.0, 34.0, 56.0);
        let (mut app, _) = plugin_app_with_player(died_at);
        app.world_mut().write_message(PlayerDied);
        app.world_mut().write_message(PlayerDied);

        app.world_mut().run_schedule(Update);

        let respawns = respawns(&mut app);
        assert_eq!(respawns.len(), 1);
        assert_eq!(respawns[0].died_at, died_at);
    }

    #[test]
    fn a_frame_without_a_death_respawns_nobody() {
        let position = Vec3::new(12.0, 34.0, 56.0);
        let (mut app, player) = plugin_app_with_player(position);

        app.world_mut().run_schedule(Update);

        assert!(respawns(&mut app).is_empty());
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            position
        );
    }

    #[test]
    fn a_death_while_paused_does_not_wait_for_the_menu() {
        let (mut app, player) = plugin_app_with_player(Vec3::new(0.0, 0.0, 500.0));
        let spawn = spawn_point(&app);
        app.insert_resource(State::new(PauseState::Paused));
        app.world_mut()
            .write_message(PlayerDamaged { amount: 1000.0 });

        app.world_mut().run_schedule(Update);

        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            spawn
        );
    }

    #[test]
    fn a_lethal_fall_reports_the_place_of_the_fall_and_respawns_once() {
        let landed_at = Vec3::new(5.0, 2.0, 5.0);
        let (mut app, player) = plugin_app_with_player(landed_at);
        let spawn = spawn_point(&app);
        {
            let mut p = app.world_mut().get_mut::<Player>(player).unwrap();
            p.spawn_immune = false;
            p.impact_speed = 500.0;
        }

        // Only the two systems of a fall death: the movement chain of the
        // plugin would overwrite the landing this test sets by hand.
        let mut schedule = Schedule::default();
        schedule.add_systems((player_fall_damage, health_system, respawn_system).chain());
        schedule.run(app.world_mut());

        let world = app.world();
        assert_eq!(world.get::<Transform>(player).unwrap().translation, spawn);
        let p = world.get::<Player>(player).unwrap();
        assert!(p.spawn_immune, "the landing after a respawn must be free");
        assert!(!p.world_loaded, "gravity must wait for the terrain");
        assert_eq!(
            respawns(&mut app),
            vec![PlayerRespawned {
                died_at: landed_at,
                respawn_at: spawn
            }]
        );
        let died: Vec<PlayerDied> = app
            .world_mut()
            .resource_mut::<Messages<PlayerDied>>()
            .drain()
            .collect();
        assert_eq!(died.len(), 1, "one fall is one death");
    }

    /// The `TypeId` a system keeps inside a built schedule.
    fn system_type<M>(system: impl IntoSystem<(), (), M>) -> std::any::TypeId {
        bevy::ecs::system::System::type_id(&IntoSystem::into_system(system))
    }

    /// Builds `schedule` and returns the systems of `wanted` in the order it
    /// runs them, and the pairs of them that touch the same data with no
    /// order between them.
    fn run_order_and_ambiguities(
        schedule: &mut Schedule,
        world: &mut World,
        wanted: &[std::any::TypeId],
    ) -> (Vec<std::any::TypeId>, Vec<[std::any::TypeId; 2]>) {
        use bevy::ecs::system::System;
        schedule.initialize(world).unwrap();
        // The built schedule holds the systems; the graph keeps only keys.
        let runs: Vec<_> = schedule
            .systems()
            .unwrap()
            .map(|(key, system)| (key, System::type_id(&**system)))
            .collect();
        let type_of = |key| runs.iter().find(|(k, _)| *k == key).unwrap().1;
        let order = runs
            .iter()
            .map(|(_, id)| *id)
            .filter(|id| wanted.contains(id))
            .collect();
        let ambiguities = schedule
            .graph()
            .conflicting_systems()
            .iter()
            .map(|(a, b, _)| [type_of(*a), type_of(*b)])
            .filter(|pair| pair.iter().all(|id| wanted.contains(id)))
            .collect();
        (order, ambiguities)
    }

    /// Damage, death and respawn of one frame, in the order `PlayerPlugin`
    /// must run them.
    fn death_systems_in_order() -> [std::any::TypeId; 4] {
        [
            system_type(player_fall_damage),
            system_type(health_system),
            system_type(respawn_system),
            system_type(player_sync_viewer),
        ]
    }

    #[test]
    fn the_plugin_orders_damage_death_and_respawn_explicitly() {
        // Not by running a frame: without the explicit order the scheduler
        // may still pick the right one. Without an order the systems, which
        // share data, are reported as ambiguous; an order that only comes
        // from other systems of the schedule can be the wrong one, so the
        // run order is checked too.
        let (mut app, _) = plugin_app_with_player(Vec3::ZERO);
        let expected = death_systems_in_order();

        let mut update = app
            .world_mut()
            .resource_mut::<Schedules>()
            .remove(Update)
            .unwrap();

        let (order, ambiguities) =
            run_order_and_ambiguities(&mut update, app.world_mut(), &expected);

        assert!(
            ambiguities.is_empty(),
            "systems of a death without an explicit order: {ambiguities:?}"
        );
        assert_eq!(order, expected, "systems of a death run out of order");
    }

    #[test]
    fn the_death_systems_are_ambiguous_without_an_explicit_order() {
        // Proves the test above can fail: each system shares data with the
        // next one, so dropping an order between them is reported.
        let (mut app, _) = plugin_app_with_player(Vec3::ZERO);
        let expected = death_systems_in_order();
        let mut schedule = Schedule::default();
        schedule.add_systems((
            player_fall_damage,
            health_system,
            respawn_system,
            player_sync_viewer,
        ));

        let (_, ambiguities) = run_order_and_ambiguities(&mut schedule, app.world_mut(), &expected);

        for pair in expected.windows(2) {
            assert!(
                ambiguities
                    .iter()
                    .any(|found| found.contains(&pair[0]) && found.contains(&pair[1])),
                "{pair:?} share no data, so their order is not checked"
            );
        }
    }

    #[test]
    fn a_fall_takes_its_damage_once() {
        let (mut app, player) = plugin_app_with_player(Vec3::ZERO);
        let (max, safe) = (
            max_health(&app),
            app.world().resource::<PlayerConfig>().fall_safe_speed,
        );
        {
            let mut p = app.world_mut().get_mut::<Player>(player).unwrap();
            p.spawn_immune = false;
            // Two points over the safe speed: 4 points of damage.
            p.impact_speed = safe + 2.0;
        }

        let mut schedule = Schedule::default();
        schedule.add_systems((player_fall_damage, health_system, respawn_system).chain());
        schedule.run(app.world_mut());

        assert_eq!(health(&app, player), max - 4.0);
        let damaged: Vec<PlayerDamaged> = app
            .world_mut()
            .resource_mut::<Messages<PlayerDamaged>>()
            .drain()
            .collect();
        assert_eq!(damaged.len(), 1);
        assert_eq!(damaged[0].amount, 4.0);
    }

    #[test]
    fn damage_taken_scales_fall_damage() {
        let (mut app, player) = plugin_app_with_player(Vec3::ZERO);
        let (max, safe) = (
            max_health(&app),
            app.world().resource::<PlayerConfig>().fall_safe_speed,
        );
        app.insert_resource(PlayerModifiers {
            damage_taken: 0.5,
            ..default()
        });
        {
            let mut p = app.world_mut().get_mut::<Player>(player).unwrap();
            p.spawn_immune = false;
            // Four points over the safe speed: 8 points of damage before the
            // multiplier, a hard landing that does not kill.
            p.impact_speed = safe + 4.0;
        }

        let mut schedule = Schedule::default();
        schedule.add_systems((player_fall_damage, health_system, respawn_system).chain());
        schedule.run(app.world_mut());

        // The message carries the full damage; the multiplier halves what is
        // taken from the health.
        let damaged: Vec<PlayerDamaged> = app
            .world_mut()
            .resource_mut::<Messages<PlayerDamaged>>()
            .drain()
            .collect();
        assert_eq!(damaged.len(), 1);
        assert_eq!(damaged[0].amount, 8.0);
        assert_eq!(health(&app, player), max - 4.0);
        let changed: Vec<crate::stats::StatChanged> = app
            .world_mut()
            .resource_mut::<Messages<crate::stats::StatChanged>>()
            .drain()
            .collect();
        assert_eq!(changed.len(), 1);
        assert_eq!((changed[0].previous, changed[0].current), (max, max - 4.0));
    }

    #[test]
    fn the_player_has_a_default_health_stat_of_twenty() {
        let (app, player) = plugin_app_with_player(Vec3::ZERO);
        assert_eq!(health(&app, player), 20.0);
        assert_eq!(max_health(&app), 20.0);
    }

    #[test]
    fn a_health_stat_defined_by_the_game_is_kept() {
        let mut app = App::new();
        let mut registry = crate::stats::StatRegistry::default();
        registry
            .register(crate::stats::StatDefinition::new("health", 40.0).bounds(0.0, 40.0))
            .unwrap();
        app.insert_resource(registry)
            .add_plugins(MinimalPlugins)
            .add_plugins(bevy::input::InputPlugin)
            .add_plugins(crate::world::WorldPlugin)
            .add_plugins(PlayerPlugin::<crate::voxel::DefaultVoxel>::new());
        let player = app
            .world_mut()
            .spawn((Player::default(), Transform::default()))
            .id();
        app.world_mut().write_message(PlayerDamaged { amount: 5.0 });

        app.world_mut().run_schedule(Update);

        assert_eq!(max_health(&app), 40.0);
        assert_eq!(health(&app, player), 35.0);
    }

    #[test]
    fn the_health_stat_id_comes_from_the_config() {
        let mut app = App::new();
        app.insert_resource(PlayerConfig {
            health_stat: crate::stats::StatId::new("hull"),
            ..default()
        })
        .add_plugins(MinimalPlugins)
        .add_plugins(bevy::input::InputPlugin)
        .add_plugins(crate::world::WorldPlugin)
        .add_plugins(PlayerPlugin::<crate::voxel::DefaultVoxel>::new());
        let player = app
            .world_mut()
            .spawn((Player::default(), Transform::default()))
            .id();
        app.world_mut().write_message(PlayerDamaged { amount: 3.0 });

        app.world_mut().run_schedule(Update);

        let registry = app.world().resource::<crate::stats::StatRegistry>();
        let stats = app.world().get::<crate::stats::StatSet>(player).unwrap();
        assert_eq!(stats.get("hull", registry).unwrap(), 17.0);
        assert!(!registry.contains_id("health"));
    }

    #[test]
    fn a_respawn_works_in_an_app_without_the_player_resources() {
        let mut app = App::new();
        app.add_message::<PlayerDied>()
            .add_systems(Update, respawn_system);
        app.world_mut().write_message(PlayerDied);

        app.update();
    }

    #[test]
    fn a_respawn_without_a_player_entity_moves_the_viewer() {
        let viewer_was = Vec3::new(70.0, 0.0, 0.0);
        let spawn = Vec3::new(1.0, 2.0, 3.0);
        let mut app = App::new();
        app.add_message::<PlayerDied>()
            .add_message::<PlayerRespawned>()
            .insert_resource(ViewerPosition {
                position: viewer_was,
            })
            .insert_resource(PlayerConfig {
                spawn_position: spawn,
                ..default()
            })
            .add_systems(Update, respawn_system);
        app.world_mut().write_message(PlayerDied);

        app.update();

        assert_eq!(app.world().resource::<ViewerPosition>().position, spawn);
        assert_eq!(
            respawns(&mut app),
            vec![PlayerRespawned {
                died_at: viewer_was,
                respawn_at: spawn
            }]
        );
    }

    #[test]
    fn the_viewer_follows_a_player_whose_input_is_not_active() {
        use bevy::window::PrimaryWindow;
        let position = Vec3::new(500.0, 20.0, -300.0);
        let (mut app, _) = plugin_app_with_player(position);
        // A window with a free cursor: `player_move` returns before its own
        // write to `ViewerPosition`.
        app.world_mut().spawn((Window::default(), PrimaryWindow));

        app.world_mut().run_schedule(Update);

        assert_eq!(app.world().resource::<ViewerPosition>().position, position);
    }

    #[test]
    fn the_viewer_follows_the_player_while_gameplay_is_paused() {
        let position = Vec3::new(-64.0, 8.0, 128.0);
        let (mut app, player) = plugin_app_with_player(Vec3::ZERO);
        // What a pause menu does: the movement chain stops running.
        app.insert_resource(State::new(PauseState::Paused));
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation = position;

        app.world_mut().run_schedule(Update);

        assert_eq!(app.world().resource::<ViewerPosition>().position, position);
    }

    #[test]
    fn a_pause_leaves_the_player_at_rest() {
        let (mut app, player) = plugin_app_with_player(Vec3::ZERO);
        {
            let mut p = app.world_mut().get_mut::<Player>(player).unwrap();
            p.velocity = Vec3::new(8.0, 0.0, -3.0);
            p.vertical_velocity = -12.0;
        }
        app.insert_resource(State::new(PauseState::Paused));

        app.world_mut().run_schedule(Update);

        let p = app.world().get::<Player>(player).unwrap();
        assert_eq!(p.velocity, Vec3::ZERO, "no coasting after the resume");
        assert_eq!(p.vertical_velocity, 0.0);
    }

    #[test]
    fn a_pause_set_by_the_game_without_the_menu_stops_the_player() {
        let (mut app, player) = plugin_app_with_player(Vec3::ZERO);
        app.add_plugins((bevy::state::app::StatesPlugin, crate::pause::PausePlugin));
        app.update();
        app.world_mut().get_mut::<Player>(player).unwrap().velocity = Vec3::X * 8.0;
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(PauseState::Paused);

        app.update();
        app.update();

        let p = app.world().get::<Player>(player).unwrap();
        assert_eq!(p.velocity, Vec3::ZERO);
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            Vec3::ZERO,
            "no movement while paused"
        );
    }

    #[test]
    fn while_playing_the_velocity_is_not_reset() {
        let mut world = World::new();
        world.insert_resource(State::new(PauseState::Playing));
        let player = world
            .spawn(Player {
                velocity: Vec3::X * 8.0,
                ..default()
            })
            .id();
        let mut schedule = Schedule::default();
        schedule.add_systems(player_rest_while_paused.run_if(not(gameplay_active)));

        schedule.run(&mut world);

        assert_eq!(world.get::<Player>(player).unwrap().velocity, Vec3::X * 8.0);
    }

    /// App running only [`player_move`] with one free-flight player and no
    /// window, so synthetic input is active.
    fn movement_app(config: Option<PlayerMovementConfig>, velocity: Vec3) -> (App, Entity) {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time>()
            .init_resource::<ViewerPosition>()
            .init_resource::<ChunkManager>()
            .init_resource::<PlayerCrouching>()
            .add_systems(Update, player_move::<crate::voxel::DefaultVoxel>);
        if let Some(config) = config {
            app.insert_resource(config);
        }
        let player = app
            .world_mut()
            .spawn((
                Player {
                    velocity,
                    ..default()
                },
                Transform::default(),
            ))
            .id();
        (app, player)
    }

    /// Advances 0.1 s with `keys` held and returns the player's speed.
    fn speed_after_step(app: &mut App, player: Entity, keys: &[KeyCode]) -> f32 {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(100));
        for key in keys {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(*key);
        }
        app.update();
        app.world().get::<Player>(player).unwrap().velocity.length()
    }

    /// Advances 0.1 s and returns how far the player moved.
    fn distance_after_step(app: &mut App, player: Entity) -> f32 {
        let before = app.world().get::<Transform>(player).unwrap().translation;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(100));
        app.update();
        let after = app.world().get::<Transform>(player).unwrap().translation;
        after.distance(before)
    }

    fn waiting_for_chunks() -> Option<PlayerMovementConfig> {
        Some(PlayerMovementConfig {
            wait_for_chunks: true,
            ..default()
        })
    }

    /// Registers every chunk in a 3×3×3 block around the origin as loaded.
    fn load_chunks_around_origin(app: &mut App) {
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    let entity = app.world_mut().spawn_empty().id();
                    app.world_mut()
                        .resource_mut::<ChunkManager>()
                        .register(IVec3::new(x, y, z), entity);
                }
            }
        }
    }

    #[test]
    fn by_default_the_player_moves_into_chunks_that_are_not_loaded() {
        let (mut app, player) = movement_app(None, Vec3::X * 10.0);
        assert!(!PlayerMovementConfig::default().wait_for_chunks);

        assert!(distance_after_step(&mut app, player) > 0.0);
    }

    #[test]
    fn a_waiting_player_does_not_move_into_chunks_that_are_not_loaded() {
        let (mut app, player) = movement_app(waiting_for_chunks(), Vec3::X * 10.0);

        assert_eq!(distance_after_step(&mut app, player), 0.0);
        // The streaming origin stays on the player, so the chunks get loaded.
        assert_eq!(
            app.world().resource::<ViewerPosition>().position,
            app.world().get::<Transform>(player).unwrap().translation
        );
    }

    #[test]
    fn a_waiting_player_moves_once_the_chunks_around_it_are_loaded() {
        let (mut app, player) = movement_app(waiting_for_chunks(), Vec3::X * 10.0);
        assert_eq!(distance_after_step(&mut app, player), 0.0);

        load_chunks_around_origin(&mut app);

        assert!(distance_after_step(&mut app, player) > 0.0);
    }

    #[test]
    fn a_waiting_player_needs_every_chunk_its_capsule_touches() {
        let (mut app, player) = movement_app(waiting_for_chunks(), Vec3::X * 10.0);
        load_chunks_around_origin(&mut app);
        // At a chunk corner the capsule reaches into the neighbors.
        let near_edge = Vec3::new(31.9, 8.0, 8.0);
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation = near_edge;

        // Chunk (2, 0, 0) is not loaded and the capsule would reach into it.
        assert_eq!(distance_after_step(&mut app, player), 0.0);
    }

    #[test]
    fn a_waiting_grounded_player_does_not_build_up_fall_speed() {
        let (mut app, player) = movement_app(waiting_for_chunks(), Vec3::ZERO);
        {
            let mut p = app.world_mut().get_mut::<Player>(player).unwrap();
            p.mode = PlayerMode::Grounded {
                gravity: 20.0,
                jump_speed: 8.0,
            };
            p.world_loaded = true;
        }

        for _ in 0..5 {
            assert_eq!(distance_after_step(&mut app, player), 0.0);
        }

        let p = app.world().get::<Player>(player).unwrap();
        assert_eq!(p.vertical_velocity, 0.0);
    }

    /// App running [`player_move`] and then [`player_resolve_collision`] over
    /// one solid chunk at the origin, with a grounded player `gap` units above
    /// its top face at `x`/`z`, falling at `fall_speed`.
    fn falling_app(x: f32, z: f32, gap: f32, fall_speed: f32) -> (App, Entity) {
        use crate::voxel::DefaultVoxel;
        let (mut app, player) = movement_app(None, Vec3::ZERO);
        app.add_systems(
            Update,
            player_resolve_collision::<DefaultVoxel>.after(player_move::<DefaultVoxel>),
        );
        app.world_mut().spawn((
            crate::test_support::filled_chunk(DefaultVoxel::Stone),
            Transform::default(),
        ));
        {
            let mut p = app.world_mut().get_mut::<Player>(player).unwrap();
            p.mode = PlayerMode::Grounded {
                gravity: 20.0,
                jump_speed: 8.0,
            };
            p.world_loaded = true;
            p.vertical_velocity = -fall_speed;
        }
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation = Vec3::new(x, resting_height() + gap, z);
        (app, player)
    }

    /// Height of a standing player's center on the top face of the chunk.
    fn resting_height() -> f32 {
        CHUNK_SIZE as f32 * VOXEL_SIZE + PLAYER_HALF_HEIGHT + PLAYER_RADIUS
    }

    fn advance(app: &mut App, millis: u64) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(millis));
        app.update();
    }

    #[test]
    fn a_fast_landing_in_a_long_frame_ends_on_the_surface_where_it_fell() {
        // The speed of a 40-unit fall under gravity 20, in a frame of 12 FPS:
        // the capsule would travel more than two voxels into the ground.
        for (x, z) in [(8.0, 8.0), (8.6, 8.6), (8.5, 8.5), (3.25, 12.9)] {
            let (mut app, player) = falling_app(x, z, 0.1, 28.0);

            advance(&mut app, 83);

            let position = app.world().get::<Transform>(player).unwrap().translation;
            assert!(
                (position.x - x).abs() < 1e-3 && (position.z - z).abs() < 1e-3,
                "fell at {x}/{z}, landed at {position:?}"
            );
            assert!(
                (position.y - resting_height()).abs() < 1e-2,
                "fell at {x}/{z}, landed at {position:?}"
            );
            let p = app.world().get::<Player>(player).unwrap();
            assert!(p.on_ground);
            assert_eq!(p.vertical_velocity, 0.0);
        }
    }

    #[test]
    fn a_fast_flight_into_a_wall_in_a_long_frame_stops_at_the_wall() {
        use crate::voxel::DefaultVoxel;
        let (mut app, player) = movement_app(None, Vec3::X * 40.0);
        app.add_systems(
            Update,
            player_resolve_collision::<DefaultVoxel>.after(player_move::<DefaultVoxel>),
        );
        app.world_mut().spawn((
            crate::test_support::filled_chunk(DefaultVoxel::Stone),
            Transform::default(),
        ));
        // In front of the chunk's -X face, level with its middle.
        let start = Vec3::new(-1.0, 8.3, 8.0);
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation = start;

        advance(&mut app, 100);

        let position = app.world().get::<Transform>(player).unwrap().translation;
        assert!(
            (position.x + PLAYER_RADIUS).abs() < 1e-3,
            "stopped at {position:?}"
        );
        assert!(
            (position.y - start.y).abs() < 1e-3 && (position.z - start.z).abs() < 1e-3,
            "stopped at {position:?}"
        );
    }

    #[test]
    fn a_fast_landing_records_the_speed_of_the_fall() {
        let (mut app, player) = falling_app(8.0, 8.0, 0.1, 28.0);

        advance(&mut app, 83);

        let p = app.world().get::<Player>(player).unwrap();
        // Gravity of this frame is added before the landing.
        assert!((p.impact_speed - (28.0 + 20.0 * 0.083)).abs() < 1e-3);
    }

    #[test]
    fn a_fast_landing_keeps_the_horizontal_movement_of_its_frame() {
        let (mut app, player) = falling_app(4.0, 8.0, 0.1, 28.0);
        app.world_mut().get_mut::<Player>(player).unwrap().velocity = Vec3::X * 6.0;

        advance(&mut app, 83);

        let position = app.world().get::<Transform>(player).unwrap().translation;
        let speed = app.world().get::<Player>(player).unwrap().velocity.x;
        assert!(
            (position.x - (4.0 + speed * 0.083)).abs() < 1e-3,
            "{position:?}"
        );
        assert!((position.z - 8.0).abs() < 1e-3, "{position:?}");
        assert!((position.y - resting_height()).abs() < 1e-2, "{position:?}");
    }

    #[test]
    fn player_chunks_loaded_checks_the_volume_of_the_capsule() {
        let mut manager = ChunkManager::default();
        let middle = Vec3::splat(8.0);
        assert!(!player_chunks_loaded(middle, &manager));

        manager.register(IVec3::ZERO, Entity::PLACEHOLDER);
        assert!(player_chunks_loaded(middle, &manager));
        // Closer to the face than the capsule is long: the neighbor counts.
        assert!(!player_chunks_loaded(Vec3::new(15.5, 8.0, 8.0), &manager));
    }

    #[test]
    fn movement_config_defaults_match_the_built_in_feel() {
        let config = PlayerMovementConfig::default();
        assert_eq!(config.acceleration, 12.0);
        assert_eq!(config.deceleration, 7.0);
        assert_eq!(config.impact_speed_threshold, 1.0);

        // Without the resource the systems behave exactly like the default.
        let (mut bare, bare_player) = movement_app(None, Vec3::ZERO);
        let (mut with, with_player) = movement_app(Some(config), Vec3::ZERO);
        assert_eq!(
            speed_after_step(&mut bare, bare_player, &[KeyCode::KeyW]),
            speed_after_step(&mut with, with_player, &[KeyCode::KeyW]),
        );
    }

    #[test]
    fn acceleration_controls_how_fast_speed_builds() {
        let slow = PlayerMovementConfig {
            acceleration: 1.0,
            ..default()
        };
        let (mut app, player) = movement_app(Some(slow), Vec3::ZERO);

        let speed = speed_after_step(&mut app, player, &[KeyCode::KeyW]);

        // One 0.1 s step at rate 1.0 covers a tenth of the way to full speed.
        let full = Player::default().speed;
        assert!((speed - 0.1 * full).abs() < 1e-4, "speed was {speed}");
    }

    #[test]
    fn deceleration_controls_how_fast_the_player_stops() {
        let coast = PlayerMovementConfig {
            deceleration: 1.0,
            ..default()
        };
        let (mut app, player) = movement_app(Some(coast), Vec3::Z);

        let speed = speed_after_step(&mut app, player, &[]);

        assert!((speed - 0.9).abs() < 1e-4, "speed was {speed}");
    }

    #[test]
    fn unusable_movement_rates_fall_back_to_the_defaults() {
        let broken = PlayerMovementConfig {
            acceleration: f32::NAN,
            deceleration: -3.0,
            ..default()
        };
        let (mut app, player) = movement_app(Some(broken), Vec3::ZERO);
        let (mut reference, reference_player) = movement_app(None, Vec3::ZERO);

        assert_eq!(
            speed_after_step(&mut app, player, &[KeyCode::KeyW]),
            speed_after_step(&mut reference, reference_player, &[KeyCode::KeyW]),
        );
        let (mut app, player) = movement_app(Some(broken), Vec3::Z);
        let (mut reference, reference_player) = movement_app(None, Vec3::Z);
        assert_eq!(
            speed_after_step(&mut app, player, &[]),
            speed_after_step(&mut reference, reference_player, &[]),
        );
    }

    /// App running only [`player_resolve_collision`] over one solid chunk at
    /// the origin, with a free-flight player sunk slightly into its top face.
    fn impact_app(register_message: bool) -> (App, Entity) {
        use crate::voxel::DefaultVoxel;
        let mut app = App::new();
        app.init_resource::<ChunkManager>();
        if register_message {
            app.add_message::<PlayerImpact>();
        }
        app.add_systems(Update, player_resolve_collision::<DefaultVoxel>);
        app.world_mut().spawn((
            crate::test_support::filled_chunk(DefaultVoxel::Stone),
            Transform::default(),
        ));
        let player = app
            .world_mut()
            .spawn((Player::default(), Transform::default()))
            .id();
        (app, player)
    }

    /// Puts the player 0.05 units into the top face, moving at `velocity`.
    fn sink_into_top(app: &mut App, player: Entity, velocity: Vec3) {
        let top = CHUNK_SIZE as f32 * VOXEL_SIZE;
        let resting_y = top + PLAYER_HALF_HEIGHT + PLAYER_RADIUS;
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation = Vec3::new(8.5, resting_y - 0.05, 8.5);
        app.world_mut().get_mut::<Player>(player).unwrap().velocity = velocity;
    }

    fn drain_impacts(app: &mut App) -> Vec<PlayerImpact> {
        app.world_mut()
            .resource_mut::<Messages<PlayerImpact>>()
            .drain()
            .collect()
    }

    #[test]
    fn flying_into_terrain_reports_one_impact_with_normal_and_speed() {
        let (mut app, player) = impact_app(true);
        sink_into_top(&mut app, player, Vec3::new(0.0, -5.0, 0.0));

        app.update();

        let impacts = drain_impacts(&mut app);
        assert_eq!(impacts.len(), 1);
        let impact = impacts[0];
        assert!(
            impact.normal.distance(Vec3::Y) < 1e-3,
            "{:?}",
            impact.normal
        );
        assert!((impact.speed - 5.0).abs() < 1e-3, "{}", impact.speed);
        assert_eq!(
            impact.position,
            app.world().get::<Transform>(player).unwrap().translation
        );

        // Still pressed against the surface: no second report.
        sink_into_top(&mut app, player, Vec3::new(0.0, -5.0, 0.0));
        app.update();
        assert!(drain_impacts(&mut app).is_empty());

        // Contact ends, then a new hit is reported again.
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation
            .y += 10.0;
        app.update();
        sink_into_top(&mut app, player, Vec3::new(0.0, -3.0, 0.0));
        app.update();
        let impacts = drain_impacts(&mut app);
        assert_eq!(impacts.len(), 1);
        assert!((impacts[0].speed - 3.0).abs() < 1e-3);
    }

    #[test]
    fn only_the_speed_into_the_surface_counts() {
        let (mut app, player) = impact_app(true);
        // Fast along the surface, slow into it.
        sink_into_top(&mut app, player, Vec3::new(9.0, -0.5, 0.0));

        app.update();

        assert!(drain_impacts(&mut app).is_empty());
    }

    #[test]
    fn impact_threshold_is_configurable() {
        let (mut app, player) = impact_app(true);
        app.insert_resource(PlayerMovementConfig {
            impact_speed_threshold: 8.0,
            ..default()
        });
        sink_into_top(&mut app, player, Vec3::new(0.0, -5.0, 0.0));
        app.update();
        assert!(drain_impacts(&mut app).is_empty());

        app.insert_resource(PlayerMovementConfig {
            impact_speed_threshold: f32::INFINITY,
            ..default()
        });
        sink_into_top(&mut app, player, Vec3::new(0.0, -500.0, 0.0));
        app.update();
        assert!(drain_impacts(&mut app).is_empty());
    }

    #[test]
    fn collision_still_resolves_without_the_impact_message() {
        let (mut app, player) = impact_app(false);
        sink_into_top(&mut app, player, Vec3::new(0.0, -5.0, 0.0));
        let before = app.world().get::<Transform>(player).unwrap().translation.y;

        app.update();

        let after = app.world().get::<Transform>(player).unwrap().translation.y;
        assert!(after > before, "the player is pushed out of the terrain");
    }

    #[test]
    fn inactive_movement_clears_velocity_and_preserves_position() {
        use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time>()
            .init_resource::<ViewerPosition>()
            .init_resource::<ChunkManager>()
            .init_resource::<PlayerCrouching>()
            .add_systems(Update, player_move::<crate::voxel::DefaultVoxel>);
        let window = app
            .world_mut()
            .spawn((
                Window {
                    focused: false,
                    ..default()
                },
                PrimaryWindow,
                CursorOptions {
                    grab_mode: CursorGrabMode::Locked,
                    ..default()
                },
            ))
            .id();
        let player = app
            .world_mut()
            .spawn((
                Player {
                    velocity: Vec3::Z,
                    ..default()
                },
                Transform::default(),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(100));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            Vec3::ZERO
        );
        assert_eq!(
            app.world().get::<Player>(player).unwrap().velocity,
            Vec3::ZERO
        );
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        app.world_mut()
            .get_mut::<CursorOptions>(window)
            .unwrap()
            .grab_mode = CursorGrabMode::None;
        app.update();
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            Vec3::ZERO
        );
        app.world_mut()
            .get_mut::<CursorOptions>(window)
            .unwrap()
            .grab_mode = CursorGrabMode::Locked;
        app.update();
        assert!(app.world().get::<Transform>(player).unwrap().translation.z < 0.0);
    }

    /// Advances one frame: sets `dt`, applies the exact held-key set (freshly
    /// added keys register as `just_pressed`, persisting keys do not), injects
    /// mouse motion, then runs the schedule.
    fn step(app: &mut App, mouse: Vec2, held: &[KeyCode], dt: f32) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(dt));
        {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.clear(); // drop last frame's just_pressed / just_released
            let stale: Vec<KeyCode> = input
                .get_pressed()
                .copied()
                .filter(|k| !held.contains(k))
                .collect();
            for k in stale {
                input.release(k);
            }
            for k in held {
                input.press(*k);
            } // re-press keeps held keys out of just_pressed
        }
        if mouse != Vec2::ZERO {
            app.world_mut().write_message(MouseMotion { delta: mouse });
        }
        app.update();
    }

    fn forward_of(app: &App, entity: Entity) -> Vec3 {
        *app.world()
            .entity(entity)
            .get::<Transform>()
            .unwrap()
            .forward()
    }

    #[test]
    fn anchored_diagonal_input_keeps_horizon_level() {
        let (mut app, e) = anchored_app();
        // Strong diagonal input for enough frames to push pitch into the clamp.
        for _ in 0..15 {
            step(&mut app, Vec2::new(60.0, -80.0), &[], 0.016);
            let right = *app.world().entity(e).get::<Transform>().unwrap().right();
            // World-yaw around Y ∘ local-X pitch never rolls the frame: the
            // camera's right vector stays in the horizontal plane.
            assert!(
                right.dot(Vec3::Y).abs() < 1e-4,
                "horizon rolled: right·Y = {}",
                right.dot(Vec3::Y)
            );
        }
        // The ±89° clamp both engaged (we pushed past 88°) and held (never over).
        let elevation = forward_of(&app, e).dot(Vec3::Y).abs();
        assert!(
            elevation >= 88_f32.to_radians().sin(),
            "clamp never engaged: |forward·Y| = {elevation}"
        );
        assert!(
            elevation <= 89_f32.to_radians().sin() + 1e-4,
            "pitch exceeded ±89°: |forward·Y| = {elevation}"
        );
    }

    #[test]
    fn anchored_switch_yaw_uses_old_anchor() {
        let (mut app, e) = anchored_app();
        // Frame 1: tap Q to begin a switch. The default 0.5s duration keeps it
        // running across the next frame (2 × 0.1s = 0.2s < 0.5s).
        step(&mut app, Vec2::ZERO, &[KeyCode::KeyQ], 0.1);
        {
            let p = app.world().entity(e).get::<Player>().unwrap();
            assert!(p.snap_anim.is_some(), "Q should start a switch animation");
            assert!(p.pending_anchor.is_some(), "pending anchor should be set");
            assert_eq!(p.anchor_up, Vec3::Y, "anchor must not commit mid-animation");
        }
        let before = forward_of(&app, e);
        // Frame 2: release Q, yaw with the mouse while the switch still runs.
        step(&mut app, Vec2::new(50.0, 0.0), &[], 0.1);
        let p = app.world().entity(e).get::<Player>().unwrap();
        assert!(p.snap_anim.is_some(), "animation should still be running");
        assert_eq!(
            p.anchor_up,
            Vec3::Y,
            "yaw must not commit the pending anchor"
        );
        let after = forward_of(&app, e);
        // Yaw ran around the OLD anchor (world Y): a rotation about Y preserves
        // forward·Y, and the pending axis is non-Y, so a wrong anchor would
        // tilt forward out of the horizontal plane.
        assert!(
            after.dot(Vec3::Y).abs() < 1e-5,
            "yaw left the Y-plane → wrong anchor"
        );
        assert!(
            (after - before).length() > 1e-3,
            "yaw had no visible effect"
        );
    }

    #[test]
    fn anchored_q_switches_anchor() {
        let (mut app, e) = anchored_app();
        // In SixDof this would roll the frame every tick; in Anchored, Q must
        // instead begin an animated anchor switch — RollMode is inert.
        step(&mut app, Vec2::ZERO, &[KeyCode::KeyQ], 0.1);
        let p = app.world().entity(e).get::<Player>().unwrap();
        assert!(
            p.snap_anim.is_some() && p.pending_anchor.is_some(),
            "Continuous roll_mode must be inert in Anchored — Q takes the switch path"
        );
    }
}
