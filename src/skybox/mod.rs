//! Configurable skybox system for the voxel framework.
//!
//! # Modes
//!
//! Three display modes are available through [`SkyboxMode`]:
//!
//! * **`Color`** (default) — sets the Bevy [`ClearColor`] to a solid color and
//!   spawns no geometry. The default is [`DEFAULT_SKY_COLOR`], a light daytime
//!   blue.
//! * **`Starfield`** — spawns a procedural field of unlit cube-shaped
//!   stars distributed on a large sphere using a golden-angle sunflower spiral.
//!   The background clear color is set to black automatically.
//! * **`Static`** — an author-defined sky: a background color plus layers of
//!   unlit figures, each layer with its own shape, count, size range, weighted
//!   colors, placement and optional brightness variation.  See
//!   [`StaticSkyConfig`].  The layout comes from the pure functions
//!   [`generate_sky_layer`] and [`generate_sky_layout`].
//!
//! # Render pipeline integration
//!
//! The starfield is composed of standard Bevy `Mesh3d` + `MeshMaterial3d`
//! entities marked with [`SkyboxRoot`].  All star meshes are parented to a
//! single root entity so they move with the scene.  Because the star material
//! has `unlit: true`, the starfield is unaffected by scene lighting and remains
//! visible even in completely dark environments.
//!
//! For the `Color` mode, no entities are spawned; [`ClearColor`] is simply
//! overwritten as a resource during the `Startup` schedule.
//!
//! # Integration
//!
//! ```no_run
//! use bevy::prelude::*;
//! use voxel_framework::skybox::{SkyboxConfig, SkyboxMode, SkyboxPlugin, StarfieldConfig};
//!
//! fn main() {
//!     App::new()
//!         .insert_resource(SkyboxConfig {
//!             mode: SkyboxMode::Starfield(StarfieldConfig {
//!                 count: 1200,
//!                 radius: 900.0,
//!                 star_size: 0.4,
//!                 color: Color::WHITE,
//!             }),
//!         })
//!         .add_plugins(SkyboxPlugin)
//!         .run();
//! }
//! ```

use bevy::prelude::*;
use bevy::transform::TransformSystems;

mod static_sky;

pub use static_sky::{
    SkyFigure, SkyFollowViewer, SkyLayer, SkyOrientation, SkyPlacement, SkyRange, SkyRegion,
    SkyShape, SkyTwinkle, StaticSkyConfig, generate_sky_layer, generate_sky_layout,
    pick_weighted_index, sky_brightness, sky_diamond_mesh, sky_twinkle_timing,
};

// ─── Starfield configuration ──────────────────────────────────────────────────

/// Visual parameters for the procedural starfield rendered by
/// [`SkyboxMode::Starfield`].
///
/// Stars are distributed using a golden-angle sunflower spiral on a sphere of
/// radius [`radius`](StarfieldConfig::radius).  Each star is a tiny unlit cube
/// of side length [`star_size`](StarfieldConfig::star_size).
#[derive(Debug, Clone)]
pub struct StarfieldConfig {
    /// Total number of star entities spawned.
    ///
    /// Higher values produce a denser sky at the cost of more draw calls.
    /// Default: `800`.
    pub count: u32,
    /// Radius of the sphere on which stars are placed, in world units.
    ///
    /// This should be large enough to always surround the camera but smaller
    /// than the far clipping plane of the active camera.  Default: `900.0`.
    pub radius: f32,
    /// Side length of each star cube, in world units.
    ///
    /// Smaller values look more point-like; larger values produce visible
    /// polygonal stars.  Default: `0.5`.
    pub star_size: f32,
    /// Base color applied to all star meshes via an unlit [`StandardMaterial`].
    ///
    /// Because the material is unlit, scene lighting has no effect on this
    /// color.  Default: [`Color::WHITE`].
    pub color: Color,
}

impl Default for StarfieldConfig {
    fn default() -> Self {
        Self {
            count: 800,
            radius: 900.0,
            star_size: 0.5,
            color: Color::WHITE,
        }
    }
}

// ─── SkyboxMode ───────────────────────────────────────────────────────────────

/// The color of the default sky: a light daytime blue (sRGB `0.53, 0.75,
/// 0.95`), used by [`SkyboxMode::default`] and by a `world.toml` `"color"`
/// sky without `background_color`.
pub const DEFAULT_SKY_COLOR: Color = Color::srgb(0.53, 0.75, 0.95);

/// Selects how the sky background is rendered.
///
/// Set this inside [`SkyboxConfig`] before adding [`SkyboxPlugin`].  Changing
/// the mode at runtime requires re-spawning the skybox manually, as the setup
/// system only runs at `Startup`.
#[derive(Debug, Clone)]
pub enum SkyboxMode {
    /// Render a procedural starfield composed of small unlit cube meshes.
    ///
    /// The Bevy [`ClearColor`] is set to black automatically so the space
    /// between stars appears dark.  Appearance is controlled by the inner
    /// [`StarfieldConfig`].
    Starfield(StarfieldConfig),
    /// Fill the background with a solid color by setting [`ClearColor`].
    ///
    /// No geometry is spawned.  Use this for day-sky tints, sunset gradients
    /// baked into a single color, or any environment where star geometry is
    /// not needed.
    Color(Color),
    /// Render an author-defined static sky: [`ClearColor`] is set to
    /// [`StaticSkyConfig::background`] and every [`SkyLayer`] is spawned as
    /// unlit figures under one [`SkyboxRoot`].
    ///
    /// With no layers this is a plain colored sky, like
    /// [`SkyboxMode::Color`]. [`StaticSkyConfig::from_starfield`] gives the
    /// equivalent of [`SkyboxMode::Starfield`] as a starting point.
    Static(StaticSkyConfig),
    // Note: an HDR cubemap / asset mode is intentionally omitted here because
    // it requires the "bevy_asset" and image features which this crate does not
    // enable by default.
}

impl Default for SkyboxMode {
    fn default() -> Self {
        SkyboxMode::Color(DEFAULT_SKY_COLOR)
    }
}

// ─── SkyboxConfig resource ────────────────────────────────────────────────────

/// Top-level configuration resource for the skybox system.
///
/// Insert a customized instance before adding [`SkyboxPlugin`] to override the
/// default, or rely on [`Default`] to get a plain [`DEFAULT_SKY_COLOR`] sky.
///
/// # Examples
///
/// ```no_run
/// use bevy::prelude::*;
/// use voxel_framework::skybox::{SkyboxConfig, SkyboxMode};
///
/// // Solid-color sky (no star geometry spawned).
/// let sky = SkyboxConfig { mode: SkyboxMode::Color(Color::srgb(0.5, 0.7, 1.0)) };
/// ```
#[derive(Resource, Debug, Clone, Default)]
pub struct SkyboxConfig {
    /// The rendering mode to use.  Defaults to
    /// `SkyboxMode::Color(DEFAULT_SKY_COLOR)`.
    pub mode: SkyboxMode,
}

// ─── Marker component ─────────────────────────────────────────────────────────

/// Marker component attached to the skybox root entity.
///
/// When [`SkyboxMode::Starfield`] or [`SkyboxMode::Static`] is active, all
/// star or figure mesh entities are parented to a single entity carrying this
/// component.  Query for `SkyboxRoot` to locate or despawn the entire sky
/// geometry in one operation.
#[derive(Component)]
pub struct SkyboxRoot;

// ─── Setup system ─────────────────────────────────────────────────────────────

/// Startup system that spawns the skybox based on [`SkyboxConfig`].
fn setup_skybox_system(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    config: Res<SkyboxConfig>,
) {
    match &config.mode {
        SkyboxMode::Starfield(cfg) => {
            commands.insert_resource(ClearColor(Color::BLACK));
            spawn_starfield(&mut commands, &mut meshes, &mut materials, cfg);
        }
        SkyboxMode::Color(color) => {
            commands.insert_resource(ClearColor(*color));
        }
        SkyboxMode::Static(cfg) => {
            commands.insert_resource(ClearColor(cfg.background));
            static_sky::spawn_static_sky(&mut commands, &mut meshes, &mut materials, cfg);
        }
    }
}

/// Spawns star entities distributed on a sphere using a golden-angle sunflower
/// spiral. Each star is a tiny unlit cube parented to a [`SkyboxRoot`] entity.
fn spawn_starfield(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    cfg: &StarfieldConfig,
) {
    let star_mesh = meshes.add(Cuboid::new(cfg.star_size, cfg.star_size, cfg.star_size));
    let star_material = materials.add(StandardMaterial {
        base_color: cfg.color,
        unlit: true,
        ..default()
    });

    let golden_angle: f32 = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());

    let mut children = Vec::with_capacity(cfg.count as usize);

    for i in 0..cfg.count {
        let t = i as f32 / cfg.count as f32;
        // Map t -> [-1, 1] for the cosine of the polar angle
        let cos_theta = 1.0 - 2.0 * t;
        let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
        let phi = golden_angle * i as f32;

        let x = cfg.radius * sin_theta * phi.cos();
        let y = cfg.radius * cos_theta;
        let z = cfg.radius * sin_theta * phi.sin();

        let child = commands
            .spawn((
                Mesh3d(star_mesh.clone()),
                MeshMaterial3d(star_material.clone()),
                Transform::from_translation(Vec3::new(x, y, z)),
            ))
            .id();
        children.push(child);
    }

    commands
        .spawn((SkyboxRoot, Transform::default(), Visibility::default()))
        .add_children(&children);
}

// ─── Plugin ───────────────────────────────────────────────────────────────────

/// Plugin that enables the skybox system.
///
/// # What it registers
///
/// * [`SkyboxConfig`] — initialized as a default resource (a plain
///   [`DEFAULT_SKY_COLOR`] sky).  Insert a pre-populated instance before adding this plugin
///   to override the defaults.
/// * A `Startup` system that reads [`SkyboxConfig`] and either spawns the
///   procedural starfield geometry, sets [`ClearColor`], or spawns the
///   author-defined static sky, depending on [`SkyboxMode`].
/// * Two systems used only by [`SkyboxMode::Static`]: one in `PostUpdate`
///   that keeps [`SkyFollowViewer`] roots centered on
///   [`ViewerPosition`](crate::world::ViewerPosition), and one in `Update`
///   that applies [`SkyTwinkle`] brightness.  Both do nothing in the other
///   modes.
///
/// # Examples
///
/// ```no_run
/// use bevy::prelude::*;
/// use voxel_framework::skybox::{SkyboxConfig, SkyboxMode, SkyboxPlugin, StarfieldConfig};
///
/// App::new()
///     .insert_resource(SkyboxConfig {
///         mode: SkyboxMode::Color(Color::srgb(0.1, 0.1, 0.2)),
///     })
///     .add_plugins(SkyboxPlugin)
///     .run();
/// ```
pub struct SkyboxPlugin;

impl Plugin for SkyboxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SkyboxConfig>();
        app.add_systems(Startup, setup_skybox_system);
        app.add_systems(
            Update,
            static_sky::animate_static_sky_system
                .run_if(resource_exists::<static_sky::SkyTwinkleMaterials>),
        );
        app.add_systems(
            PostUpdate,
            static_sky::follow_viewer_system.before(TransformSystems::Propagate),
        );
    }
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_sky_is_a_plain_color() {
        assert!(matches!(
            SkyboxMode::default(),
            SkyboxMode::Color(color) if color == DEFAULT_SKY_COLOR
        ));
        assert!(matches!(
            SkyboxConfig::default().mode,
            SkyboxMode::Color(color) if color == DEFAULT_SKY_COLOR
        ));
    }

    #[test]
    fn the_default_sky_spawns_nothing_and_paints_the_background() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_plugins(SkyboxPlugin);
        app.update();

        assert_eq!(app.world().resource::<ClearColor>().0, DEFAULT_SKY_COLOR);
        let roots = app
            .world_mut()
            .query_filtered::<(), With<SkyboxRoot>>()
            .iter(app.world())
            .count();
        assert_eq!(roots, 0);
    }

    #[test]
    fn test_starfield_config_defaults() {
        let cfg = StarfieldConfig::default();
        assert_eq!(cfg.count, 800);
        assert_eq!(cfg.radius, 900.0);
        assert_eq!(cfg.star_size, 0.5);
    }
}
