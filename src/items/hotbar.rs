//! Hotbar selection state, keyboard/scroll input, and the [`HotbarPlugin`].
//!
//! The hotbar is a strip of [`HOTBAR_SLOTS`] item slots — typically displayed at the bottom
//! of the screen — from which the player picks the active tool or block.  This
//! module manages *selection state* only; rendering is handled separately by
//! the UI system in [`crate::ui`].
//!
//! [`HotbarState`] is a [`bevy::prelude::Resource`] that stores which slot
//! index is currently active.  The built-in `hotbar_input_system` updates it
//! from keyboard digit keys (1–9) and the mouse scroll wheel, then emits a
//! [`HotbarSelectionChanged`] message whenever the selection changes.

use bevy::ecs::message::MessageReader;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

// ─── Layout ──────────────────────────────────────────────────────────────────

/// Number of hotbar slots of every game that does not add
/// [`HotbarLayoutPlugin`]: one row, selected with the keys `1`–`9`.
pub const HOTBAR_SLOTS: usize = 9;

/// The hotbar size of the game.
///
/// The default is [`HOTBAR_SLOTS`]. The only way to get another size is
/// [`HotbarLayoutPlugin`], which inserts this resource; [`HotbarState`] and
/// [`PlayerInventory::with_layout`](crate::items::PlayerInventory::with_layout)
/// follow it.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotbarLayout {
    hotbar_slots: usize,
}

impl HotbarLayout {
    pub(crate) fn with_hotbar_slots(hotbar_slots: usize) -> Self {
        assert!(hotbar_slots > 0, "a hotbar needs at least one slot");
        Self { hotbar_slots }
    }

    /// Number of hotbar slots.
    pub fn hotbar_slots(&self) -> usize {
        self.hotbar_slots
    }
}

impl Default for HotbarLayout {
    /// [`HOTBAR_SLOTS`] slots.
    fn default() -> Self {
        Self::with_hotbar_slots(HOTBAR_SLOTS)
    }
}

/// Opt-in plugin for a hotbar size other than [`HOTBAR_SLOTS`].
///
/// The framework's contract is a 9-slot hotbar; this plugin is the one named
/// way out of it, and no bundle adds it. It inserts a [`HotbarLayout`] and a
/// [`HotbarState`] of the given size, whether it is added before or after
/// [`HotbarPlugin`]. Spawn the player inventory with
/// [`PlayerInventory::with_layout`](crate::items::PlayerInventory::with_layout)
/// so that it has the same number of slots.
///
/// The keys `1`–`9` still select the first nine slots; the scroll wheel
/// reaches all of them.
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::items::{DefaultItem, HotbarLayout, HotbarLayoutPlugin, HotbarPlugin, PlayerInventory};
///
/// App::new()
///     .add_plugins((HotbarPlugin, HotbarLayoutPlugin::new(14)))
///     .add_systems(Startup, |mut commands: Commands, layout: Res<HotbarLayout>| {
///         commands.spawn(PlayerInventory::<DefaultItem>::with_layout(&layout));
///     });
/// ```
#[derive(Debug, Clone, Copy)]
pub struct HotbarLayoutPlugin {
    layout: HotbarLayout,
}

impl HotbarLayoutPlugin {
    /// A hotbar of `hotbar_slots` slots.
    ///
    /// # Panics
    ///
    /// When `hotbar_slots` is 0.
    pub fn new(hotbar_slots: usize) -> Self {
        Self {
            layout: HotbarLayout::with_hotbar_slots(hotbar_slots),
        }
    }
}

impl Plugin for HotbarLayoutPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.layout)
            .insert_resource(HotbarState::with_slots(self.layout.hotbar_slots));
    }
}

// ─── HotbarState ─────────────────────────────────────────────────────────────

/// Selection state for the player's hotbar.
///
/// This resource is the single source of truth for which hotbar slot is active.
/// Game systems that need to know the current tool or block should read
/// [`HotbarState::selected`] rather than tracking input themselves.
///
/// It has [`HOTBAR_SLOTS`] slots unless the game adds [`HotbarLayoutPlugin`],
/// and the selected slot is always one of them. The initial selection is
/// slot `0`.
///
/// Input is driven by `hotbar_input_system` which is registered automatically
/// when [`HotbarPlugin`] is added.  You can also call [`HotbarState::select`]
/// or [`HotbarState::scroll`] directly from game systems if you need
/// programmatic control.
///
/// # Examples
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::items::HotbarState;
///
/// fn read_hotbar(hotbar: Res<HotbarState>) {
///     println!("active slot: {}", hotbar.selected());
/// }
/// ```
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct HotbarState {
    selected: usize,
    slots: usize,
}

impl HotbarState {
    pub(crate) fn with_slots(slots: usize) -> Self {
        assert!(slots > 0, "a hotbar needs at least one slot");
        Self { selected: 0, slots }
    }

    /// Zero-based index of the selected slot, always lower than
    /// [`Self::slot_count`].
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Number of hotbar slots: [`HOTBAR_SLOTS`], or the size of
    /// [`HotbarLayoutPlugin`].
    pub fn slot_count(&self) -> usize {
        self.slots
    }

    /// Selects the slot at `index`, clamped to the last slot.
    pub fn select(&mut self, index: usize) {
        self.selected = index.min(self.slots - 1);
    }

    /// Scrolls the selection by `delta` slots, wrapping around at the edges.
    ///
    /// Positive `delta` moves toward higher indices, negative toward lower.
    pub fn scroll(&mut self, delta: i32) {
        let slots = self.slots as i64;
        let new = (self.selected as i64 + delta as i64).rem_euclid(slots);
        self.selected = new as usize;
    }
}

impl Default for HotbarState {
    /// [`HOTBAR_SLOTS`] slots, slot 0 selected.
    fn default() -> Self {
        Self::with_slots(HOTBAR_SLOTS)
    }
}

// ─── Messages ────────────────────────────────────────────────────────────────

/// Message emitted when the active hotbar slot changes.
///
/// Written by `hotbar_input_system` (and by any system that calls
/// [`HotbarState::select`] or [`HotbarState::scroll`] directly) whenever
/// `selected` differs from the value at the start of the frame.
///
/// Subscribe to this message to update UI highlights, swap active tools, or
/// play a selection sound.
#[derive(Message, Debug, Clone)]
pub struct HotbarSelectionChanged {
    /// The newly active slot index, lower than [`HotbarState::slot_count`].
    pub slot: usize,
}

// ─── Systems ─────────────────────────────────────────────────────────────────

/// Reads the hotbar actions and the mouse wheel to update [`HotbarState`].
///
/// - [`InputAction::HotbarSlot`](crate::world::InputAction::HotbarSlot)`(i)`
///   selects slot `i` (keys `1`–`9` select slots 0–8 by default).
/// - [`InputAction::HotbarNext`](crate::world::InputAction::HotbarNext) and
///   [`InputAction::HotbarPrevious`](crate::world::InputAction::HotbarPrevious)
///   move the selection right or left (wrapping); unbound by default.
/// - While [`InputBindings::scroll_wheel_selects_hotbar`](crate::world::InputBindings::scroll_wheel_selects_hotbar)
///   is `true` (the default), scroll up (`y > 0`) moves the selection left
///   and scroll down (`y < 0`) moves it right.
pub fn hotbar_input_system(
    input: crate::world::ActionInput,
    mut scroll_events: MessageReader<MouseWheel>,
    mut hotbar: ResMut<HotbarState>,
    mut changed_writer: MessageWriter<HotbarSelectionChanged>,
) {
    let previous = hotbar.selected();

    use crate::world::InputAction;

    for slot in 0..hotbar.slot_count().min(usize::from(u8::MAX)) {
        if input.just_pressed(InputAction::HotbarSlot(slot as u8)) {
            hotbar.select(slot);
            break;
        }
    }
    if input.just_pressed(InputAction::HotbarNext) {
        hotbar.scroll(1);
    }
    if input.just_pressed(InputAction::HotbarPrevious) {
        hotbar.scroll(-1);
    }

    // Mouse scroll wheel.
    if !input.bindings().scroll_wheel_selects_hotbar {
        scroll_events.clear();
    }
    for event in scroll_events.read() {
        let lines = match event.unit {
            MouseScrollUnit::Line => event.y,
            MouseScrollUnit::Pixel => event.y / 53.0, // ~53 px per line
        };
        if lines.abs() > 0.01 {
            // Scroll up → go left (lower index); scroll down → go right.
            hotbar.scroll(-(lines.signum() as i32));
        }
    }

    if hotbar.selected() != previous {
        changed_writer.write(HotbarSelectionChanged {
            slot: hotbar.selected(),
        });
    }
}

// ─── HotbarPlugin ────────────────────────────────────────────────────────────

/// Plugin that registers the hotbar resource, message type, and input system.
///
/// Registering this plugin:
///
/// * Inserts [`HotbarState`] (9 slots, slot 0 selected) and [`HotbarLayout`]
///   unless [`HotbarLayoutPlugin`] already did.
/// * Registers the [`HotbarSelectionChanged`] message type.
/// * Adds `hotbar_input_system` to the `Update` schedule, in
///   [`GameplayInputSystems`](crate::world::GameplayInputSystems), which
///   [`PauseMenuPlugin`](crate::ui::PauseMenuPlugin) stops while a menu is
///   open.
///
/// This plugin is included automatically by [`crate::VoxelPlugin`], so game
/// code using that plugin does **not** need to add it separately.  If you are
/// using [`crate::VoxelCorePlugin`] without [`crate::VoxelPlugin`], add
/// `HotbarPlugin` explicitly.
pub struct HotbarPlugin;

impl Plugin for HotbarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HotbarState>();
        app.init_resource::<HotbarLayout>();
        app.init_resource::<crate::world::InputBindings>();
        app.add_message::<HotbarSelectionChanged>();
        app.add_systems(
            Update,
            hotbar_input_system.in_set(crate::world::GameplayInputSystems),
        );
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_wraps_at_both_ends() {
        let mut hotbar = HotbarState::default();
        hotbar.scroll(-1);
        assert_eq!(hotbar.selected(), 8);
        hotbar.scroll(1);
        assert_eq!(hotbar.selected(), 0);
    }

    #[test]
    fn scroll_moves_several_steps() {
        let mut hotbar = HotbarState::default();
        hotbar.select(7);
        hotbar.scroll(3); // 7 + 3 = 10 % 9 = 1
        assert_eq!(hotbar.selected(), 1);
    }

    #[test]
    fn select_clamps_to_the_last_slot() {
        let mut hotbar = HotbarState::default();
        hotbar.select(100);
        assert_eq!(hotbar.selected(), 8);
        hotbar.select(0);
        assert_eq!(hotbar.selected(), 0);
    }

    // ── bindings ─────────────────────────────────────────────────────────────

    fn bindings_app() -> App {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<MouseWheel>()
            .add_plugins(HotbarPlugin);
        app
    }

    fn tap(app: &mut App, key: KeyCode) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        keys.press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
    }

    #[test]
    fn rebinding_a_slot_changes_what_selects_it() {
        use crate::world::{InputAction, InputBindings};
        let mut app = bindings_app();
        app.world_mut()
            .resource_mut::<InputBindings>()
            .set(InputAction::HotbarSlot(2), [KeyCode::KeyZ]);
        tap(&mut app, KeyCode::Digit3);
        assert_eq!(app.world().resource::<HotbarState>().selected(), 0);
        tap(&mut app, KeyCode::KeyZ);
        assert_eq!(app.world().resource::<HotbarState>().selected(), 2);
        // Other slots keep their defaults.
        tap(&mut app, KeyCode::Digit5);
        assert_eq!(app.world().resource::<HotbarState>().selected(), 4);
    }

    #[test]
    fn next_and_previous_actions_and_the_wheel_switch() {
        use crate::world::{InputAction, InputBindings};
        let mut app = bindings_app();
        {
            let mut bindings = app.world_mut().resource_mut::<InputBindings>();
            bindings.set(InputAction::HotbarNext, [KeyCode::KeyX]);
            bindings.set(InputAction::HotbarPrevious, [KeyCode::KeyV]);
            bindings.scroll_wheel_selects_hotbar = false;
        }
        tap(&mut app, KeyCode::KeyX);
        assert_eq!(app.world().resource::<HotbarState>().selected(), 1);
        tap(&mut app, KeyCode::KeyV);
        tap(&mut app, KeyCode::KeyV);
        assert_eq!(app.world().resource::<HotbarState>().selected(), 8);
        app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: -1.0,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        assert_eq!(app.world().resource::<HotbarState>().selected(), 8);
    }

    #[test]
    fn default_hotbar_has_nine_slots() {
        let hotbar = HotbarState::default();
        assert_eq!(HOTBAR_SLOTS, 9);
        assert_eq!(hotbar.slot_count(), HOTBAR_SLOTS);
        assert_eq!(hotbar.selected(), 0);
        assert_eq!(HotbarLayout::default().hotbar_slots(), HOTBAR_SLOTS);
    }

    fn input_app() -> App {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .add_message::<MouseWheel>();
        app
    }

    #[test]
    fn hotbar_plugin_alone_gives_nine_slots() {
        let mut app = input_app();
        app.add_plugins(HotbarPlugin);
        app.update();
        assert_eq!(app.world().resource::<HotbarState>().slot_count(), 9);
    }

    #[test]
    fn layout_plugin_sets_the_size_in_either_order() {
        for layout_first in [true, false] {
            let mut app = input_app();
            if layout_first {
                app.add_plugins((HotbarLayoutPlugin::new(14), HotbarPlugin));
            } else {
                app.add_plugins((HotbarPlugin, HotbarLayoutPlugin::new(14)));
            }
            app.update();
            let state = app.world().resource::<HotbarState>();
            assert_eq!(state.slot_count(), 14, "layout first: {layout_first}");
            assert_eq!(
                app.world().resource::<HotbarLayout>().hotbar_slots(),
                14,
                "layout first: {layout_first}"
            );
        }
    }

    #[test]
    fn layout_hotbar_selects_its_last_slot() {
        let mut state = HotbarState::with_slots(14);
        state.select(13);
        assert_eq!(state.selected(), 13);
        state.scroll(1);
        assert_eq!(state.selected(), 0);
    }

    #[test]
    #[should_panic(expected = "at least one slot")]
    fn layout_of_zero_slots_panics() {
        let _ = HotbarLayoutPlugin::new(0);
    }
}
