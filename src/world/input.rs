//! The system set of the built-in gameplay input adapters.

use bevy::prelude::*;

/// `Update` system set of the systems that turn player input into gameplay.
///
/// [`MiningInputPlugin`](crate::world::MiningInputPlugin),
/// [`PlacementInputPlugin`](crate::world::PlacementInputPlugin) and
/// [`HotbarPlugin`](crate::items::HotbarPlugin) put their systems here. A game
/// can add its own gameplay input systems to it as well.
///
/// The set runs every frame unless a run condition is configured on it.
/// [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin) configures one: the set runs
/// only while [`PauseMenuState`](crate::ui::PauseMenuState) is `Playing`, so
/// clicks, the wheel and number keys used in a menu do not mine, place or
/// change the hotbar. A game with its own pause screen can do the same:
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
