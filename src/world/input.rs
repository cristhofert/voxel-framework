//! The system set of the built-in gameplay input adapters.

use bevy::prelude::*;

/// `Update` system set of the systems that turn player input into gameplay.
///
/// [`MiningInputPlugin`](crate::interaction::MiningInputPlugin),
/// [`PlacementInputPlugin`](crate::interaction::PlacementInputPlugin) and
/// [`HotbarPlugin`](crate::items::HotbarPlugin) put their systems here. A game
/// can add its own gameplay input systems to it as well.
///
/// The set runs every frame unless a run condition is configured on it, and
/// it runs only when all of them are true.
/// [`PausePlugin`](crate::pause::PausePlugin) (added by
/// [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin)) configures one: the set
/// runs only while [`PauseState`](crate::pause::PauseState) is `Playing`, so
/// clicks, the wheel and number keys used in a menu do not mine, place or
/// change the hotbar. [`PlayerPlugin`](crate::player::PlayerPlugin) configures
/// another: the set runs only while
/// [`player_input_active`](crate::player::player_input_active) is true (the
/// window is focused and its cursor captured), as look and movement do.
/// While the set does not run, `MiningInputPlugin` discards half-done mining.
///
/// A game whose own UI owns input (an inventory screen, a pause screen of its
/// own) adds its condition the same way:
///
/// ```rust
/// use bevy::prelude::*;
/// use voxel_framework::world::GameplayInputSystems;
///
/// #[derive(Resource)]
/// struct InventoryOpen(bool);
///
/// let mut app = App::new();
/// app.insert_resource(InventoryOpen(false));
/// app.configure_sets(
///     Update,
///     GameplayInputSystems.run_if(|open: Res<InventoryOpen>| !open.0),
/// );
/// ```
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GameplayInputSystems;
