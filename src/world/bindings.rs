//! Input actions and their bindings.
//!
//! Every built-in system that reacts to a key or a mouse button reads it
//! through an [`InputAction`] and the [`InputBindings`] resource, never a
//! fixed [`KeyCode`] or [`MouseButton`]. A game rebinds an action by changing
//! the resource:
//!
//! ```rust
//! use bevy::prelude::*;
//! use voxel_framework::world::{InputAction, InputBindings};
//!
//! fn arrow_keys(mut bindings: ResMut<InputBindings>) {
//!     bindings.set(InputAction::MoveForward, [KeyCode::KeyW, KeyCode::ArrowUp]);
//!     bindings.set(InputAction::MoveBackward, [KeyCode::KeyS, KeyCode::ArrowDown]);
//!     bindings.set(InputAction::Mine, [KeyCode::KeyF]);
//! }
//!
//! App::new()
//!     .init_resource::<InputBindings>()
//!     .add_systems(Startup, arrow_keys);
//! ```
//!
//! A game's own systems can read actions too, through [`ActionInput`].

use std::collections::HashMap;
use std::sync::LazyLock;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// An action that a built-in system reads from the keyboard or the mouse.
///
/// Each one is bound to keys and buttons by [`InputBindings`]; the defaults
/// are listed on [`InputBindings::default`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InputAction {
    /// Move forward (player movement, every mode).
    MoveForward,
    /// Move backward (player movement, every mode).
    MoveBackward,
    /// Strafe left (player movement, every mode).
    MoveLeft,
    /// Strafe right (player movement, every mode).
    MoveRight,
    /// Jump, while walking ([`PlayerMode::Grounded`](crate::player::PlayerMode::Grounded)).
    Jump,
    /// Move up along the view, in free flight.
    Ascend,
    /// Move down along the view, in free flight.
    Descend,
    /// Run faster, while walking on the ground.
    Sprint,
    /// Crouch, while walking. Takes priority over [`Sprint`](Self::Sprint).
    Crouch,
    /// Roll left in six-degree free flight, or switch the anchor axis in
    /// anchored flight.
    RollLeft,
    /// Roll right in six-degree free flight, or switch the anchor axis in
    /// anchored flight.
    RollRight,
    /// Mine the voxel in front of the interaction camera, while held.
    Mine,
    /// Place the held item in front of the interaction camera.
    Place,
    /// Select the hotbar slot with this index (0 is the first slot).
    HotbarSlot(u8),
    /// Select the next hotbar slot (wraps).
    HotbarNext,
    /// Select the previous hotbar slot (wraps).
    HotbarPrevious,
    /// Open or close the pause menu; close the crafting menu. Without the
    /// pause menu, release the captured cursor, or close the window when the
    /// cursor is already free.
    Pause,
    /// Capture the cursor when it is free.
    CaptureCursor,
    /// Open or close the crafting menu.
    ToggleCrafting,
    /// Show or hide the debug overlay.
    ToggleDebugOverlay,
}

/// One key or mouse button that triggers an [`InputAction`].
///
/// `KeyCode` and `MouseButton` convert into it with `.into()`, so the
/// [`InputBindings`] methods accept either directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InputBinding {
    /// A keyboard key, by its physical position.
    Key(KeyCode),
    /// A mouse button.
    Mouse(MouseButton),
}

impl From<KeyCode> for InputBinding {
    fn from(key: KeyCode) -> Self {
        Self::Key(key)
    }
}

impl From<MouseButton> for InputBinding {
    fn from(button: MouseButton) -> Self {
        Self::Mouse(button)
    }
}

impl InputBinding {
    fn pressed(
        self,
        keys: Option<&ButtonInput<KeyCode>>,
        mouse: Option<&ButtonInput<MouseButton>>,
    ) -> bool {
        match self {
            Self::Key(key) => keys.is_some_and(|k| k.pressed(key)),
            Self::Mouse(button) => mouse.is_some_and(|m| m.pressed(button)),
        }
    }

    fn just_pressed(
        self,
        keys: Option<&ButtonInput<KeyCode>>,
        mouse: Option<&ButtonInput<MouseButton>>,
    ) -> bool {
        match self {
            Self::Key(key) => keys.is_some_and(|k| k.just_pressed(key)),
            Self::Mouse(button) => mouse.is_some_and(|m| m.just_pressed(button)),
        }
    }
}

/// The keys and mouse buttons bound to each [`InputAction`].
///
/// An action is pressed when any of its bindings is pressed. An action with
/// no binding is never pressed. The plugins whose systems read actions
/// initialize this resource; a game changes it at any time (for example in a
/// `Startup` system, or from its own settings screen) and the change applies
/// from the next frame.
///
/// When the resource is missing, the built-in systems use
/// [`InputBindings::default`].
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct InputBindings {
    bindings: HashMap<InputAction, Vec<InputBinding>>,
    /// Whether the mouse wheel selects the next or previous hotbar slot.
    /// Default `true`. The wheel is an axis, not a button, so it is not an
    /// [`InputBinding`]; [`InputAction::HotbarNext`] and
    /// [`InputAction::HotbarPrevious`] add buttons for the same thing.
    pub scroll_wheel_selects_hotbar: bool,
}

impl Default for InputBindings {
    /// The built-in bindings:
    ///
    /// | Action | Default |
    /// |---|---|
    /// | `MoveForward` / `MoveBackward` / `MoveLeft` / `MoveRight` | `W` / `S` / `A` / `D` |
    /// | `Jump`, `Ascend` | `Space` |
    /// | `Descend`, `Sprint` | `ShiftLeft`, `ShiftRight` |
    /// | `Crouch` | `ControlLeft`, `ControlRight` |
    /// | `RollLeft` / `RollRight` | `Q` / `E` |
    /// | `Mine` | left mouse button |
    /// | `Place` | right mouse button |
    /// | `HotbarSlot(0)` … `HotbarSlot(8)` | `Digit1` … `Digit9` |
    /// | `HotbarNext` / `HotbarPrevious` | nothing (the wheel does it) |
    /// | `Pause` | `Escape` |
    /// | `CaptureCursor` | left mouse button |
    /// | `ToggleCrafting` | `C` |
    /// | `ToggleDebugOverlay` | `F3` |
    fn default() -> Self {
        use InputAction as A;
        use InputBinding::{Key, Mouse};
        let mut bindings = HashMap::new();
        let mut bind = |action, list: &[InputBinding]| {
            bindings.insert(action, list.to_vec());
        };
        bind(A::MoveForward, &[Key(KeyCode::KeyW)]);
        bind(A::MoveBackward, &[Key(KeyCode::KeyS)]);
        bind(A::MoveLeft, &[Key(KeyCode::KeyA)]);
        bind(A::MoveRight, &[Key(KeyCode::KeyD)]);
        bind(A::Jump, &[Key(KeyCode::Space)]);
        bind(A::Ascend, &[Key(KeyCode::Space)]);
        let shift = [Key(KeyCode::ShiftLeft), Key(KeyCode::ShiftRight)];
        bind(A::Descend, &shift);
        bind(A::Sprint, &shift);
        bind(
            A::Crouch,
            &[Key(KeyCode::ControlLeft), Key(KeyCode::ControlRight)],
        );
        bind(A::RollLeft, &[Key(KeyCode::KeyQ)]);
        bind(A::RollRight, &[Key(KeyCode::KeyE)]);
        bind(A::Mine, &[Mouse(MouseButton::Left)]);
        bind(A::Place, &[Mouse(MouseButton::Right)]);
        let digits = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
        ];
        for (slot, key) in (0u8..).zip(digits) {
            bind(A::HotbarSlot(slot), &[Key(key)]);
        }
        bind(A::Pause, &[Key(KeyCode::Escape)]);
        bind(A::CaptureCursor, &[Mouse(MouseButton::Left)]);
        bind(A::ToggleCrafting, &[Key(KeyCode::KeyC)]);
        bind(A::ToggleDebugOverlay, &[Key(KeyCode::F3)]);
        Self {
            bindings,
            scroll_wheel_selects_hotbar: true,
        }
    }
}

static DEFAULT_BINDINGS: LazyLock<InputBindings> = LazyLock::new(InputBindings::default);

impl InputBindings {
    /// The bindings of `action`, in the order they were added. Empty when the
    /// action is unbound.
    pub fn get(&self, action: InputAction) -> &[InputBinding] {
        self.bindings.get(&action).map_or(&[], Vec::as_slice)
    }

    /// Replaces the bindings of `action` with `bindings`.
    pub fn set<B: Into<InputBinding>>(
        &mut self,
        action: InputAction,
        bindings: impl IntoIterator<Item = B>,
    ) -> &mut Self {
        let list: Vec<InputBinding> = bindings.into_iter().map(Into::into).collect();
        self.bindings.insert(action, list);
        self
    }

    /// Adds `binding` to the bindings of `action`, unless it is already there.
    pub fn add(&mut self, action: InputAction, binding: impl Into<InputBinding>) -> &mut Self {
        let binding = binding.into();
        let list = self.bindings.entry(action).or_default();
        if !list.contains(&binding) {
            list.push(binding);
        }
        self
    }

    /// Removes every binding of `action`, so nothing triggers it.
    pub fn clear(&mut self, action: InputAction) -> &mut Self {
        self.bindings.insert(action, Vec::new());
        self
    }

    /// Whether any binding of `action` is held. A missing input resource
    /// counts as nothing held.
    pub fn pressed(
        &self,
        action: InputAction,
        keys: Option<&ButtonInput<KeyCode>>,
        mouse: Option<&ButtonInput<MouseButton>>,
    ) -> bool {
        self.get(action).iter().any(|b| b.pressed(keys, mouse))
    }

    /// Whether any binding of `action` was pressed this frame.
    pub fn just_pressed(
        &self,
        action: InputAction,
        keys: Option<&ButtonInput<KeyCode>>,
        mouse: Option<&ButtonInput<MouseButton>>,
    ) -> bool {
        self.get(action).iter().any(|b| b.just_pressed(keys, mouse))
    }
}

/// System parameter that reads [`InputAction`]s through [`InputBindings`].
///
/// The built-in input systems use it, and a game can use it in its own:
///
/// ```rust
/// use bevy::prelude::*;
/// use voxel_framework::world::{ActionInput, InputAction};
///
/// fn jump_sound(input: ActionInput) {
///     if input.just_pressed(InputAction::Jump) {
///         // ...
///     }
/// }
/// # let mut app = App::new();
/// # app.add_systems(Update, jump_sound);
/// ```
///
/// A missing [`InputBindings`] resource means the defaults; a missing
/// `ButtonInput<KeyCode>` or `ButtonInput<MouseButton>` means nothing is
/// pressed on that device.
#[derive(SystemParam)]
pub struct ActionInput<'w> {
    bindings: Option<Res<'w, InputBindings>>,
    keys: Option<Res<'w, ButtonInput<KeyCode>>>,
    mouse: Option<Res<'w, ButtonInput<MouseButton>>>,
}

impl ActionInput<'_> {
    /// The bindings in use: the resource, or the defaults when it is missing.
    pub fn bindings(&self) -> &InputBindings {
        self.bindings.as_deref().unwrap_or(&DEFAULT_BINDINGS)
    }

    /// Whether any binding of `action` is held.
    pub fn pressed(&self, action: InputAction) -> bool {
        self.bindings()
            .pressed(action, self.keys.as_deref(), self.mouse.as_deref())
    }

    /// Whether any binding of `action` was pressed this frame.
    pub fn just_pressed(&self, action: InputAction) -> bool {
        self.bindings()
            .just_pressed(action, self.keys.as_deref(), self.mouse.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_keys_used_before() {
        let b = InputBindings::default();
        assert_eq!(
            b.get(InputAction::MoveForward),
            &[InputBinding::Key(KeyCode::KeyW)]
        );
        assert_eq!(
            b.get(InputAction::Mine),
            &[InputBinding::Mouse(MouseButton::Left)]
        );
        assert_eq!(
            b.get(InputAction::Place),
            &[InputBinding::Mouse(MouseButton::Right)]
        );
        assert_eq!(
            b.get(InputAction::HotbarSlot(8)),
            &[InputBinding::Key(KeyCode::Digit9)]
        );
        assert!(b.get(InputAction::HotbarSlot(9)).is_empty());
        assert!(b.get(InputAction::HotbarNext).is_empty());
        assert_eq!(b.get(InputAction::Sprint).len(), 2);
        assert!(b.scroll_wheel_selects_hotbar);
    }

    #[test]
    fn any_binding_triggers_and_unbound_never_does() {
        let mut b = InputBindings::default();
        b.add(InputAction::Mine, KeyCode::KeyF);
        let mut keys = ButtonInput::<KeyCode>::default();
        let mouse = ButtonInput::<MouseButton>::default();
        keys.press(KeyCode::KeyF);
        assert!(b.pressed(InputAction::Mine, Some(&keys), Some(&mouse)));
        assert!(b.just_pressed(InputAction::Mine, Some(&keys), Some(&mouse)));
        keys.clear();
        assert!(b.pressed(InputAction::Mine, Some(&keys), Some(&mouse)));
        assert!(!b.just_pressed(InputAction::Mine, Some(&keys), Some(&mouse)));

        b.clear(InputAction::Mine);
        assert!(!b.pressed(InputAction::Mine, Some(&keys), Some(&mouse)));
        assert!(!b.pressed(InputAction::Mine, None, None));
    }

    #[test]
    fn set_replaces_and_add_does_not_duplicate() {
        let mut b = InputBindings::default();
        b.set(InputAction::Pause, [KeyCode::KeyP]);
        b.add(InputAction::Pause, KeyCode::KeyP);
        b.add(InputAction::Pause, MouseButton::Middle);
        assert_eq!(
            b.get(InputAction::Pause),
            &[
                InputBinding::Key(KeyCode::KeyP),
                InputBinding::Mouse(MouseButton::Middle)
            ]
        );
    }
}
