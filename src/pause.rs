//! Whether gameplay is running or paused.
//!
//! [`PauseState`] is the one place every part of the framework reads to know
//! whether the game is paused: the player, the camera response, the crosshair
//! and the built-in input adapters ([`GameplayInputSystems`]). It knows
//! nothing about menus. [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin) sets
//! it from Escape and its buttons, and keeps its own screens in the sub-state
//! [`PauseMenuState`](crate::ui::PauseMenuState). A game with its own pause or
//! inventory screen sets it directly:
//!
//! ```rust
//! use bevy::prelude::*;
//! use bevy::state::app::StatesPlugin;
//! use voxel_framework::pause::{PausePlugin, PauseState};
//!
//! fn open_inventory(mut next: ResMut<NextState<PauseState>>) {
//!     next.set(PauseState::Paused);
//! }
//!
//! let mut app = App::new();
//! app.add_plugins((MinimalPlugins, StatesPlugin, PausePlugin));
//! app.add_systems(Update, open_inventory);
//! app.update();
//! app.update();
//! assert_eq!(
//!     *app.world().resource::<State<PauseState>>().get(),
//!     PauseState::Paused
//! );
//! ```

use bevy::prelude::*;

use crate::world::GameplayInputSystems;

/// Whether gameplay is running.
///
/// Registered by [`PausePlugin`]. Gate your own gameplay systems on
/// `in_state(PauseState::Playing)`. When the state does not exist (no
/// [`PausePlugin`]), the framework's gameplay systems run every frame.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PauseState {
    /// Gameplay runs. The default.
    #[default]
    Playing,
    /// Gameplay is paused: the player does not move, the camera response is
    /// off, the crosshair is hidden and [`GameplayInputSystems`] does not run.
    Paused,
}

/// Registers [`PauseState`] and stops gameplay input while it is `Paused`.
///
/// - [`GameplayInputSystems`] runs only while the state is `Playing`, so
///   clicks, the wheel and number keys used on a pause screen do not mine,
///   place or change the hotbar.
/// - When the state becomes `Playing` again, every mouse button of
///   `ButtonInput<MouseButton>` is released: a button pressed on a pause
///   screen (a "Resume" button acts on the press) is not held for gameplay
///   afterwards.
///
/// While [`PauseState`] exists,
/// [`player_cursor_system`](crate::player::player_cursor_system) leaves
/// Escape to whoever owns the pause: add this plugin only when something
/// (the game, or [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin), which adds
/// it) sets the state. No convenience bundle adds it.
///
/// Engine plugin. Plugins that need it, such as the pause menu, add it only
/// when [`App::is_plugin_added`] says it is missing, so a game may add it
/// next to them.
pub struct PausePlugin;

impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<PauseState>();
        app.configure_sets(
            Update,
            GameplayInputSystems.run_if(in_state(PauseState::Playing)),
        );
        app.add_systems(OnEnter(PauseState::Playing), release_mouse_buttons);
    }
}

/// A released button stays released until a new press arrives, so the
/// physical release that follows changes nothing.
fn release_mouse_buttons(buttons: Option<ResMut<ButtonInput<MouseButton>>>) {
    if let Some(mut buttons) = buttons {
        buttons.reset_all();
    }
}

/// Whether gameplay runs: `true` without [`PauseState`], otherwise only while
/// it is `Playing`. Usable as a run condition.
pub fn gameplay_running(state: Option<Res<State<PauseState>>>) -> bool {
    state.is_none_or(|s| *s.get() == PauseState::Playing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;

    #[derive(Resource, Default)]
    struct Ran(u32);

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, PausePlugin));
        app.init_resource::<Ran>();
        app.add_systems(
            Update,
            (|mut ran: ResMut<Ran>| ran.0 += 1).in_set(GameplayInputSystems),
        );
        app
    }

    fn set(app: &mut App, state: PauseState) {
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(state);
        app.update();
    }

    #[test]
    fn gameplay_input_stops_while_paused_without_any_menu() {
        let mut app = app();
        app.update();
        assert_eq!(app.world().resource::<Ran>().0, 1);
        set(&mut app, PauseState::Paused);
        let before = app.world().resource::<Ran>().0;
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Ran>().0, before);
        set(&mut app, PauseState::Playing);
        assert!(app.world().resource::<Ran>().0 > before);
    }

    #[test]
    fn resuming_releases_held_mouse_buttons() {
        let mut app = app();
        app.init_resource::<ButtonInput<MouseButton>>();
        app.update();
        set(&mut app, PauseState::Paused);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        set(&mut app, PauseState::Playing);
        assert!(
            !app.world()
                .resource::<ButtonInput<MouseButton>>()
                .pressed(MouseButton::Left)
        );
    }

    #[test]
    fn gameplay_running_without_the_state() {
        let mut world = World::new();
        let running = world
            .run_system_cached(gameplay_running)
            .expect("condition runs");
        assert!(running);
    }
}
