//! Procedural day/night cycle plugin for voxel worlds.
//!
//! [`DayCyclePlugin`] manages a single directional "sun" light whose
//! illuminance and angle are updated every frame from the time of day of
//! [`WorldClock`].  The [`GlobalAmbientLight`] brightness also tracks the sun
//! elevation (from `night_ambient` to `day_ambient`) so the world darkens
//! naturally at night.
//!
//! The clock itself is not part of the lighting: [`WorldClock`] and
//! [`WorldClockPlugin`] are Engine pieces that other systems (mob spawn
//! windows) read too.
//!
//! # Integration
//!
//! ```no_run
//! use bevy::prelude::*;
//! use voxel_framework::lighting::DayCyclePlugin;
//! use voxel_framework::world::WorldClock;
//!
//! App::new()
//!     .add_plugins(DefaultPlugins)
//!     .insert_resource(WorldClock {
//!         day_length_secs: 300.0, // 5-minute days
//!         ..Default::default()
//!     })
//!     .add_plugins(DayCyclePlugin);
//! ```

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::light::GlobalAmbientLight;
use bevy::prelude::*;

use crate::world::{WorldClock, WorldClockPlugin, WorldClockSystems};

// ─── Resource ─────────────────────────────────────────────────────────────────

/// Light parameters of the day/night cycle.
///
/// Insert this resource before adding [`DayCyclePlugin`] to override the
/// defaults. The time of day and the length of a day are in [`WorldClock`].
#[derive(Resource, Debug, Clone)]
pub struct DayCycleConfig {
    /// Maximum sun illuminance in lux, reached at solar noon.
    ///
    /// **Default: `100_000.0`.**
    pub max_illuminance: f32,
    /// [`GlobalAmbientLight`] brightness during full daylight (sun at zenith).
    /// Interpolated from `night_ambient` as the sun rises.
    ///
    /// **Default: `800.0`.**
    pub day_ambient: f32,
    /// [`GlobalAmbientLight`] brightness at night (sun below the horizon).
    /// Also sets the moonlight floor of the sun's illuminance.
    ///
    /// **Default: `200.0`.**
    pub night_ambient: f32,
}

impl Default for DayCycleConfig {
    fn default() -> Self {
        Self {
            max_illuminance: 100_000.0,
            day_ambient: 800.0,
            night_ambient: 200.0,
        }
    }
}

// ─── Marker ───────────────────────────────────────────────────────────────────

/// Marker component placed on the directional light managed by [`DayCyclePlugin`].
#[derive(Component)]
pub struct SunLight;

// ─── Systems ──────────────────────────────────────────────────────────────────

fn spawn_sun(mut commands: Commands) {
    commands.spawn((
        SunLight,
        DirectionalLight {
            illuminance: 80_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 0.3, -1.0, 0.0)),
    ));
}

fn advance_day_cycle(
    clock: Res<WorldClock>,
    config: Res<DayCycleConfig>,
    mut sun_q: Query<(&mut DirectionalLight, &mut Transform), With<SunLight>>,
    mut clear_color: ResMut<ClearColor>,
    ambient: Option<ResMut<GlobalAmbientLight>>,
) {
    let sun = sun_at(clock.time_of_day, &config);

    clear_color.0 = sun.sky_color;
    if let Some(mut ambient) = ambient {
        ambient.brightness = sun.ambient_brightness;
    }
    for (mut light, mut transform) in sun_q.iter_mut() {
        light.illuminance = sun.illuminance;
        transform.rotation = sun.rotation;
    }
}

/// Sun light and sky values for a given time of day.
#[derive(Debug, Clone, Copy)]
struct SunState {
    illuminance: f32,
    ambient_brightness: f32,
    sky_color: Color,
    rotation: Quat,
}

/// Pure mapping from `time_of_day` to sun illuminance, sky color and sun
/// rotation. Kept separate from the system so it can be unit-tested.
fn sun_at(time_of_day: f32, config: &DayCycleConfig) -> SunState {
    // Map time_of_day to a sun elevation angle.
    // sin(TAU * t - PI/2): -1 at midnight (t=0), +1 at noon (t=0.5).
    let elevation = (TAU * time_of_day - FRAC_PI_2).sin();

    // t_day: 0 at horizon, 1 at zenith.  Add a soft floor so dawn/dusk is
    // never pitch-black — night_ambient / max_illuminance gives a moonlight
    // equivalent expressed as a fraction of full sun.
    let night_fraction = config.night_ambient / config.max_illuminance;
    let t_day = elevation.max(0.0) + night_fraction;
    let illuminance = t_day * config.max_illuminance;

    // Ambient light: night_ambient while the sun is below the horizon, rising
    // to day_ambient with the sun at its zenith.
    let ambient_brightness =
        config.night_ambient + (config.day_ambient - config.night_ambient) * elevation.max(0.0);

    // Sky/background color: dark blue at night → light blue at day.
    let t_sky = ((elevation + 1.0) * 0.5).clamp(0.0, 1.0);
    let sky_color = Color::srgb(
        0.05 + t_sky * 0.48,
        0.05 + t_sky * 0.68,
        0.15 + t_sky * 0.75,
    );

    // Sun pitch: overhead at noon, below horizon at night.
    let sun_yaw = std::f32::consts::FRAC_PI_4;
    let sun_pitch = -(elevation * FRAC_PI_2 * 0.9);
    let rotation = Quat::from_euler(EulerRot::YXZ, sun_yaw, sun_pitch, 0.0);

    SunState {
        illuminance,
        ambient_brightness,
        sky_color,
        rotation,
    }
}

// ─── Plugin ───────────────────────────────────────────────────────────────────

/// Plugin that adds a procedural day/night cycle.
///
/// On startup, spawns a [`DirectionalLight`] tagged [`SunLight`]; every frame
/// it sets its illuminance and angle, the ambient light and the clear color
/// from [`WorldClock::time_of_day`] and [`DayCycleConfig`], after the clock
/// advanced. The sun illuminance uses a soft floor
/// (`night_ambient / max_illuminance`) so the scene is never completely dark
/// even when the sun is below the horizon.
///
/// Adds [`WorldClockPlugin`] when it is missing. Set the starting time and the
/// length of a day in [`WorldClock`], the light in [`DayCycleConfig`].
///
/// # Example
///
/// ```no_run
/// use bevy::prelude::*;
/// use voxel_framework::lighting::DayCyclePlugin;
/// use voxel_framework::world::WorldClock;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .insert_resource(WorldClock {
///         day_length_secs: 120.0, // 2-minute days
///         time_of_day: 0.3,       // start mid-morning
///     })
///     .add_plugins(DayCyclePlugin);
/// ```
pub struct DayCyclePlugin;

impl Plugin for DayCyclePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<WorldClockPlugin>() {
            app.add_plugins(WorldClockPlugin);
        }
        app.init_resource::<DayCycleConfig>();
        app.add_systems(Startup, spawn_sun);
        app.add_systems(Update, advance_day_cycle.after(WorldClockSystems));
    }
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use std::time::Duration;

    const MIDNIGHT: f32 = 0.0;
    const DAWN: f32 = 0.25;
    const NOON: f32 = 0.5;

    fn luminance(c: Color) -> f32 {
        let s = c.to_srgba();
        s.red + s.green + s.blue
    }

    #[test]
    fn night_keeps_a_moonlight_floor() {
        let cfg = DayCycleConfig::default();
        let night = sun_at(MIDNIGHT, &cfg);
        assert!((night.illuminance - cfg.night_ambient).abs() < 1e-2);
        // Dawn: sun on the horizon, still only the floor.
        assert!((sun_at(DAWN, &cfg).illuminance - cfg.night_ambient).abs() < 1.0);
    }

    #[test]
    fn ambient_goes_from_night_to_day_value() {
        let cfg = DayCycleConfig::default();
        assert!((sun_at(MIDNIGHT, &cfg).ambient_brightness - cfg.night_ambient).abs() < 1e-3);
        assert!((sun_at(DAWN, &cfg).ambient_brightness - cfg.night_ambient).abs() < 1e-2);
        assert!((sun_at(NOON, &cfg).ambient_brightness - cfg.day_ambient).abs() < 1e-2);
        let mid_morning = sun_at(0.35, &cfg).ambient_brightness;
        assert!(mid_morning > cfg.night_ambient && mid_morning < cfg.day_ambient);
    }

    #[test]
    fn noon_is_the_brightest_moment() {
        let cfg = DayCycleConfig::default();
        let noon = sun_at(NOON, &cfg);
        assert!(noon.illuminance >= cfg.max_illuminance);
        for i in 0..100 {
            let t = i as f32 / 100.0;
            let s = sun_at(t, &cfg);
            assert!(s.illuminance <= noon.illuminance + 1e-3, "t = {t}");
            assert!(luminance(s.sky_color) <= luminance(noon.sky_color) + 1e-5);
        }
    }

    #[test]
    fn morning_gets_brighter_until_noon() {
        let cfg = DayCycleConfig::default();
        let mut prev = sun_at(DAWN, &cfg).illuminance;
        for i in 1..=25 {
            let t = DAWN + i as f32 / 100.0;
            let now = sun_at(t, &cfg).illuminance;
            assert!(now > prev, "illuminance should rise at t = {t}");
            prev = now;
        }
    }

    #[test]
    fn sun_points_down_at_noon_and_up_at_midnight() {
        let cfg = DayCycleConfig::default();
        // Directional lights shine along their local -Z.
        let noon_dir = sun_at(NOON, &cfg).rotation * Vec3::NEG_Z;
        let night_dir = sun_at(MIDNIGHT, &cfg).rotation * Vec3::NEG_Z;
        assert!(
            noon_dir.y < -0.8,
            "noon light should shine downward: {noon_dir}"
        );
        assert!(
            night_dir.y > 0.8,
            "midnight sun is below the horizon: {night_dir}"
        );
    }

    #[test]
    fn plugin_follows_the_world_clock_after_it_advanced() {
        let mut app = App::new();
        app.add_plugins(DayCyclePlugin);
        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_secs(150)); // a quarter of the default day
        app.insert_resource(time);
        app.insert_resource(WorldClock {
            time_of_day: DAWN,
            ..Default::default()
        });
        app.insert_resource(ClearColor(Color::BLACK));
        app.insert_resource(GlobalAmbientLight::default());
        let sun = app
            .world_mut()
            .spawn((SunLight, DirectionalLight::default(), Transform::default()))
            .id();

        app.world_mut().run_schedule(Update);

        let world = app.world();
        assert!((world.resource::<WorldClock>().time_of_day - NOON).abs() < 1e-5);
        let cfg = world.resource::<DayCycleConfig>();
        let expected = sun_at(NOON, cfg);
        let light = world.get::<DirectionalLight>(sun).unwrap();
        assert!((light.illuminance - expected.illuminance).abs() < 1e-2);
        assert!((light.illuminance - cfg.max_illuminance).abs() / cfg.max_illuminance < 0.01);
        assert_eq!(world.resource::<ClearColor>().0, expected.sky_color);
    }

    #[test]
    fn system_updates_sun_and_sky_from_the_clock() {
        let mut world = World::new();
        world.insert_resource(WorldClock {
            time_of_day: NOON,
            day_length_secs: 0.0,
        });
        world.insert_resource(DayCycleConfig::default());
        world.insert_resource(ClearColor(Color::BLACK));
        world.insert_resource(GlobalAmbientLight::default());
        let sun = world
            .spawn((SunLight, DirectionalLight::default(), Transform::default()))
            .id();

        world
            .run_system_once(advance_day_cycle)
            .expect("advance_day_cycle should run");

        let cfg = world.resource::<DayCycleConfig>().clone();
        let expected = sun_at(NOON, &cfg);
        let light = world.get::<DirectionalLight>(sun).unwrap();
        assert!((light.illuminance - expected.illuminance).abs() < 1e-2);
        assert_eq!(world.resource::<ClearColor>().0, expected.sky_color);
        let ambient = world.resource::<GlobalAmbientLight>().brightness;
        assert!((ambient - cfg.day_ambient).abs() < 1e-2);
    }

    #[test]
    fn system_runs_without_an_ambient_light_resource() {
        let mut world = World::new();
        world.insert_resource(WorldClock::default());
        world.insert_resource(DayCycleConfig::default());
        world.insert_resource(ClearColor(Color::BLACK));

        world
            .run_system_once(advance_day_cycle)
            .expect("advance_day_cycle should run without GlobalAmbientLight");
    }
}
