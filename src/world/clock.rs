//! The time of day of the world.
//!
//! [`WorldClock`] is the one clock every system reads for the time of day:
//! mob spawn windows ([`crate::mobs`]) and the day/night lighting
//! ([`DayCyclePlugin`](crate::lighting::DayCyclePlugin)). It belongs to no
//! presentation plugin, so a game can run day and night without any lighting,
//! or drive its own sun from the clock.
//!
//! ```rust
//! use bevy::prelude::*;
//! use voxel_framework::world::{WorldClock, WorldClockPlugin};
//!
//! let mut app = App::new();
//! app.add_plugins((MinimalPlugins, WorldClockPlugin));
//! // Start at dusk, with 5-minute days.
//! app.insert_resource(WorldClock {
//!     time_of_day: 0.75,
//!     day_length_secs: 300.0,
//! });
//! app.update();
//! assert!(app.world().resource::<WorldClock>().time_of_day >= 0.75);
//! ```

use bevy::prelude::*;

/// The time of day, shared by every system that depends on it.
///
/// `time_of_day` is in `[0.0, 1.0)`: `0.0` midnight, `0.25` dawn, `0.5` noon,
/// `0.75` dusk. [`WorldClockPlugin`] advances it every frame; set it to skip
/// time. Without the resource, nothing that reads the clock assumes a time.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct WorldClock {
    /// Current time of day in `[0.0, 1.0)`. Wraps at `1.0`.
    ///
    /// **Default: `0.35`** (mid-morning, with the sun up).
    pub time_of_day: f32,
    /// Length of one full day in seconds. A value `<= 0.0` (or not finite)
    /// freezes the clock at the current `time_of_day`.
    ///
    /// **Default: `600.0`** (10 minutes per day).
    pub day_length_secs: f32,
}

impl Default for WorldClock {
    fn default() -> Self {
        Self {
            time_of_day: 0.35,
            day_length_secs: 600.0,
        }
    }
}

/// `Update` system set in which [`WorldClockPlugin`] advances the clock.
/// Systems that read [`WorldClock`] run after it to see this frame's time.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorldClockSystems;

/// Initializes [`WorldClock`] (keeping one the game inserted) and advances it
/// every `Update` by `delta / day_length_secs`, in [`WorldClockSystems`].
///
/// Engine plugin. [`DayCyclePlugin`](crate::lighting::DayCyclePlugin) adds it
/// when it is missing.
pub struct WorldClockPlugin;

impl Plugin for WorldClockPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldClock>();
        app.add_systems(Update, advance_world_clock.in_set(WorldClockSystems));
    }
}

fn advance_world_clock(time: Res<Time>, mut clock: ResMut<WorldClock>) {
    let next = advance_time_of_day(clock.time_of_day, time.delta_secs(), clock.day_length_secs);
    if next != clock.time_of_day {
        clock.time_of_day = next;
    }
}

/// Moves `time_of_day` forward by `delta_secs` and wraps it into `[0.0, 1.0)`.
///
/// A non-positive (or non-finite) `day_length_secs` freezes the clock instead
/// of producing `inf`/`NaN`, which would otherwise leave everything that reads
/// the clock permanently broken.
fn advance_time_of_day(time_of_day: f32, delta_secs: f32, day_length_secs: f32) -> f32 {
    if !(day_length_secs > 0.0 && day_length_secs.is_finite()) {
        return time_of_day.rem_euclid(1.0);
    }
    (time_of_day + delta_secs / day_length_secs).rem_euclid(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn time_advances_by_fraction_of_day_length() {
        let t = advance_time_of_day(0.25, 60.0, 600.0);
        assert!((t - 0.35).abs() < 1e-6);
    }

    #[test]
    fn time_wraps_into_zero_one() {
        assert!((advance_time_of_day(0.9, 120.0, 600.0) - 0.1).abs() < 1e-5);
        // A game that sets a negative time gets a valid one back.
        assert!((advance_time_of_day(-0.25, 0.0, 600.0) - 0.75).abs() < 1e-6);
    }

    #[test]
    fn zero_or_invalid_day_length_freezes_time_instead_of_nan() {
        for len in [0.0, -10.0, f32::NAN, f32::INFINITY] {
            let t = advance_time_of_day(0.4, 1.0 / 60.0, len);
            assert_eq!(t, 0.4, "day_length_secs = {len}");
        }
    }

    fn clock_app(clock: WorldClock) -> App {
        let mut app = App::new();
        app.add_plugins(WorldClockPlugin);
        app.insert_resource(clock);
        app.insert_resource(Time::<()>::default());
        app
    }

    fn step(app: &mut App, secs: f32) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(secs));
        app.update();
    }

    #[test]
    fn plugin_advances_and_wraps_the_clock() {
        let mut app = clock_app(WorldClock {
            time_of_day: 0.99,
            day_length_secs: 10.0,
        });
        step(&mut app, 0.2);
        let t = app.world().resource::<WorldClock>().time_of_day;
        assert!((t - 0.01).abs() < 1e-4, "t = {t}");
    }

    #[test]
    fn plugin_keeps_a_frozen_clock() {
        let mut app = clock_app(WorldClock {
            time_of_day: 0.6,
            day_length_secs: 0.0,
        });
        step(&mut app, 5.0);
        assert_eq!(app.world().resource::<WorldClock>().time_of_day, 0.6);
    }

    #[test]
    fn plugin_keeps_a_clock_the_game_inserted() {
        let mut app = App::new();
        app.insert_resource(WorldClock {
            time_of_day: 0.8,
            day_length_secs: 0.0,
        });
        app.add_plugins(WorldClockPlugin);
        assert_eq!(app.world().resource::<WorldClock>().time_of_day, 0.8);
    }
}
