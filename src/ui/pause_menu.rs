//! Optional pause menu with a settings submenu for FOV and SFX volume.
//!
//! The menu pauses the game through the engine state
//! [`PauseState`](crate::pause::PauseState) and keeps its own screens in the
//! sub-state [`PauseMenuState`]. Add [`PauseMenuPlugin`] to wire it up; then
//! gate your own gameplay systems on `PauseState::Playing` so they freeze
//! automatically when the player pauses.
//!
//! # State machine
//!
//! ```text
//! PauseState          PauseMenuState (exists only while Paused)
//!                  Escape
//! ┌─────────┐ ──────────────► ┌────────┐
//! │ Playing │                 │  Main  │ ◄─────────────────┐
//! └─────────┘ ◄────────────── └────────┘                   │
//!                Resume btn /       │ Settings btn          │
//!                Escape             ▼                       │
//!                             ┌──────────┐  ← Back btn     │
//!                             │ Settings │ ────────────────►┘
//!                             └──────────┘
//! ```
//!
//! **Cursor management:** entering `PauseState::Paused` releases the primary window's
//! cursor (`CursorGrabMode::None`, visible). Returning to `Playing` re-locks
//! it (`CursorGrabMode::Locked`, hidden) when the window is focused.
//!
//! This plugin does not capture the cursor on the first click or release it
//! when the window loses focus. Add
//! [`PlayerPlugin`](crate::player::PlayerPlugin), or
//! [`player_cursor_system`](crate::player::player_cursor_system) on its own,
//! for that: when this plugin is installed the cursor system leaves Escape to
//! the pause menu, so the two work together.
//!
//! # Integration
//!
//! [`PlayerPlugin`](crate::player::PlayerPlugin) pauses with the menu on its
//! own. Gate your other gameplay systems on `PauseState::Playing`:
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use voxel_framework::prelude::*;
//! use voxel_framework::pause::PauseState;
//! use voxel_framework::ui::PauseMenuPlugin;
//!
//! fn my_gameplay_system() {}
//!
//! App::new()
//!     .add_plugins(DefaultPlugins)
//!     .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
//!     .add_plugins(PauseMenuPlugin)
//!     .add_plugins(PlayerPlugin::<DefaultVoxel>::new())
//!     .add_systems(Update, my_gameplay_system.run_if(in_state(PauseState::Playing)));
//! ```

use bevy::asset::embedded_asset;
use bevy::prelude::*;

use crate::audio::{SfxConfig, SfxEvent, SfxRequest};
use crate::automation::AutomationId;
use crate::pause::{PausePlugin, PauseState};
use crate::player::{Player, PlayerConfig};
use crate::settings::{
    CustomSettings, RENDER_DISTANCE_STEP, RENDER_DISTANCE_UNLOAD_MARGIN, SaveSettingsRequest,
    SettingChanged, render_distance_chunks,
};
use crate::ui::UiFonts;
use crate::ui::fonts::{FontWeightFromFile, register_font_file_weight};
use crate::world::{ChunkManager, WorldConfig};

/// Asset path of the NotoSans font embedded into the framework binary.
///
/// The `embedded://` scheme is registered by the Bevy `EmbeddedAssetPlugin`
/// (part of `AssetPlugin` / `DefaultPlugins`). The path format is
/// `embedded://{crate_name}/{path relative to the crate's `src/` dir}`, where
/// the crate name uses underscores. See [`PauseMenuPlugin`] for how this font
/// becomes the default value of [`PauseMenuConfig::font`].
pub const EMBEDDED_NOTO_SANS_PATH: &str = "embedded://voxel_framework/ui/NotoSans-Regular.ttf";

/// Asset path of the NotoSansSymbols2 font embedded into the framework binary.
///
/// Used exclusively to render symbol glyphs (e.g. `◀`, `▶`) that are absent
/// from the subset of NotoSans shipped at [`EMBEDDED_NOTO_SANS_PATH`]. The
/// `embedded://` scheme is registered by the Bevy `EmbeddedAssetPlugin` (part
/// of `AssetPlugin` / `DefaultPlugins`).
pub const EMBEDDED_NOTO_SYMBOLS_PATH: &str =
    "embedded://voxel_framework/ui/NotoSansSymbols2-Regular.ttf";

// ─── State ────────────────────────────────────────────────────────────────────

/// The screen of the pause menu: a sub-state of
/// [`PauseState::Paused`](crate::pause::PauseState::Paused).
///
/// [`PauseMenuPlugin`] registers it. It exists only while the game is
/// paused: Bevy creates it as `Main` when [`PauseState`] becomes `Paused` and
/// removes it when the game resumes. To know whether gameplay runs, read
/// [`PauseState`], not this state.
///
/// # Transitions
///
/// | From | Trigger | To |
/// |------|---------|-----|
/// | `PauseState::Playing` | Escape key | `PauseState::Paused`, `Main` |
/// | `Main` | Resume button or Escape | `PauseState::Playing` |
/// | `Main` | Settings button | `Settings` |
/// | `Settings` | Back button | `Main` |
#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(PauseState = PauseState::Paused)]
pub enum PauseMenuState {
    /// The pause menu with Resume, Settings and Quit. The cursor is free.
    #[default]
    Main,
    /// The settings submenu is open. The pause menu overlay is replaced by the
    /// settings panel. FOV and SFX volume can be adjusted here.
    Settings,
}

// ─── Theme ────────────────────────────────────────────────────────────────────

/// Colors of one kind of menu button, per interaction state.
///
/// Used by [`PauseMenuTheme::button`] and
/// [`PauseMenuTheme::secondary_button`]. The default is the dark blue-grey
/// button with white text that the pause menu has always drawn.
///
/// | Field     | Default                         |
/// |-----------|---------------------------------|
/// | `normal`  | `Color::srgb(0.15, 0.15, 0.20)` |
/// | `hovered` | `Color::srgb(0.25, 0.25, 0.35)` |
/// | `pressed` | `Color::srgb(0.35, 0.35, 0.50)` |
/// | `text`    | `Color::WHITE`                  |
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonColors {
    /// Background while the pointer is elsewhere.
    pub normal: Color,
    /// Background while the pointer is over the button.
    pub hovered: Color,
    /// Background while the button is held down.
    pub pressed: Color,
    /// Color of the button's label. It does not change with the interaction
    /// state.
    pub text: Color,
}

impl ButtonColors {
    /// Background color for an interaction state: `normal` for
    /// [`Interaction::None`], `hovered` for [`Interaction::Hovered`] and
    /// `pressed` for [`Interaction::Pressed`].
    pub fn background(&self, interaction: Interaction) -> Color {
        match interaction {
            Interaction::None => self.normal,
            Interaction::Hovered => self.hovered,
            Interaction::Pressed => self.pressed,
        }
    }
}

impl Default for ButtonColors {
    fn default() -> Self {
        Self {
            normal: Color::srgb(0.15, 0.15, 0.20),
            hovered: Color::srgb(0.25, 0.25, 0.35),
            pressed: Color::srgb(0.35, 0.35, 0.50),
            text: Color::WHITE,
        }
    }
}

/// Colors and panel layout of the pause menu and its settings submenu.
///
/// Insert this resource to restyle the menus drawn by [`PauseMenuPlugin`];
/// the plugin initializes it with [`Default`] when the game has not inserted
/// one, and never replaces one that is already there. The default reproduces
/// the look the menu had before this resource existed: white text and dark
/// buttons straight on a dimmed scene, with an invisible panel that is as
/// large as its content.
///
/// Both menus share the same structure: a full-screen overlay
/// ([`overlay`](Self::overlay)) that dims the scene, and a centered panel
/// ([`panel`](Self::panel), [`panel_width`](Self::panel_width),
/// [`panel_padding`](Self::panel_padding)) that holds the title and the
/// controls. Fonts come from [`UiFonts`] and [`PauseMenuConfig`].
///
/// The theme is read when a menu is opened and when a button changes
/// interaction state. Changing it while a menu is open restyles the buttons
/// as they are next hovered or pressed and everything else the next time the
/// menu is opened.
///
/// Build it with struct-update syntax (`..Default::default()`) so that fields
/// added later do not break your code.
///
/// # Default values
///
/// | Field              | Default                             |
/// |--------------------|-------------------------------------|
/// | `overlay`          | `Color::srgba(0.0, 0.0, 0.0, 0.78)` |
/// | `panel`            | `Color::NONE` (invisible)           |
/// | `header`           | `Color::WHITE`                      |
/// | `text`             | `Color::WHITE`                      |
/// | `label`            | `Color::srgb(0.8, 0.8, 0.8)`        |
/// | `button`           | default [`ButtonColors`]            |
/// | `secondary_button` | default [`ButtonColors`]            |
/// | `corner_radius`    | `0.0`                               |
/// | `panel_width`      | `Val::Auto` (fits its content)      |
/// | `panel_padding`    | `UiRect::ZERO`                      |
///
/// # Example
///
/// A light card with dark text over a dimmed scene:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .insert_resource(PauseMenuTheme {
///         overlay: Color::srgba(0.0, 0.0, 0.0, 0.5),
///         panel: Color::srgb(0.95, 0.95, 0.92),
///         header: Color::srgb(0.1, 0.1, 0.1),
///         text: Color::srgb(0.1, 0.1, 0.1),
///         label: Color::srgb(0.3, 0.3, 0.3),
///         button: ButtonColors {
///             normal: Color::srgb(0.2, 0.2, 0.2),
///             hovered: Color::srgb(0.3, 0.3, 0.3),
///             pressed: Color::srgb(0.1, 0.1, 0.1),
///             text: Color::WHITE,
///         },
///         secondary_button: ButtonColors {
///             normal: Color::srgb(0.8, 0.8, 0.78),
///             hovered: Color::srgb(0.7, 0.7, 0.68),
///             pressed: Color::srgb(0.6, 0.6, 0.58),
///             text: Color::srgb(0.1, 0.1, 0.1),
///         },
///         corner_radius: 8.0,
///         panel_width: Val::Px(520.0),
///         panel_padding: UiRect::all(Val::Px(32.0)),
///         ..Default::default()
///     })
///     .add_plugins(PauseMenuPlugin)
///     .run();
/// ```
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct PauseMenuTheme {
    /// Color of the full-screen overlay behind the panel. Its alpha decides
    /// how much the scene is dimmed.
    pub overlay: Color,
    /// Background of the centered panel (the "card") that holds the title and
    /// the controls. `Color::NONE` by default, so the controls appear
    /// directly on the overlay.
    pub panel: Color,
    /// Color of the menu title (`PAUSED`, `SETTINGS`).
    pub header: Color,
    /// Color of the current value shown between the two arrow buttons of
    /// each settings row.
    pub text: Color,
    /// Color of the name at the start of each settings row (`Field of View`,
    /// `SFX Volume`, …).
    pub label: Color,
    /// Colors of the primary buttons: `Resume` in the pause menu and `Back`
    /// in the settings submenu.
    pub button: ButtonColors,
    /// Colors of every other button: `Settings` and `Quit` in the pause menu
    /// and the arrow buttons of the settings rows.
    pub secondary_button: ButtonColors,
    /// Corner radius, in logical pixels, of the panel and of every button.
    /// `0.0` gives square corners.
    pub corner_radius: f32,
    /// Width of the panel. `Val::Auto` makes it as wide as its content: 280
    /// logical pixels in the pause menu and about 400 in the settings submenu.
    /// The settings submenu grows with its widest row name and value, which
    /// stay on one line. The content does not shrink, so a narrower value
    /// lets it overflow.
    pub panel_width: Val,
    /// Space between the edges of the panel and its content.
    pub panel_padding: UiRect,
}

impl Default for PauseMenuTheme {
    fn default() -> Self {
        Self {
            overlay: Color::srgba(0.0, 0.0, 0.0, 0.78),
            panel: Color::NONE,
            header: Color::WHITE,
            text: Color::WHITE,
            label: Color::srgb(0.8, 0.8, 0.8),
            button: ButtonColors::default(),
            secondary_button: ButtonColors::default(),
            corner_radius: 0.0,
            panel_width: Val::Auto,
            panel_padding: UiRect::ZERO,
        }
    }
}

/// The theme to draw with: the game's resource, or the default look when the
/// resource is absent (systems run without [`PauseMenuPlugin`]).
fn current_theme(theme: Option<Res<PauseMenuTheme>>) -> PauseMenuTheme {
    theme.as_deref().cloned().unwrap_or_default()
}

/// Border of a menu button, one color per interaction state.
///
/// The border is drawn inside the size the button already has, so it moves
/// nothing, and follows [`PauseMenuTheme::corner_radius`]. For a button that
/// is only an outline, give it a [`ButtonColors`] with transparent
/// backgrounds as well.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonOutline {
    /// Width of the border in logical pixels. Zero or less draws nothing.
    pub width: f32,
    /// Border color when the button is idle.
    pub normal: Color,
    /// Border color when the cursor is over the button.
    pub hovered: Color,
    /// Border color while the button is pressed.
    pub pressed: Color,
}

impl ButtonOutline {
    /// An outline of one color in every interaction state.
    pub fn solid(width: f32, color: Color) -> Self {
        Self {
            width,
            normal: color,
            hovered: color,
            pressed: color,
        }
    }

    /// Border color for an interaction state.
    pub fn color(&self, interaction: Interaction) -> Color {
        match interaction {
            Interaction::None => self.normal,
            Interaction::Hovered => self.hovered,
            Interaction::Pressed => self.pressed,
        }
    }
}

/// Optional outlines of the pause-menu buttons.
///
/// [`PauseMenuPlugin`] initializes it with no outline and keeps a value the
/// game inserted earlier. `button` is used by the buttons drawn with
/// [`PauseMenuTheme::button`] (`Resume`, `Back`) and `secondary_button` by
/// the ones drawn with [`PauseMenuTheme::secondary_button`]. It is read when
/// a menu is opened.
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// let ink = Color::srgb(0.12, 0.10, 0.08);
/// App::new()
///     .insert_resource(PauseMenuTheme {
///         // Secondary buttons have no fill, only a tint under the cursor.
///         secondary_button: ButtonColors {
///             normal: Color::NONE,
///             hovered: ink.with_alpha(0.08),
///             pressed: ink.with_alpha(0.16),
///             text: ink,
///         },
///         ..default()
///     })
///     .insert_resource(PauseMenuButtonOutlines {
///         secondary_button: Some(ButtonOutline::solid(2.0, ink)),
///         ..default()
///     })
///     .add_plugins(PauseMenuPlugin);
/// ```
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
pub struct PauseMenuButtonOutlines {
    /// Outline of the primary buttons. **Default: `None`.**
    pub button: Option<ButtonOutline>,
    /// Outline of every other button. **Default: `None`.**
    pub secondary_button: Option<ButtonOutline>,
}

/// The outline a button was spawned with; read when its interaction changes.
#[derive(Component, Debug, Clone, Copy)]
struct ButtonOutlineColors(ButtonOutline);

/// Sets the border color of outlined buttons for their interaction state.
fn update_button_outlines(
    mut buttons: Query<
        (&Interaction, &ButtonOutlineColors, &mut BorderColor),
        Changed<Interaction>,
    >,
) {
    for (interaction, outline, mut border) in &mut buttons {
        *border = BorderColor::all(outline.0.color(*interaction));
    }
}

/// Gives the buttons of a menu that was just spawned their outline.
///
/// Runs right after the spawn system of the menu, once per kind of button.
/// A button without an outline is left exactly as it was spawned.
fn outline_spawned_buttons<A: Component + ThemedButton>(
    outlines: Option<Res<PauseMenuButtonOutlines>>,
    mut buttons: Query<(Entity, &A, &mut Node), With<Button>>,
    mut commands: Commands,
) {
    let Some(outlines) = outlines else {
        return;
    };
    for (entity, action, mut node) in &mut buttons {
        let Some(outline) = action.outline(&outlines) else {
            continue;
        };
        node.border = UiRect::all(Val::Px(outline.width));
        commands.entity(entity).insert((
            BorderColor::all(outline.normal),
            ButtonOutlineColors(outline),
        ));
    }
}

/// A menu button action that knows which [`ButtonColors`] of the theme it is
/// drawn with.
trait ThemedButton {
    fn colors(&self, theme: &PauseMenuTheme) -> ButtonColors;

    /// Whether the button is drawn with [`PauseMenuTheme::button`]; every
    /// other button is a secondary one.
    fn is_primary(&self) -> bool {
        false
    }

    /// The outline of this button, when one is set and has a width.
    fn outline(&self, outlines: &PauseMenuButtonOutlines) -> Option<ButtonOutline> {
        let outline = if self.is_primary() {
            outlines.button
        } else {
            outlines.secondary_button
        };
        outline.filter(|outline| outline.width > 0.0)
    }
}

// ─── Markers ─────────────────────────────────────────────────────────────────

#[derive(Component)]
struct PauseMenuRoot;
#[derive(Component)]
struct SettingsMenuRoot;
/// The centered panel of either menu; child of the overlay root.
#[derive(Component)]
struct PauseMenuPanel;
/// A hidden copy of one of the widest values of a settings row. It takes room
/// in the value cell and is never drawn.
#[derive(Component)]
struct SettingValueSizer;
#[derive(Component)]
struct FovLabel;
#[derive(Component)]
struct VolumeLabel;
#[derive(Component)]
struct RenderDistLabel;
#[derive(Component)]
struct SensitivityLabel;

#[derive(Component)]
enum PauseButton {
    Resume,
    Settings,
    Quit,
}

#[derive(Component)]
enum SettingsButton {
    FovInc,
    FovDec,
    VolumeInc,
    VolumeDec,
    RenderDistInc,
    RenderDistDec,
    SensitivityInc,
    SensitivityDec,
    Back,
}

/// One of the two buttons of a game-defined option row.
#[derive(Component)]
struct CustomSettingButton {
    key: String,
    increase: bool,
}

/// The value text of a game-defined option row.
#[derive(Component)]
struct CustomSettingLabel(String);

impl ThemedButton for CustomSettingButton {
    fn colors(&self, theme: &PauseMenuTheme) -> ButtonColors {
        theme.secondary_button
    }
}

impl ThemedButton for PauseButton {
    fn colors(&self, theme: &PauseMenuTheme) -> ButtonColors {
        match self {
            PauseButton::Resume => theme.button,
            PauseButton::Settings | PauseButton::Quit => theme.secondary_button,
        }
    }

    fn is_primary(&self) -> bool {
        matches!(self, PauseButton::Resume)
    }
}

impl ThemedButton for SettingsButton {
    fn colors(&self, theme: &PauseMenuTheme) -> ButtonColors {
        match self {
            SettingsButton::Back => theme.button,
            _ => theme.secondary_button,
        }
    }

    fn is_primary(&self) -> bool {
        matches!(self, SettingsButton::Back)
    }
}

// ─── Config ───────────────────────────────────────────────────────────────────

/// Font configuration for [`PauseMenuPlugin`]. Colors and panel layout are in
/// [`PauseMenuTheme`].
///
/// Insert this resource before adding [`PauseMenuPlugin`] to supply a custom
/// font. If omitted, [`PauseMenuPlugin`] populates `font` with the framework's
/// embedded [NotoSans](https://fonts.google.com/noto/specimen/Noto+Sans)
/// regular TTF — a unicode-capable font that renders the settings submenu's
/// arrow glyphs (`←`, `◀`, `▶`) without tofu.
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::ui::PauseMenuConfig;
///
/// fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
///     commands.insert_resource(PauseMenuConfig {
///         font: asset_server.load("fonts/MyFont.ttf"),
///         symbol_font: asset_server.load("fonts/MyFont.ttf"),
///     });
/// }
/// ```
#[derive(Resource, Clone, Default)]
pub struct PauseMenuConfig {
    /// Font handle used for every text element in both the pause menu and the
    /// settings submenu (title, button labels, slider values).
    ///
    /// [`UiFonts`] comes first for the titles: when the game set
    /// `UiFonts::display`, the two titles use it. For the rest of the text
    /// this field comes first when the game set it; when it is left to the
    /// embedded font and the game set `UiFonts::text`, the menus use
    /// `UiFonts::text`.
    ///
    /// Defaults to [`Handle::default()`] at construction time. [`PauseMenuPlugin`]
    /// replaces the default handle with the embedded NotoSans font during
    /// `Startup` (see `EMBEDDED_NOTO_SANS_PATH`) so games inherit a legible
    /// unicode-capable font without loading any asset themselves. To override,
    /// insert [`PauseMenuConfig`] with a custom `font` handle before the menu is
    /// first spawned.
    pub font: Handle<Font>,
    /// Font handle used for symbol-only glyphs that are absent from the main
    /// [`font`](Self::font) subset — specifically the `◀` and `▶` triangle
    /// glyphs used on the settings slider inc/dec buttons.
    ///
    /// Defaults to [`Handle::default()`] at construction time. [`PauseMenuPlugin`]
    /// replaces the default handle with the embedded NotoSansSymbols2 font
    /// during `Startup` (see `EMBEDDED_NOTO_SYMBOLS_PATH`). To override,
    /// insert [`PauseMenuConfig`] with a custom `symbol_font` handle before the
    /// menu is first spawned.
    pub symbol_font: Handle<Font>,
}

// ─── Plugin ───────────────────────────────────────────────────────────────────

/// Plugin that adds a full-screen pause menu with a settings submenu.
///
/// Adds [`PausePlugin`] when it is missing, registers [`PauseMenuState`] and
/// wires all transitions, UI spawning, and
/// cursor management. The settings submenu exposes real-time controls for FOV
/// (±5° per click, clamped to `50°`–`120°`) and SFX volume (±10% per click,
/// clamped to `0%`–`100%`).
///
/// Colors and panel layout come from the [`PauseMenuTheme`] resource; fonts
/// from [`PauseMenuConfig`].
///
/// Handles cursor releasing and locking as part of the `Playing ↔ Paused`
/// transition. First-click capture and focus-loss release come from
/// [`player_cursor_system`](crate::player::player_cursor_system), which
/// [`PlayerPlugin`](crate::player::PlayerPlugin) registers and which defers
/// Escape to this plugin when both are present.
///
/// While a menu is open, [`PauseState`] is `Paused`, so
/// [`GameplayInputSystems`](crate::world::GameplayInputSystems) does not run:
/// the built-in mining, placement and hotbar input ignore the clicks, wheel
/// and number keys used in the menu. When the state returns to `Playing`,
/// [`PausePlugin`] releases every mouse button, so the press on "Resume" does
/// not keep mining.
///
/// # Simple usage
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
/// use voxel_framework::ui::PauseMenuPlugin;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
///     .add_plugins(PauseMenuPlugin)
///     .run();
/// ```
///
/// # With hand-registered player systems
///
/// Include [`player_cursor_system`](crate::player::player_cursor_system) so the
/// first click captures the cursor and focus loss releases it:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
/// use voxel_framework::player::{spawn_player, player_cursor_system, player_look,
///     player_move, player_resolve_collision};
/// use voxel_framework::pause::PauseState;
/// use voxel_framework::ui::PauseMenuPlugin;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
///     .add_plugins(PauseMenuPlugin)
///     .add_systems(Startup, spawn_player)
///     .add_systems(Update,
///         (player_cursor_system, player_look, player_move::<DefaultVoxel>,
///             player_resolve_collision::<DefaultVoxel>)
///             .chain()
///             .run_if(in_state(PauseState::Playing)),
///     );
/// ```
pub struct PauseMenuPlugin;

impl Plugin for PauseMenuPlugin {
    fn build(&self, app: &mut App) {
        // Embed the NotoSans TTF into the framework binary. The resulting asset
        // is reachable from any `AssetServer::load(...)` call via the
        // `embedded://` scheme — see [`EMBEDDED_NOTO_SANS_PATH`].
        embedded_asset!(app, "NotoSans-Regular.ttf");
        embedded_asset!(app, "NotoSansSymbols2-Regular.ttf");

        register_font_file_weight(app);
        app.init_resource::<PauseMenuConfig>();
        app.init_resource::<crate::world::InputBindings>();
        app.init_resource::<PauseMenuTheme>();
        app.init_resource::<PauseMenuButtonOutlines>();
        if !app.is_plugin_added::<PausePlugin>() {
            app.add_plugins(PausePlugin);
        }
        app.add_sub_state::<PauseMenuState>();
        app.add_message::<SaveSettingsRequest>();
        // Written by the rows of game-defined options. `register_setting`
        // registers it too; the menu must also run when no option exists.
        app.add_message::<SettingChanged>();

        // Populate `PauseMenuConfig::font` with the embedded NotoSans handle
        // when the user hasn't supplied their own font. Runs once on `Startup`,
        // which fires before any `OnEnter(Paused)` transition can spawn the
        // menu, so the handle is always ready by the time the menu is built.
        app.add_systems(Startup, load_default_font);

        // Playing — toggle on Escape
        app.add_systems(Update, toggle_pause.run_if(in_state(PauseState::Playing)));

        // Paused
        app.add_systems(OnEnter(PauseState::Paused), release_cursor);
        app.add_systems(
            OnEnter(PauseMenuState::Main),
            (spawn_pause_menu, outline_spawned_buttons::<PauseButton>).chain(),
        );
        app.add_systems(OnExit(PauseMenuState::Main), despawn_pause_menu);
        app.add_systems(
            Update,
            (handle_pause_buttons, escape_to_resume).run_if(in_state(PauseMenuState::Main)),
        );
        // Not tied to a state: it only reacts to a changed interaction of a
        // button that has an outline.
        app.add_systems(Update, update_button_outlines);

        // Settings
        app.add_systems(
            OnEnter(PauseMenuState::Settings),
            (
                spawn_settings_menu,
                outline_spawned_buttons::<SettingsButton>,
                outline_spawned_buttons::<CustomSettingButton>,
            )
                .chain(),
        );
        app.add_systems(OnExit(PauseMenuState::Settings), despawn_settings_menu);
        app.add_systems(
            Update,
            (handle_settings_buttons, handle_custom_setting_buttons)
                .run_if(in_state(PauseMenuState::Settings)),
        );
    }
}

/// The embedded font [`load_default_font`] put into [`PauseMenuConfig::font`],
/// kept to tell it apart from a font the game chose.
#[derive(Resource, Debug, Clone, PartialEq)]
struct EmbeddedMenuFont(Handle<Font>);

// ─── Default font loader ──────────────────────────────────────────────────────

/// Populates [`PauseMenuConfig::font`] with the embedded NotoSans font on
/// startup if the game has not supplied a custom font.
///
/// `Default` can't access the [`AssetServer`], so we use a startup sentinel:
/// when `font == Handle::default()` (the weak, uninitialised handle produced
/// by [`PauseMenuConfig::default()`]), we load the embedded font and overwrite
/// the field. Games that insert their own [`PauseMenuConfig`] before this
/// plugin — or before `Startup` runs — keep their custom handle untouched.
fn load_default_font(
    mut commands: Commands,
    mut cfg: ResMut<PauseMenuConfig>,
    asset_server: Res<AssetServer>,
) {
    if cfg.font == Handle::default() {
        cfg.font = asset_server.load(EMBEDDED_NOTO_SANS_PATH);
        commands.insert_resource(EmbeddedMenuFont(cfg.font.clone()));
    }
    if cfg.symbol_font == Handle::default() {
        cfg.symbol_font = asset_server.load(EMBEDDED_NOTO_SYMBOLS_PATH);
    }
}

// ─── Cursor helpers ───────────────────────────────────────────────────────────

/// Releases the cursor when entering [`PauseState::Paused`].
///
/// Called via `OnEnter(PauseState::Paused)`. Sets `CursorGrabMode::None` on the primary
/// window and makes the cursor visible so the player can interact with the
/// menu buttons.
fn release_cursor(mut windows: PrimaryCursor) {
    for (_, mut cursor) in &mut windows {
        cursor.grab_mode = bevy::window::CursorGrabMode::None;
        cursor.visible = true;
    }
}

/// The primary window and its cursor options: the only cursor the pause menu
/// manages.
type PrimaryCursor<'w, 's> = Query<
    'w,
    's,
    (&'static Window, &'static mut bevy::window::CursorOptions),
    With<bevy::window::PrimaryWindow>,
>;

/// Re-locks the cursor when returning to [`PauseState::Playing`].
///
/// Called as a plain function (not a system) from [`escape_to_resume`] and
/// [`handle_pause_buttons`] so that cursor re-lock and state transition happen
/// in the same frame without a one-frame gap.
///
/// An unfocused window is left alone: a window must be focused before its
/// cursor is captured, and a click captures it later.
fn lock_cursor(windows: &mut PrimaryCursor) {
    for (window, mut cursor) in windows.iter_mut() {
        if !window.focused {
            continue;
        }
        cursor.grab_mode = bevy::window::CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

// ─── Toggle pause ─────────────────────────────────────────────────────────────

/// Transitions from `Playing` → `Paused` when
/// [`InputAction::Pause`](crate::world::InputAction::Pause) is pressed
/// (Escape by default).
///
/// Runs only in [`PauseState::Playing`]. Also fires a
/// [`SfxEvent::PauseOpen`] sound request.
fn toggle_pause(
    input: crate::world::ActionInput,
    mut next: ResMut<NextState<PauseState>>,
    mut sfx: MessageWriter<SfxRequest>,
) {
    if input.just_pressed(crate::world::InputAction::Pause) {
        next.set(PauseState::Paused);
        sfx.write(SfxRequest {
            event: SfxEvent::PauseOpen,
            position: None,
        });
    }
}

/// Transitions from `Paused` → `Playing` when
/// [`InputAction::Pause`](crate::world::InputAction::Pause) is pressed.
///
/// Runs only in [`PauseMenuState::Main`]. Re-locks the cursor via
/// [`lock_cursor`] in the same frame and fires [`SfxEvent::PauseClose`].
fn escape_to_resume(
    input: crate::world::ActionInput,
    mut next: ResMut<NextState<PauseState>>,
    mut windows: PrimaryCursor,
    mut sfx: MessageWriter<SfxRequest>,
) {
    if input.just_pressed(crate::world::InputAction::Pause) {
        next.set(PauseState::Playing);
        lock_cursor(&mut windows);
        sfx.write(SfxRequest {
            event: SfxEvent::PauseClose,
            position: None,
        });
    }
}

// ─── Spawn helpers ────────────────────────────────────────────────────────────

fn spawn_btn<C: Component + ThemedButton>(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: C,
    id: AutomationId,
    width: f32,
    height: f32,
    font: Handle<Font>,
    theme: &PauseMenuTheme,
) {
    let colors = action.colors(theme);
    parent
        .spawn((
            action,
            id,
            Button,
            Node {
                width: Val::Px(width),
                height: Val::Px(height),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(theme.corner_radius)),
                ..default()
            },
            BackgroundColor(colors.normal),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(label),
                FontWeightFromFile,
                TextFont {
                    font,
                    font_size: 20.0,
                    ..default()
                },
                TextColor(colors.text),
            ));
        });
}

fn overlay_node(theme: &PauseMenuTheme) -> (Node, BackgroundColor) {
    (
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: Val::Px(14.0),
            ..default()
        },
        BackgroundColor(theme.overlay),
    )
}

/// The centered panel that holds a menu's title and controls.
///
/// It lays its children out exactly as the overlay used to (centered column,
/// 14 px gap), so with the default theme (no background, automatic width, no
/// padding) the menu looks as it did when the overlay held them directly.
fn panel_node(theme: &PauseMenuTheme) -> (PauseMenuPanel, Node, BackgroundColor) {
    (
        PauseMenuPanel,
        Node {
            width: theme.panel_width,
            padding: theme.panel_padding,
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: Val::Px(14.0),
            border_radius: BorderRadius::all(Val::Px(theme.corner_radius)),
            ..default()
        },
        BackgroundColor(theme.panel),
    )
}

// ─── Pause menu ───────────────────────────────────────────────────────────────

/// The fonts a menu is spawned with: the font of its titles, and the config
/// with the font of every other text.
///
/// [`UiFonts`] is the one place where a game names its two typefaces, and the
/// menus follow it: titles use `display`, the rest uses `text`. A default
/// handle in either field means "not chosen". A [`PauseMenuConfig::font`] the
/// game set itself stays the font of the text, so a game that configured only
/// the menu keeps what it had; the embedded font is not a choice of the game
/// and gives way to `UiFonts::text`. Without a display font the titles use
/// the font of the text.
fn menu_fonts(
    config: &PauseMenuConfig,
    ui_fonts: Option<&UiFonts>,
    embedded: Option<&EmbeddedMenuFont>,
) -> (Handle<Font>, PauseMenuConfig) {
    let chosen = |font: &Handle<Font>| *font != Handle::default();
    let set_by_game = chosen(&config.font) && embedded.is_none_or(|e| e.0 != config.font);
    let text = match ui_fonts {
        Some(fonts) if !set_by_game && chosen(&fonts.text) => fonts.text.clone(),
        _ => config.font.clone(),
    };
    let title = match ui_fonts {
        Some(fonts) if chosen(&fonts.display) => fonts.display.clone(),
        _ => text.clone(),
    };
    let config = PauseMenuConfig {
        font: text,
        symbol_font: config.symbol_font.clone(),
    };
    (title, config)
}

/// Spawns the pause menu overlay when entering [`PauseMenuState::Main`].
///
/// Builds a full-screen semi-transparent overlay with a centered panel that
/// holds the title and three buttons: Resume, Settings, and Quit. Colors and
/// panel layout come from [`PauseMenuTheme`]. Runs via `OnEnter(Paused)`.
fn spawn_pause_menu(
    mut commands: Commands,
    config: Res<PauseMenuConfig>,
    theme: Option<Res<PauseMenuTheme>>,
    ui_fonts: Option<Res<UiFonts>>,
    embedded: Option<Res<EmbeddedMenuFont>>,
) {
    let theme = current_theme(theme);
    let (title_font, config) = menu_fonts(&config, ui_fonts.as_deref(), embedded.as_deref());
    let (node, bg) = overlay_node(&theme);
    commands
        .spawn((PauseMenuRoot, AutomationId::new("pause.menu"), node, bg))
        .with_children(|overlay| {
            overlay.spawn(panel_node(&theme)).with_children(|p| {
                p.spawn((
                    Text::new("PAUSED"),
                    FontWeightFromFile,
                    TextFont {
                        font: title_font,
                        font_size: 52.0,
                        ..default()
                    },
                    TextColor(theme.header),
                    Node {
                        margin: UiRect::bottom(Val::Px(28.0)),
                        ..default()
                    },
                ));
                spawn_btn(
                    p,
                    "Resume",
                    PauseButton::Resume,
                    AutomationId::new("pause.resume"),
                    280.0,
                    52.0,
                    config.font.clone(),
                    &theme,
                );
                spawn_btn(
                    p,
                    "Settings",
                    PauseButton::Settings,
                    AutomationId::new("pause.settings"),
                    280.0,
                    52.0,
                    config.font.clone(),
                    &theme,
                );
                spawn_btn(
                    p,
                    "Quit",
                    PauseButton::Quit,
                    AutomationId::new("pause.quit"),
                    280.0,
                    52.0,
                    config.font.clone(),
                    &theme,
                );
            });
        });
}

/// Despawns the pause menu overlay when leaving [`PauseMenuState::Main`].
///
/// Runs via `OnExit(Paused)`, which fires for both `Paused → Playing` and
/// `Paused → Settings` transitions.
fn despawn_pause_menu(mut commands: Commands, q: Query<Entity, With<PauseMenuRoot>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

/// Handles hover/press styling and click actions for pause menu buttons.
///
/// Runs every frame in [`PauseMenuState::Main`]. Updates button background
/// colors on hover and press from [`PauseMenuTheme`], then on `Pressed`
/// dispatches: Resume → `PauseState::Playing` (re-locks cursor), Settings → `Settings`,
/// Quit → [`AppExit`].
fn handle_pause_buttons(
    mut q: Query<
        (&Interaction, &mut BackgroundColor, &PauseButton),
        (Changed<Interaction>, With<Button>),
    >,
    mut next: ResMut<NextState<PauseMenuState>>,
    mut pause: ResMut<NextState<PauseState>>,
    mut windows: PrimaryCursor,
    mut app_exit: MessageWriter<AppExit>,
    mut sfx: MessageWriter<SfxRequest>,
    theme: Option<Res<PauseMenuTheme>>,
) {
    let theme = current_theme(theme);
    for (interaction, mut bg, action) in &mut q {
        *bg = BackgroundColor(action.colors(&theme).background(*interaction));
        if *interaction != Interaction::Pressed {
            continue;
        }
        match action {
            PauseButton::Resume => {
                pause.set(PauseState::Playing);
                lock_cursor(&mut windows);
                sfx.write(SfxRequest {
                    event: SfxEvent::PauseClose,
                    position: None,
                });
            }
            PauseButton::Settings => next.set(PauseMenuState::Settings),
            PauseButton::Quit => {
                app_exit.write(AppExit::Success);
            }
        }
    }
}

// ─── Settings menu ────────────────────────────────────────────────────────────

/// Spawns the settings overlay when entering [`PauseMenuState::Settings`].
///
/// Reads the current FOV from the [`Camera3d`] projection, the current SFX
/// volume from [`SfxConfig`], the render distance from [`WorldConfig`], and the
/// mouse sensitivity from [`PlayerConfig`] to initialise the slider labels.
/// Runs via `OnEnter(Settings)`.
fn spawn_settings_menu(
    mut commands: Commands,
    sfx_config: Res<SfxConfig>,
    world_config: Option<Res<WorldConfig>>,
    player_config: Option<Res<PlayerConfig>>,
    camera_q: Query<&Projection, With<Camera3d>>,
    config: Res<PauseMenuConfig>,
    theme: Option<Res<PauseMenuTheme>>,
    custom: Option<Res<CustomSettings>>,
    (ui_fonts, embedded): (Option<Res<UiFonts>>, Option<Res<EmbeddedMenuFont>>),
) {
    let (title_font, config) = menu_fonts(&config, ui_fonts.as_deref(), embedded.as_deref());
    let fov_deg = camera_q
        .single()
        .ok()
        .and_then(|p| {
            if let Projection::Perspective(pp) = p {
                Some(pp.fov.to_degrees())
            } else {
                None
            }
        })
        .unwrap_or(90.0);
    let volume_pct = sfx_config.volume * 100.0;
    // The value in effect, as `PersistedSettings::capture` saves it.
    let render_dist_chunks = world_config
        .as_ref()
        .map_or(10, |wc| render_distance_chunks(wc.load_distance));
    let sensitivity_pct = player_config
        .as_ref()
        .map(|pc| ((pc.sensitivity * 100.0).round() as i32).clamp(10, 100))
        .unwrap_or(100);

    let theme = current_theme(theme);
    let (node, bg) = overlay_node(&theme);
    commands
        .spawn((
            SettingsMenuRoot,
            AutomationId::new("settings.menu"),
            node,
            bg,
        ))
        .with_children(|overlay| {
            overlay.spawn(panel_node(&theme)).with_children(|p| {
                p.spawn((
                    Text::new("SETTINGS"),
                    FontWeightFromFile,
                    TextFont {
                        font: title_font,
                        font_size: 42.0,
                        ..default()
                    },
                    TextColor(theme.header),
                    Node {
                        margin: UiRect::bottom(Val::Px(20.0)),
                        ..default()
                    },
                ));

                p.spawn(settings_rows_node()).with_children(|p| {
                    spawn_slider_row(
                        p,
                        "Field of View",
                        "settings.fov",
                        format!("{fov_deg:.0}°"),
                        &["120°".to_string()],
                        FovLabel,
                        SettingsButton::FovDec,
                        SettingsButton::FovInc,
                        config.font.clone(),
                        config.symbol_font.clone(),
                        &theme,
                    );

                    spawn_slider_row(
                        p,
                        "SFX Volume",
                        "settings.sfx_volume",
                        format!("{volume_pct:.0}%"),
                        &["100%".to_string()],
                        VolumeLabel,
                        SettingsButton::VolumeDec,
                        SettingsButton::VolumeInc,
                        config.font.clone(),
                        config.symbol_font.clone(),
                        &theme,
                    );

                    spawn_slider_row(
                        p,
                        "Render Distance",
                        "settings.render_distance",
                        format!("{render_dist_chunks} chunks"),
                        &["32 chunks".to_string()],
                        RenderDistLabel,
                        SettingsButton::RenderDistDec,
                        SettingsButton::RenderDistInc,
                        config.font.clone(),
                        config.symbol_font.clone(),
                        &theme,
                    );

                    spawn_slider_row(
                        p,
                        "Sensitivity",
                        "settings.sensitivity",
                        format!("{sensitivity_pct:.0}%"),
                        &["100%".to_string()],
                        SensitivityLabel,
                        SettingsButton::SensitivityDec,
                        SettingsButton::SensitivityInc,
                        config.font.clone(),
                        config.symbol_font.clone(),
                        &theme,
                    );

                    // Options the game registered, in registration order.
                    for def in custom.iter().flat_map(|custom| custom.defs()) {
                        let key = def.key();
                        spawn_slider_row(
                            p,
                            def.label(),
                            &format!("settings.custom.{key}"),
                            custom
                                .as_ref()
                                .and_then(|custom| custom.display(key))
                                .unwrap_or_default(),
                            &custom
                                .as_ref()
                                .map(|custom| custom.widest_displays(key))
                                .unwrap_or_default(),
                            CustomSettingLabel(key.to_string()),
                            CustomSettingButton {
                                key: key.to_string(),
                                increase: false,
                            },
                            CustomSettingButton {
                                key: key.to_string(),
                                increase: true,
                            },
                            config.font.clone(),
                            config.symbol_font.clone(),
                            &theme,
                        );
                    }
                });

                p.spawn(Node {
                    margin: UiRect::top(Val::Px(20.0)),
                    ..default()
                })
                .with_children(|row| {
                    spawn_btn(
                        row,
                        "< Back",
                        SettingsButton::Back,
                        AutomationId::new("settings.back"),
                        200.0,
                        50.0,
                        config.font.clone(),
                        &theme,
                    );
                });
            });
        });
}

/// Narrowest the label column of the settings rows gets.
const SETTING_LABEL_MIN_WIDTH: f32 = 200.0;
/// Narrowest the value column of the settings rows gets.
const SETTING_VALUE_MIN_WIDTH: f32 = 80.0;

/// The grid that holds every settings row: label, decrease button, value,
/// increase button.
///
/// One grid for all the rows, instead of one flex row each, lets the widest
/// label and the widest value set the width of their columns for every row.
/// Neither a label nor a value wraps, whatever the font or the length of a
/// registered setting's name, and the buttons of all rows stay aligned. Each
/// value cell also reserves room for the widest values of its row (see
/// [`spawn_slider_row`]), so the column keeps its width as values change. The
/// gaps are the ones the separate rows had (12 px between columns, 14 px
/// between rows).
fn settings_rows_node() -> Node {
    Node {
        display: Display::Grid,
        grid_template_columns: vec![
            GridTrack::minmax(
                MinTrackSizingFunction::Px(SETTING_LABEL_MIN_WIDTH),
                MaxTrackSizingFunction::MaxContent,
            ),
            GridTrack::auto(),
            GridTrack::minmax(
                MinTrackSizingFunction::Px(SETTING_VALUE_MIN_WIDTH),
                MaxTrackSizingFunction::MaxContent,
            ),
            GridTrack::auto(),
        ],
        column_gap: Val::Px(12.0),
        row_gap: Val::Px(14.0),
        align_items: AlignItems::Center,
        ..default()
    }
}

/// Spawns the four cells of one settings row into the grid of
/// [`settings_rows_node`].
fn spawn_slider_row<L: Component, D: Component + ThemedButton, I: Component + ThemedButton>(
    row: &mut ChildSpawnerCommands,
    label: &str,
    id: &str,
    value: String,
    widest: &[String],
    value_marker: L,
    dec: D,
    inc: I,
    font: Handle<Font>,
    symbol_font: Handle<Font>,
    theme: &PauseMenuTheme,
) {
    row.spawn((
        Text::new(label),
        FontWeightFromFile,
        TextFont {
            font: font.clone(),
            font_size: 20.0,
            ..default()
        },
        TextColor(theme.label),
        TextLayout::new_with_linebreak(LineBreak::NoWrap),
    ));
    spawn_btn(
        row,
        "\u{25C0}",
        dec,
        AutomationId::new(format!("{id}.decrease")),
        44.0,
        44.0,
        symbol_font.clone(),
        theme,
    );
    // The value cell stacks the value on top of hidden copies of the widest
    // values of the row, so the cell is as wide as the widest of them and
    // the row does not move while the player changes the value.
    let value_font = TextFont {
        font,
        font_size: 22.0,
        ..default()
    };
    let stacked = || Node {
        grid_row: GridPlacement::start(1),
        grid_column: GridPlacement::start(1),
        justify_self: JustifySelf::Center,
        ..default()
    };
    row.spawn(Node {
        display: Display::Grid,
        justify_self: JustifySelf::Center,
        ..default()
    })
    .with_children(|cell| {
        cell.spawn((
            value_marker,
            AutomationId::new(format!("{id}.value")),
            Text::new(value),
            FontWeightFromFile,
            value_font.clone(),
            TextColor(theme.text),
            TextLayout::new_with_linebreak(LineBreak::NoWrap),
            stacked(),
        ));
        for text in widest {
            cell.spawn((
                SettingValueSizer,
                Text::new(text.clone()),
                FontWeightFromFile,
                value_font.clone(),
                TextLayout::new_with_linebreak(LineBreak::NoWrap),
                stacked(),
                Visibility::Hidden,
            ));
        }
    });
    spawn_btn(
        row,
        "\u{25B6}",
        inc,
        AutomationId::new(format!("{id}.increase")),
        44.0,
        44.0,
        symbol_font,
        theme,
    );
}

/// Despawns the settings overlay when leaving [`PauseMenuState::Settings`].
///
/// Runs via `OnExit(Settings)`. The only exit transition is `Settings → Paused`
/// via the Back button.
fn despawn_settings_menu(mut commands: Commands, q: Query<Entity, With<SettingsMenuRoot>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

/// Handles hover/press styling and click actions for settings menu buttons.
///
/// Runs every frame in [`PauseMenuState::Settings`]. Updates button background
/// colors from [`PauseMenuTheme`] and adjusts values on press:
/// - `FovInc` / `FovDec`: changes FOV by ±5° (clamped `50°`–`120°`) and updates
///   [`FovLabel`] text, the [`Camera3d`] perspective projection and
///   [`PlayerConfig::fov_degrees`].
/// - `VolumeInc` / `VolumeDec`: changes [`SfxConfig::volume`] by ±0.1 (clamped
///   `0.0`–`1.0`) and updates [`VolumeLabel`] text.
/// - `RenderDistInc` / `RenderDistDec`: moves [`WorldConfig::load_distance`] to
///   the next even chunk count up or down (±2 chunks from an even count,
///   clamped `4`–`32`) and updates [`RenderDistLabel`] text and
///   [`ChunkManager`] distances.
/// - `SensitivityInc` / `SensitivityDec`: changes [`PlayerConfig::sensitivity`] by
///   ±1% (clamped `10`–`100`), applies it to every live [`Player`] so mouse
///   look changes immediately, and updates [`SensitivityLabel`] text.
/// - `Back`: emits [`SaveSettingsRequest`] and transitions to [`PauseMenuState::Main`].
fn handle_settings_buttons(
    mut q: Query<
        (&Interaction, &mut BackgroundColor, &SettingsButton),
        (Changed<Interaction>, With<Button>),
    >,
    mut sfx_config: ResMut<SfxConfig>,
    mut world_config: Option<ResMut<WorldConfig>>,
    mut chunk_manager: Option<ResMut<ChunkManager>>,
    mut player_config: Option<ResMut<PlayerConfig>>,
    mut next: ResMut<NextState<PauseMenuState>>,
    mut fov_label: Query<
        &mut Text,
        (
            With<FovLabel>,
            Without<VolumeLabel>,
            Without<RenderDistLabel>,
            Without<SensitivityLabel>,
        ),
    >,
    mut vol_label: Query<
        &mut Text,
        (
            With<VolumeLabel>,
            Without<FovLabel>,
            Without<RenderDistLabel>,
            Without<SensitivityLabel>,
        ),
    >,
    mut rdist_label: Query<
        &mut Text,
        (
            With<RenderDistLabel>,
            Without<FovLabel>,
            Without<VolumeLabel>,
            Without<SensitivityLabel>,
        ),
    >,
    mut sens_label: Query<
        &mut Text,
        (
            With<SensitivityLabel>,
            Without<FovLabel>,
            Without<VolumeLabel>,
            Without<RenderDistLabel>,
        ),
    >,
    mut camera_q: Query<&mut Projection, With<Camera3d>>,
    mut players: Query<&mut Player>,
    mut save_writer: MessageWriter<SaveSettingsRequest>,
    theme: Option<Res<PauseMenuTheme>>,
) {
    let theme = current_theme(theme);
    for (interaction, mut bg, action) in &mut q {
        *bg = BackgroundColor(action.colors(&theme).background(*interaction));
        if *interaction != Interaction::Pressed {
            continue;
        }

        match action {
            SettingsButton::FovInc | SettingsButton::FovDec => {
                if let Ok(mut proj) = camera_q.single_mut()
                    && let Projection::Perspective(ref mut pp) = *proj
                {
                    let new_fov = step_fov_degrees(
                        pp.fov.to_degrees(),
                        matches!(action, SettingsButton::FovInc),
                    );
                    pp.fov = new_fov.to_radians();
                    // Keep the configured value in step with the camera,
                    // so it is the one place to read the field of view.
                    if let Some(ref mut pc) = player_config {
                        pc.fov_degrees = new_fov;
                    }
                    if let Ok(mut t) = fov_label.single_mut() {
                        **t = format!("{new_fov:.0}°");
                    }
                }
            }
            SettingsButton::VolumeInc | SettingsButton::VolumeDec => {
                sfx_config.volume = step_volume(
                    sfx_config.volume,
                    matches!(action, SettingsButton::VolumeInc),
                );
                let pct = sfx_config.volume * 100.0;
                if let Ok(mut t) = vol_label.single_mut() {
                    **t = format!("{pct:.0}%");
                }
            }
            SettingsButton::RenderDistInc | SettingsButton::RenderDistDec => {
                if let Some(ref mut wc) = world_config {
                    let new_chunks = step_render_distance_chunks(
                        wc.load_distance,
                        matches!(action, SettingsButton::RenderDistInc),
                    );
                    wc.load_distance = new_chunks as f32 * RENDER_DISTANCE_STEP;
                    wc.unload_distance = wc.load_distance + RENDER_DISTANCE_UNLOAD_MARGIN;
                    if let Some(ref mut cm) = chunk_manager {
                        cm.load_distance = wc.load_distance;
                        cm.unload_distance = wc.unload_distance;
                    }
                    if let Ok(mut t) = rdist_label.single_mut() {
                        **t = format!("{new_chunks} chunks");
                    }
                }
            }
            SettingsButton::SensitivityInc | SettingsButton::SensitivityDec => {
                if let Some(ref mut pc) = player_config {
                    let new_pct = step_sensitivity_pct(
                        pc.sensitivity,
                        matches!(action, SettingsButton::SensitivityInc),
                    );
                    pc.sensitivity = new_pct as f32 / 100.0;
                    // `Player::sensitivity` is copied from the config at spawn
                    // and is what mouse look reads, so update live players too;
                    // otherwise the change only applied after a restart.
                    for mut player in &mut players {
                        player.sensitivity = pc.sensitivity;
                    }
                    if let Ok(mut t) = sens_label.single_mut() {
                        **t = format!("{new_pct:.0}%");
                    }
                }
            }
            SettingsButton::Back => {
                save_writer.write(SaveSettingsRequest);
                next.set(PauseMenuState::Main);
            }
        }
    }
}

/// Handles the buttons of game-defined option rows.
///
/// Runs every frame in [`PauseMenuState::Settings`]. A press moves the option
/// one step in [`CustomSettings`], updates the value text of its row and
/// writes [`SettingChanged`] when the value changed. The menu does not
/// interpret the option; the game reacts to the message.
fn handle_custom_setting_buttons(
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor, &CustomSettingButton),
        (Changed<Interaction>, With<Button>),
    >,
    mut labels: Query<(&CustomSettingLabel, &mut Text)>,
    custom: Option<ResMut<CustomSettings>>,
    mut changes: MessageWriter<SettingChanged>,
    theme: Option<Res<PauseMenuTheme>>,
) {
    let theme = current_theme(theme);
    let Some(mut custom) = custom else {
        return;
    };
    for (interaction, mut background, button) in &mut buttons {
        *background = BackgroundColor(button.colors(&theme).background(*interaction));
        if *interaction != Interaction::Pressed {
            continue;
        }
        // Step without marking the resource as changed when nothing moved,
        // for example a stepper already at its limit.
        if !custom
            .bypass_change_detection()
            .step(&button.key, button.increase)
        {
            continue;
        }
        custom.set_changed();
        let shown = custom.display(&button.key).unwrap_or_default();
        for (label, mut text) in &mut labels {
            if label.0 == button.key {
                **text = shown.clone();
            }
        }
        changes.write(SettingChanged {
            key: button.key.clone(),
        });
    }
}

// ─── Slider steps ─────────────────────────────────────────────────────────────
//
// Pure helpers behind the settings buttons, kept separate from the Bevy system
// so the rules (step size, limits, rounding) are unit-testable.

/// Next field of view in degrees: ±5°, clamped to `50`–`120`.
fn step_fov_degrees(current_deg: f32, increase: bool) -> f32 {
    let delta = if increase { 5.0 } else { -5.0 };
    (current_deg + delta).clamp(50.0, 120.0)
}

/// Next SFX volume: ±0.1, clamped to `0.0`–`1.0`.
fn step_volume(current: f32, increase: bool) -> f32 {
    let delta = if increase { 0.1 } else { -0.1 };
    (current + delta).clamp(0.0, 1.0)
}

/// Next render distance in chunks: the current `load_distance` in whole
/// chunks (see [`render_distance_chunks`]) moves to the next even count up or
/// down, so an odd value reaches its even neighbor and an even one moves by
/// two, clamped to `4`–`32`.
fn step_render_distance_chunks(load_distance: f32, increase: bool) -> u32 {
    let current = render_distance_chunks(load_distance);
    let next = if increase {
        (current / 2 + 1) * 2
    } else {
        (current - 1) / 2 * 2
    };
    next.clamp(4, 32)
}

/// Next mouse sensitivity in percent: ±1%, clamped to `10`–`100`.
fn step_sensitivity_pct(sensitivity: f32, increase: bool) -> i32 {
    let current_pct = (sensitivity * 100.0).round() as i32;
    let delta = if increase { 1 } else { -1 };
    (current_pct + delta).clamp(10, 100)
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::PersistedSettings;
    use bevy::ecs::message::Messages;
    use bevy::ecs::system::RunSystemOnce;

    use crate::player::player_cursor_system;
    use crate::ui::fonts::test_fonts;
    use bevy::state::app::StatesPlugin;
    use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

    /// Headless app with the pause transitions wired as [`PauseMenuPlugin`]
    /// does (minus UI and assets) plus the player's cursor system, and a
    /// focused primary window with a free cursor.
    fn pause_cursor_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(StatesPlugin);
        app.init_state::<PauseState>();
        app.add_sub_state::<PauseMenuState>();
        app.add_message::<SfxRequest>();
        app.init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<ButtonInput<MouseButton>>();
        app.add_systems(
            Update,
            (
                toggle_pause.run_if(in_state(PauseState::Playing)),
                escape_to_resume.run_if(in_state(PauseMenuState::Main)),
                player_cursor_system.run_if(in_state(PauseState::Playing)),
            ),
        );
        app.add_systems(OnEnter(PauseState::Paused), release_cursor);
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
        (app, window)
    }

    /// Presses `key` for one frame, then runs a second frame so the state
    /// transition it requested is applied.
    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
    }

    fn click(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
    }

    fn pause_state(app: &App) -> PauseState {
        *app.world().resource::<State<PauseState>>().get()
    }

    fn grab(app: &App, window: Entity) -> CursorGrabMode {
        app.world()
            .get::<CursorOptions>(window)
            .expect("window should still exist")
            .grab_mode
    }

    #[test]
    fn rebinding_pause_changes_what_opens_and_closes_the_menu() {
        use crate::world::{InputAction, InputBindings};
        let (mut app, _) = pause_cursor_app();
        let mut bindings = InputBindings::default();
        bindings.set(InputAction::Pause, [KeyCode::KeyP]);
        app.insert_resource(bindings);

        tap(&mut app, KeyCode::Escape);
        assert_eq!(pause_state(&app), PauseState::Playing);
        tap(&mut app, KeyCode::KeyP);
        assert_eq!(pause_state(&app), PauseState::Paused);
        tap(&mut app, KeyCode::Escape);
        assert_eq!(pause_state(&app), PauseState::Paused);
        tap(&mut app, KeyCode::KeyP);
        assert_eq!(pause_state(&app), PauseState::Playing);
    }

    #[test]
    fn cursor_follows_pause_focus_and_click_with_the_player_cursor_system() {
        let (mut app, window) = pause_cursor_app();

        // Escape before the first click opens the menu; it must not close the window.
        tap(&mut app, KeyCode::Escape);
        assert_eq!(pause_state(&app), PauseState::Paused);
        assert_eq!(grab(&app, window), CursorGrabMode::None);

        // Escape again resumes with the cursor captured.
        tap(&mut app, KeyCode::Escape);
        assert_eq!(pause_state(&app), PauseState::Playing);
        assert_eq!(grab(&app, window), CursorGrabMode::Locked);

        // Losing focus releases the cursor without pausing.
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        app.update();
        assert_eq!(grab(&app, window), CursorGrabMode::None);
        assert_eq!(pause_state(&app), PauseState::Playing);

        // Regaining focus alone does not recapture; a click does.
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        app.update();
        assert_eq!(grab(&app, window), CursorGrabMode::None);
        click(&mut app);
        assert_eq!(grab(&app, window), CursorGrabMode::Locked);

        // Pausing from a captured cursor releases it for the menu.
        tap(&mut app, KeyCode::Escape);
        assert_eq!(pause_state(&app), PauseState::Paused);
        assert_eq!(grab(&app, window), CursorGrabMode::None);
    }

    #[test]
    fn resuming_does_not_capture_an_unfocused_window() {
        let (mut app, window) = pause_cursor_app();
        tap(&mut app, KeyCode::Escape);
        assert_eq!(pause_state(&app), PauseState::Paused);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        // Checked before the next frame, where the player's cursor system
        // would release an unfocused capture anyway.
        assert_eq!(grab(&app, window), CursorGrabMode::None);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();

        assert_eq!(pause_state(&app), PauseState::Playing);
        assert_eq!(grab(&app, window), CursorGrabMode::None);
    }

    #[test]
    fn pause_cursor_changes_only_touch_the_primary_window() {
        let (mut app, window) = pause_cursor_app();
        let secondary = app
            .world_mut()
            .spawn((
                Window {
                    focused: false,
                    ..default()
                },
                CursorOptions {
                    grab_mode: CursorGrabMode::Confined,
                    ..default()
                },
            ))
            .id();

        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::Escape);

        assert_eq!(grab(&app, window), CursorGrabMode::Locked);
        assert_eq!(grab(&app, secondary), CursorGrabMode::Confined);
    }

    #[test]
    fn fov_steps_by_five_degrees_within_limits() {
        assert_eq!(step_fov_degrees(70.0, true), 75.0);
        assert_eq!(step_fov_degrees(70.0, false), 65.0);
        assert_eq!(step_fov_degrees(118.0, true), 120.0);
        assert_eq!(step_fov_degrees(52.0, false), 50.0);
    }

    #[test]
    fn volume_steps_by_a_tenth_within_limits() {
        assert!((step_volume(0.5, true) - 0.6).abs() < 1e-6);
        assert!((step_volume(0.5, false) - 0.4).abs() < 1e-6);
        assert_eq!(step_volume(0.95, true), 1.0);
        assert_eq!(step_volume(0.05, false), 0.0);
    }

    #[test]
    fn render_distance_steps_by_two_chunks_within_limits() {
        // Default load distance is 150 units ≈ 9.4 chunks, shown as 9: the
        // arrows move to the even neighbor first.
        assert_eq!(step_render_distance_chunks(150.0, true), 10);
        assert_eq!(step_render_distance_chunks(150.0, false), 8);
        assert_eq!(step_render_distance_chunks(8.0 * 16.0, true), 10);
        assert_eq!(step_render_distance_chunks(8.0 * 16.0, false), 6);
        assert_eq!(step_render_distance_chunks(31.0 * 16.0, true), 32);
        assert_eq!(step_render_distance_chunks(5.0 * 16.0, false), 4);
        assert_eq!(step_render_distance_chunks(32.0 * 16.0, true), 32);
        assert_eq!(step_render_distance_chunks(4.0 * 16.0, false), 4);
        // Values outside the slider range are clamped first.
        assert_eq!(step_render_distance_chunks(1000.0 * 16.0, false), 30);
    }

    #[test]
    fn the_settings_menu_shows_the_render_distance_that_is_saved() {
        let mut world = menu_world(None);
        let config = WorldConfig::default();
        assert_eq!(config.load_distance, 150.0);
        world.insert_resource(config.clone());

        open_settings_menu(&mut world);

        let mut labels = world.query_filtered::<&Text, With<RenderDistLabel>>();
        let shown: Vec<String> = labels.iter(&world).map(|t| t.0.clone()).collect();
        let saved = PersistedSettings::capture(None, Some(&config), None);
        assert_eq!(saved.render_distance_chunks, 9);
        assert_eq!(shown, ["9 chunks"]);
    }

    #[test]
    fn sensitivity_steps_by_one_percent_within_limits() {
        assert_eq!(step_sensitivity_pct(1.0, false), 99);
        assert_eq!(step_sensitivity_pct(1.0, true), 100);
        assert_eq!(step_sensitivity_pct(0.5, true), 51);
        assert_eq!(step_sensitivity_pct(0.1, false), 10);
    }

    /// World with the resources `handle_settings_buttons` needs and one
    /// pressed button.
    fn settings_world(pressed: SettingsButton) -> World {
        let mut world = World::new();
        world.insert_resource(SfxConfig::default());
        world.init_resource::<NextState<PauseMenuState>>();
        world.init_resource::<Messages<SaveSettingsRequest>>();
        world.spawn((
            Button,
            Interaction::Pressed,
            BackgroundColor(Color::NONE),
            pressed,
        ));
        world
    }

    fn press(world: &mut World) {
        world
            .run_system_once(handle_settings_buttons)
            .expect("handle_settings_buttons should run");
    }

    #[test]
    fn sensitivity_button_updates_config_and_live_players() {
        let mut world = settings_world(SettingsButton::SensitivityDec);
        world.insert_resource(PlayerConfig::default());
        let player = world.spawn(Player::default()).id();
        assert_eq!(world.get::<Player>(player).unwrap().sensitivity, 1.0);

        press(&mut world);

        assert!((world.resource::<PlayerConfig>().sensitivity - 0.99).abs() < 1e-6);
        assert!(
            (world.get::<Player>(player).unwrap().sensitivity - 0.99).abs() < 1e-6,
            "the live player must pick up the new sensitivity without a restart"
        );
    }

    /// World with a spawned settings menu and two game-defined options.
    fn world_with_custom_options() -> World {
        use crate::settings::SettingDef;
        let mut world = World::new();
        world.insert_resource(SfxConfig::default());
        world.init_resource::<PauseMenuConfig>();
        world.init_resource::<Messages<SettingChanged>>();
        let mut custom = CustomSettings::default();
        custom.register(SettingDef::toggle("chamfer", "Edge chamfer", true));
        custom.register(SettingDef::stepper(
            "scale", "UI scale", 0.5, 2.0, 0.25, 1.0,
        ));
        world.insert_resource(custom);
        world
            .run_system_once(spawn_settings_menu)
            .expect("spawn_settings_menu should run");
        world
    }

    fn custom_label(world: &mut World, key: &str) -> String {
        let mut labels = world.query::<(&CustomSettingLabel, &Text)>();
        labels
            .iter(world)
            .find(|(label, _)| label.0 == key)
            .map(|(_, text)| text.0.clone())
            .expect("a row for the option")
    }

    fn press_custom(world: &mut World, key: &str, increase: bool) {
        let mut buttons = world.query::<(Entity, &CustomSettingButton)>();
        let entity = buttons
            .iter(world)
            .find(|(_, button)| button.key == key && button.increase == increase)
            .map(|(entity, _)| entity)
            .expect("a button for the option");
        world.entity_mut(entity).insert(Interaction::Pressed);
        world
            .run_system_once(handle_custom_setting_buttons)
            .expect("handle_custom_setting_buttons should run");
        world.entity_mut(entity).insert(Interaction::None);
    }

    fn changed_keys(world: &mut World) -> Vec<String> {
        world
            .resource_mut::<Messages<SettingChanged>>()
            .drain()
            .map(|change| change.key)
            .collect()
    }

    #[test]
    fn the_settings_menu_lists_game_defined_options_after_the_built_in_ones() {
        let mut world = world_with_custom_options();

        assert_eq!(custom_label(&mut world, "chamfer"), "On");
        assert_eq!(custom_label(&mut world, "scale"), "1.00");
        let mut texts = world.query::<&Text>();
        let all: Vec<String> = texts.iter(&world).map(|text| text.0.clone()).collect();
        let position = |label: &str| all.iter().position(|text| text == label).unwrap();
        assert!(position("Sensitivity") < position("Edge chamfer"));
        assert!(position("Edge chamfer") < position("UI scale"));
        assert!(position("UI scale") < position("< Back"));
    }

    #[test]
    fn pressing_a_game_defined_option_changes_its_value_text_and_announces_it() {
        let mut world = world_with_custom_options();

        press_custom(&mut world, "chamfer", true);
        assert_eq!(
            world.resource::<CustomSettings>().bool("chamfer"),
            Some(false)
        );
        assert_eq!(custom_label(&mut world, "chamfer"), "Off");
        assert_eq!(changed_keys(&mut world), ["chamfer"]);

        press_custom(&mut world, "scale", false);
        assert_eq!(
            world.resource::<CustomSettings>().number("scale"),
            Some(0.75)
        );
        assert_eq!(custom_label(&mut world, "scale"), "0.75");
        assert_eq!(changed_keys(&mut world), ["scale"]);
    }

    #[test]
    fn a_stepper_at_its_limit_announces_nothing() {
        let mut world = world_with_custom_options();
        for _ in 0..4 {
            press_custom(&mut world, "scale", true);
        }
        assert_eq!(
            world.resource::<CustomSettings>().number("scale"),
            Some(2.0)
        );
        changed_keys(&mut world);

        press_custom(&mut world, "scale", true);

        assert!(changed_keys(&mut world).is_empty());
        assert_eq!(custom_label(&mut world, "scale"), "2.00");
    }

    #[test]
    fn without_game_defined_options_the_settings_menu_has_no_extra_rows() {
        let mut world = World::new();
        world.insert_resource(SfxConfig::default());
        world.init_resource::<PauseMenuConfig>();
        world
            .run_system_once(spawn_settings_menu)
            .expect("spawn_settings_menu should run");

        let mut labels = world.query::<&CustomSettingLabel>();
        assert_eq!(labels.iter(&world).count(), 0);
    }

    #[test]
    fn fov_button_updates_the_camera_and_the_player_config() {
        let mut world = settings_world(SettingsButton::FovInc);
        world.insert_resource(PlayerConfig {
            fov_degrees: 70.0,
            ..default()
        });
        let camera = world
            .spawn((
                Camera3d::default(),
                Projection::Perspective(PerspectiveProjection {
                    fov: 70.0_f32.to_radians(),
                    ..default()
                }),
            ))
            .id();

        press(&mut world);

        let Projection::Perspective(perspective) = world.get::<Projection>(camera).unwrap() else {
            panic!("perspective camera");
        };
        assert!((perspective.fov.to_degrees() - 75.0).abs() < 1e-3);
        assert!((world.resource::<PlayerConfig>().fov_degrees - 75.0).abs() < 1e-3);
    }

    #[test]
    fn volume_button_updates_sfx_config() {
        let mut world = settings_world(SettingsButton::VolumeDec);
        let before = world.resource::<SfxConfig>().volume;

        press(&mut world);

        let after = world.resource::<SfxConfig>().volume;
        assert!((after - (before - 0.1).clamp(0.0, 1.0)).abs() < 1e-6);
    }

    #[test]
    fn back_button_requests_save_and_returns_to_pause() {
        let mut world = settings_world(SettingsButton::Back);

        press(&mut world);

        let saves = world.resource::<Messages<SaveSettingsRequest>>();
        assert_eq!(saves.iter_current_update_messages().count(), 1);
        assert!(matches!(
            *world.resource::<NextState<PauseMenuState>>(),
            NextState::Pending(PauseMenuState::Main)
        ));
    }

    // ─── Theme ───────────────────────────────────────────────────────────────

    const PRIMARY: ButtonColors = ButtonColors {
        normal: Color::srgb(0.10, 0.20, 0.30),
        hovered: Color::srgb(0.11, 0.21, 0.31),
        pressed: Color::srgb(0.12, 0.22, 0.32),
        text: Color::srgb(0.13, 0.23, 0.33),
    };
    const SECONDARY: ButtonColors = ButtonColors {
        normal: Color::srgb(0.40, 0.50, 0.60),
        hovered: Color::srgb(0.41, 0.51, 0.61),
        pressed: Color::srgb(0.42, 0.52, 0.62),
        text: Color::srgb(0.43, 0.53, 0.63),
    };

    /// A theme in which every value differs from the default and from every
    /// other value, so a color in the wrong place fails a test.
    fn custom_theme() -> PauseMenuTheme {
        PauseMenuTheme {
            overlay: Color::srgba(0.9, 0.1, 0.1, 0.5),
            panel: Color::srgb(0.9, 0.9, 0.8),
            header: Color::srgb(0.1, 0.9, 0.1),
            text: Color::srgb(0.1, 0.1, 0.9),
            label: Color::srgb(0.9, 0.1, 0.9),
            button: PRIMARY,
            secondary_button: SECONDARY,
            corner_radius: 9.0,
            panel_width: Val::Px(520.0),
            panel_padding: UiRect::all(Val::Px(32.0)),
        }
    }

    /// World with what the two spawn systems need, and optionally a theme.
    fn menu_world(theme: Option<PauseMenuTheme>) -> World {
        let mut world = World::new();
        world.insert_resource(PauseMenuConfig::default());
        world.insert_resource(SfxConfig::default());
        if let Some(theme) = theme {
            world.insert_resource(theme);
        }
        world
    }

    fn open_pause_menu(world: &mut World) {
        world
            .run_system_once(spawn_pause_menu)
            .expect("spawn_pause_menu should run");
    }

    fn open_settings_menu(world: &mut World) {
        world
            .run_system_once(spawn_settings_menu)
            .expect("spawn_settings_menu should run");
    }

    const OUTLINE: ButtonOutline = ButtonOutline {
        width: 2.0,
        normal: Color::srgb(0.9, 0.5, 0.1),
        hovered: Color::srgb(0.9, 0.6, 0.2),
        pressed: Color::srgb(0.9, 0.7, 0.3),
    };

    fn outline_pause_buttons(world: &mut World) {
        world
            .run_system_once(outline_spawned_buttons::<PauseButton>)
            .expect("outline_spawned_buttons should run");
    }

    /// Border width and color of every pause-menu button, with whether it is
    /// the primary one. The color is `None` for the border every Bevy node
    /// has before anybody sets one.
    fn pause_button_borders(world: &mut World) -> Vec<(bool, UiRect, Option<Color>)> {
        let mut query = world.query::<(&PauseButton, &Node, &BorderColor)>();
        query
            .iter(world)
            .map(|(action, node, border)| {
                (
                    matches!(action, PauseButton::Resume),
                    node.border,
                    (*border != BorderColor::default()).then_some(border.top),
                )
            })
            .collect()
    }

    #[test]
    fn buttons_have_no_border_without_outlines() {
        for outlines in [None, Some(PauseMenuButtonOutlines::default())] {
            let mut world = menu_world(None);
            if let Some(outlines) = outlines {
                world.insert_resource(outlines);
            }
            open_pause_menu(&mut world);
            outline_pause_buttons(&mut world);

            let borders = pause_button_borders(&mut world);
            assert_eq!(borders.len(), 3);
            for (_, width, color) in borders {
                assert_eq!(width, UiRect::ZERO);
                assert_eq!(color, None);
            }
        }
    }

    #[test]
    fn a_secondary_outline_reaches_only_the_secondary_buttons() {
        let mut world = menu_world(None);
        world.insert_resource(PauseMenuButtonOutlines {
            secondary_button: Some(OUTLINE),
            ..default()
        });
        open_pause_menu(&mut world);
        outline_pause_buttons(&mut world);

        let borders = pause_button_borders(&mut world);
        assert_eq!(borders.iter().filter(|(primary, ..)| *primary).count(), 1);
        for (primary, width, color) in borders {
            if primary {
                assert_eq!(width, UiRect::ZERO);
                assert_eq!(color, None);
            } else {
                assert_eq!(width, UiRect::all(Val::Px(2.0)));
                assert_eq!(color, Some(OUTLINE.normal));
            }
        }
    }

    #[test]
    fn a_primary_outline_reaches_only_the_primary_button() {
        let mut world = menu_world(None);
        world.insert_resource(PauseMenuButtonOutlines {
            button: Some(OUTLINE),
            ..default()
        });
        open_pause_menu(&mut world);
        outline_pause_buttons(&mut world);

        for (primary, width, color) in pause_button_borders(&mut world) {
            assert_eq!(color.is_some(), primary);
            assert_eq!(width != UiRect::ZERO, primary);
        }
    }

    #[test]
    fn an_outline_does_not_change_the_size_or_the_fill_of_a_button() {
        let sizes = |world: &mut World| -> Vec<(Val, Val, Color)> {
            let mut query = world.query::<(&PauseButton, &Node, &BackgroundColor)>();
            query
                .iter(world)
                .map(|(_, node, bg)| (node.width, node.height, bg.0))
                .collect()
        };
        let mut plain = menu_world(None);
        open_pause_menu(&mut plain);
        let mut outlined = menu_world(None);
        outlined.insert_resource(PauseMenuButtonOutlines {
            button: Some(OUTLINE),
            secondary_button: Some(OUTLINE),
        });
        open_pause_menu(&mut outlined);
        outline_pause_buttons(&mut outlined);

        assert_eq!(sizes(&mut plain), sizes(&mut outlined));
    }

    #[test]
    fn an_outline_without_width_draws_nothing() {
        let mut world = menu_world(None);
        world.insert_resource(PauseMenuButtonOutlines {
            button: Some(ButtonOutline::solid(0.0, Color::WHITE)),
            secondary_button: Some(ButtonOutline::solid(-3.0, Color::WHITE)),
        });
        open_pause_menu(&mut world);
        outline_pause_buttons(&mut world);

        for (_, width, color) in pause_button_borders(&mut world) {
            assert_eq!(width, UiRect::ZERO);
            assert_eq!(color, None);
        }
    }

    #[test]
    fn the_settings_buttons_and_the_option_buttons_take_outlines_too() {
        let mut world = menu_world(None);
        let mut custom = crate::settings::CustomSettings::default();
        custom.register(crate::settings::SettingDef::toggle(
            "chamfer", "Chamfer", true,
        ));
        world.insert_resource(custom);
        world.insert_resource(PauseMenuButtonOutlines {
            button: Some(ButtonOutline::solid(3.0, Color::BLACK)),
            secondary_button: Some(OUTLINE),
        });
        open_settings_menu(&mut world);
        world
            .run_system_once(outline_spawned_buttons::<SettingsButton>)
            .unwrap();
        world
            .run_system_once(outline_spawned_buttons::<CustomSettingButton>)
            .unwrap();

        let mut settings = world.query::<(&SettingsButton, &Node, &BorderColor)>();
        let mut seen = 0;
        for (action, node, border) in settings.iter(&world) {
            seen += 1;
            if matches!(action, SettingsButton::Back) {
                assert_eq!(node.border, UiRect::all(Val::Px(3.0)));
                assert_eq!(border.top, Color::BLACK);
            } else {
                assert_eq!(node.border, UiRect::all(Val::Px(2.0)));
                assert_eq!(border.top, OUTLINE.normal);
            }
        }
        assert_eq!(seen, 9, "back and two arrows for each of four options");
        let mut options = world.query::<(&CustomSettingButton, &Node, &BorderColor)>();
        let options: Vec<_> = options.iter(&world).collect();
        assert_eq!(options.len(), 2);
        for (_, node, border) in options {
            assert_eq!(node.border, UiRect::all(Val::Px(2.0)));
            assert_eq!(border.top, OUTLINE.normal);
        }
    }

    #[test]
    fn an_outlined_button_takes_the_border_color_of_its_interaction_state() {
        let mut world = World::new();
        let spawn = |world: &mut World, state: Interaction| {
            world
                .spawn((
                    Button,
                    state,
                    ButtonOutlineColors(OUTLINE),
                    BorderColor::all(Color::NONE),
                ))
                .id()
        };
        let idle = spawn(&mut world, Interaction::None);
        let hovered = spawn(&mut world, Interaction::Hovered);
        let pressed = spawn(&mut world, Interaction::Pressed);

        world.run_system_once(update_button_outlines).unwrap();

        let color = |entity| world.get::<BorderColor>(entity).unwrap();
        assert_eq!(*color(idle), BorderColor::all(OUTLINE.normal));
        assert_eq!(*color(hovered), BorderColor::all(OUTLINE.hovered));
        assert_eq!(*color(pressed), BorderColor::all(OUTLINE.pressed));
    }

    #[test]
    fn the_plugin_keeps_outlines_the_game_inserted_first() {
        let outlines = PauseMenuButtonOutlines {
            button: Some(OUTLINE),
            secondary_button: None,
        };
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::state::app::StatesPlugin,
        ))
        .insert_resource(outlines)
        .add_plugins(PauseMenuPlugin);

        assert_eq!(*app.world().resource::<PauseMenuButtonOutlines>(), outlines);
    }

    /// Color of the only text entity whose content is `content`.
    fn text_font(world: &mut World, content: &str) -> Handle<Font> {
        let mut query = world.query::<(&Text, &TextFont)>();
        let found: Vec<Handle<Font>> = query
            .iter(world)
            .filter(|(text, _)| text.0 == content)
            .map(|(_, font)| font.font.clone())
            .collect();
        assert_eq!(found.len(), 1, "expected exactly one text {content:?}");
        found[0].clone()
    }

    const TITLES: [&str; 2] = ["PAUSED", "SETTINGS"];
    const BODY: [&str; 5] = ["Resume", "Settings", "Quit", "Field of View", "< Back"];

    /// Opens both menus in a world with these fonts. `menu_font` is
    /// [`PauseMenuConfig::font`]; `None` leaves the default handle.
    fn menus_with_fonts(menu_font: Option<Handle<Font>>, ui_fonts: Option<UiFonts>) -> World {
        let mut world = menu_world(None);
        if let Some(font) = menu_font {
            world.insert_resource(PauseMenuConfig {
                font,
                symbol_font: test_fonts::other(),
            });
        }
        if let Some(fonts) = ui_fonts {
            world.insert_resource(fonts);
        }
        open_pause_menu(&mut world);
        open_settings_menu(&mut world);
        world
    }

    fn assert_fonts(world: &mut World, title: Handle<Font>, body: Handle<Font>) {
        for text in TITLES {
            assert_eq!(text_font(world, text), title, "title {text}");
        }
        for text in BODY {
            assert_eq!(text_font(world, text), body, "body {text}");
        }
    }

    #[test]
    fn every_menu_text_takes_the_weight_of_its_font_file() {
        let mut world = menus_with_fonts(Some(test_fonts::other()), None);
        let mut query = world.query::<(&Text, Has<FontWeightFromFile>)>();
        let texts: Vec<_> = query.iter(&world).collect();
        assert!(texts.len() > TITLES.len() + BODY.len());
        for (text, marked) in texts {
            assert!(marked, "{:?} is not marked", text.0);
        }
    }

    #[test]
    fn without_ui_fonts_every_menu_text_uses_the_menu_font() {
        let mut world = menus_with_fonts(Some(test_fonts::other()), None);

        assert_fonts(&mut world, test_fonts::other(), test_fonts::other());
    }

    #[test]
    fn default_ui_fonts_change_nothing_in_the_menus() {
        let mut world = menus_with_fonts(Some(test_fonts::other()), Some(UiFonts::default()));

        assert_fonts(&mut world, test_fonts::other(), test_fonts::other());
    }

    #[test]
    fn ui_fonts_alone_set_the_title_and_the_text_of_the_menus() {
        let fonts = UiFonts::new(test_fonts::display(), test_fonts::text());
        let mut world = menus_with_fonts(None, Some(fonts));

        assert_fonts(&mut world, test_fonts::display(), test_fonts::text());
    }

    #[test]
    fn the_embedded_menu_font_gives_way_to_ui_fonts() {
        let embedded = test_fonts::other();
        let mut world = menu_world(None);
        world.insert_resource(PauseMenuConfig {
            font: embedded.clone(),
            symbol_font: Handle::default(),
        });
        world.insert_resource(EmbeddedMenuFont(embedded));
        world.insert_resource(UiFonts::new(test_fonts::display(), test_fonts::text()));

        open_pause_menu(&mut world);
        open_settings_menu(&mut world);

        assert_fonts(&mut world, test_fonts::display(), test_fonts::text());
    }

    #[test]
    fn a_menu_font_of_the_game_keeps_the_text_and_the_display_font_takes_the_titles() {
        let fonts = UiFonts::new(test_fonts::display(), test_fonts::text());
        let mut world = menus_with_fonts(Some(test_fonts::other()), Some(fonts));

        assert_fonts(&mut world, test_fonts::display(), test_fonts::other());
    }

    #[test]
    fn a_text_font_without_a_display_font_is_used_for_the_titles_too() {
        let fonts = UiFonts {
            text: test_fonts::text(),
            ..UiFonts::default()
        };
        let mut world = menus_with_fonts(None, Some(fonts));

        assert_fonts(&mut world, test_fonts::text(), test_fonts::text());
    }

    #[test]
    fn a_display_font_without_a_text_font_changes_only_the_titles() {
        let fonts = UiFonts {
            display: test_fonts::display(),
            ..UiFonts::default()
        };
        let mut world = menus_with_fonts(Some(test_fonts::other()), Some(fonts));

        assert_fonts(&mut world, test_fonts::display(), test_fonts::other());
    }

    #[test]
    fn ui_fonts_keep_the_size_and_color_of_the_titles_and_the_symbol_font() {
        let fonts = UiFonts::new(test_fonts::display(), test_fonts::text());
        let mut world = menus_with_fonts(Some(test_fonts::text()), Some(fonts));

        let mut query = world.query::<(&Text, &TextFont)>();
        let found: Vec<(String, f32, Handle<Font>)> = query
            .iter(&world)
            .map(|(text, font)| (text.0.clone(), font.font_size, font.font.clone()))
            .collect();
        let size = |content: &str| found.iter().find(|(text, ..)| text == content).unwrap().1;
        assert_eq!(size("PAUSED"), 52.0);
        assert_eq!(size("SETTINGS"), 42.0);
        assert_eq!(text_color(&mut world, "PAUSED"), Color::WHITE);
        // The arrows of the settings rows keep the symbol font.
        let symbols = found
            .iter()
            .filter(|(.., font)| *font == test_fonts::other())
            .count();
        assert!(symbols >= 8, "{symbols} texts use the symbol font");
        assert!(
            found
                .iter()
                .filter(|(.., font)| *font == test_fonts::other())
                .all(|(text, ..)| TITLES.iter().chain(BODY.iter()).all(|known| known != text))
        );
    }

    #[test]
    fn ui_fonts_removed_between_two_openings_give_the_menu_font_back() {
        let fonts = UiFonts::new(test_fonts::display(), test_fonts::text());
        let mut world = menu_world(None);
        world.insert_resource(PauseMenuConfig {
            font: test_fonts::other(),
            symbol_font: Handle::default(),
        });
        world.insert_resource(fonts);
        open_pause_menu(&mut world);
        assert_eq!(text_font(&mut world, "PAUSED"), test_fonts::display());

        world
            .run_system_once(despawn_pause_menu)
            .expect("despawn_pause_menu should run");
        world.remove_resource::<UiFonts>();
        open_pause_menu(&mut world);

        assert_eq!(text_font(&mut world, "PAUSED"), test_fonts::other());
    }

    fn text_color(world: &mut World, content: &str) -> Color {
        let mut query = world.query::<(&Text, &TextColor)>();
        let found: Vec<Color> = query
            .iter(world)
            .filter(|(text, _)| text.0 == content)
            .map(|(_, color)| color.0)
            .collect();
        assert_eq!(found.len(), 1, "expected exactly one text {content:?}");
        found[0]
    }

    /// Background color of the overlay root marked `R`, and the root entity.
    fn overlay<R: Component>(world: &mut World) -> (Entity, Color) {
        let mut query = world.query_filtered::<(Entity, &BackgroundColor), With<R>>();
        let (root, bg) = query
            .single(world)
            .expect("the menu should have exactly one overlay root");
        (root, bg.0)
    }

    /// Background color, node and parent of the menu's single panel.
    fn panel(world: &mut World) -> (Color, Node, Entity) {
        let mut query =
            world.query_filtered::<(&BackgroundColor, &Node, &ChildOf), With<PauseMenuPanel>>();
        let (bg, node, child_of) = query
            .single(world)
            .expect("the menu should have exactly one panel");
        (bg.0, node.clone(), child_of.parent())
    }

    /// Background color and corner radius of every pause-menu button that
    /// `select` accepts.
    fn pause_buttons(
        world: &mut World,
        select: fn(&PauseButton) -> bool,
    ) -> Vec<(Color, BorderRadius)> {
        let mut query = world.query::<(&PauseButton, &BackgroundColor, &Node)>();
        query
            .iter(world)
            .filter(|(action, _, _)| select(action))
            .map(|(_, bg, node)| (bg.0, node.border_radius))
            .collect()
    }

    /// Same as `pause_buttons` for the settings submenu.
    fn settings_buttons(
        world: &mut World,
        select: fn(&SettingsButton) -> bool,
    ) -> Vec<(Color, BorderRadius)> {
        let mut query = world.query::<(&SettingsButton, &BackgroundColor, &Node)>();
        query
            .iter(world)
            .filter(|(action, _, _)| select(action))
            .map(|(_, bg, node)| (bg.0, node.border_radius))
            .collect()
    }

    #[test]
    fn default_theme_equals_the_previous_constants() {
        let buttons = ButtonColors::default();
        assert_eq!(buttons.normal, Color::srgb(0.15, 0.15, 0.20));
        assert_eq!(buttons.hovered, Color::srgb(0.25, 0.25, 0.35));
        assert_eq!(buttons.pressed, Color::srgb(0.35, 0.35, 0.50));
        assert_eq!(buttons.text, Color::WHITE);

        let theme = PauseMenuTheme::default();
        assert_eq!(theme.overlay, Color::srgba(0.0, 0.0, 0.0, 0.78));
        assert_eq!(theme.panel, Color::NONE);
        assert_eq!(theme.header, Color::WHITE);
        assert_eq!(theme.text, Color::WHITE);
        assert_eq!(theme.label, Color::srgb(0.8, 0.8, 0.8));
        assert_eq!(theme.button, buttons);
        assert_eq!(theme.secondary_button, buttons);
        assert_eq!(theme.corner_radius, 0.0);
        assert_eq!(theme.panel_width, Val::Auto);
        assert_eq!(theme.panel_padding, UiRect::ZERO);
    }

    #[test]
    fn button_colors_pick_the_background_for_each_interaction() {
        assert_eq!(PRIMARY.background(Interaction::None), PRIMARY.normal);
        assert_eq!(PRIMARY.background(Interaction::Hovered), PRIMARY.hovered);
        assert_eq!(PRIMARY.background(Interaction::Pressed), PRIMARY.pressed);
    }

    #[test]
    fn pause_menu_without_a_theme_resource_keeps_the_previous_look() {
        let mut world = menu_world(None);

        open_pause_menu(&mut world);

        let (root, overlay_bg) = overlay::<PauseMenuRoot>(&mut world);
        assert_eq!(overlay_bg, Color::srgba(0.0, 0.0, 0.0, 0.78));

        // The panel exists but cannot be seen and does not change the layout.
        let (panel_bg, panel_node, panel_parent) = panel(&mut world);
        assert_eq!(panel_parent, root);
        assert_eq!(panel_bg, Color::NONE);
        assert_eq!(panel_node.width, Val::Auto);
        assert_eq!(panel_node.padding, UiRect::ZERO);
        assert_eq!(panel_node.border_radius, BorderRadius::ZERO);
        assert_eq!(panel_node.row_gap, Val::Px(14.0));
        assert_eq!(panel_node.flex_direction, FlexDirection::Column);
        assert_eq!(panel_node.align_items, AlignItems::Center);

        assert_eq!(text_color(&mut world, "PAUSED"), Color::WHITE);
        let buttons = pause_buttons(&mut world, |_| true);
        assert_eq!(buttons.len(), 3);
        for (bg, radius) in buttons {
            assert_eq!(bg, Color::srgb(0.15, 0.15, 0.20));
            assert_eq!(radius, BorderRadius::ZERO);
        }
        for label in ["Resume", "Settings", "Quit"] {
            assert_eq!(text_color(&mut world, label), Color::WHITE);
        }
    }

    #[test]
    fn custom_theme_styles_the_pause_menu() {
        let theme = custom_theme();
        let mut world = menu_world(Some(theme.clone()));

        open_pause_menu(&mut world);

        let (root, overlay_bg) = overlay::<PauseMenuRoot>(&mut world);
        assert_eq!(overlay_bg, theme.overlay);

        let (panel_bg, panel_node, panel_parent) = panel(&mut world);
        assert_eq!(panel_parent, root);
        assert_eq!(panel_bg, theme.panel);
        assert_eq!(panel_node.width, Val::Px(520.0));
        assert_eq!(panel_node.padding, UiRect::all(Val::Px(32.0)));
        assert_eq!(panel_node.border_radius, BorderRadius::all(Val::Px(9.0)));

        assert_eq!(text_color(&mut world, "PAUSED"), theme.header);

        let radius = BorderRadius::all(Val::Px(9.0));
        assert_eq!(
            pause_buttons(&mut world, |b| matches!(b, PauseButton::Resume)),
            vec![(PRIMARY.normal, radius)]
        );
        assert_eq!(
            pause_buttons(&mut world, |b| !matches!(b, PauseButton::Resume)),
            vec![(SECONDARY.normal, radius); 2]
        );
        assert_eq!(text_color(&mut world, "Resume"), PRIMARY.text);
        assert_eq!(text_color(&mut world, "Settings"), SECONDARY.text);
        assert_eq!(text_color(&mut world, "Quit"), SECONDARY.text);
    }

    #[test]
    fn pause_menu_buttons_are_children_of_the_panel() {
        let mut world = menu_world(None);

        open_pause_menu(&mut world);

        let mut panels = world.query_filtered::<Entity, With<PauseMenuPanel>>();
        let panel_entity = panels.single(&world).expect("one panel");
        let mut buttons = world.query_filtered::<&ChildOf, With<PauseButton>>();
        let parents: Vec<Entity> = buttons.iter(&world).map(|c| c.parent()).collect();
        assert_eq!(parents, vec![panel_entity; 3]);
    }

    /// The four built-in value texts of the settings rows: wrapping rule,
    /// the cell they are in and the node the cell is a child of.
    fn setting_values(world: &mut World) -> Vec<(LineBreak, Entity, Entity)> {
        let mut query = world.query_filtered::<(&TextLayout, &ChildOf), Or<(
            With<FovLabel>,
            With<VolumeLabel>,
            With<RenderDistLabel>,
            With<SensitivityLabel>,
        )>>();
        let cells: Vec<(LineBreak, Entity)> = query
            .iter(world)
            .map(|(layout, parent)| (layout.linebreak, parent.parent()))
            .collect();
        cells
            .into_iter()
            .map(|(linebreak, cell)| {
                let rows = world.get::<ChildOf>(cell).expect("a cell has a parent");
                (linebreak, cell, rows.parent())
            })
            .collect()
    }

    /// The hidden texts that reserve room in the value cell of `Marker`.
    fn sizers_beside<Marker: Component>(world: &mut World) -> Vec<String> {
        let mut value = world.query_filtered::<&ChildOf, With<Marker>>();
        let cell = value.single(world).expect("one value").parent();
        let mut sizers = world
            .query_filtered::<(&Text, &ChildOf, &Visibility, &TextLayout, &TextFont), With<SettingValueSizer>>();
        sizers
            .iter(world)
            .filter(|(_, parent, ..)| parent.parent() == cell)
            .map(|(text, _, visibility, layout, font)| {
                assert_eq!(*visibility, Visibility::Hidden);
                assert_eq!(layout.linebreak, LineBreak::NoWrap);
                assert_eq!(font.font_size, 22.0);
                text.0.clone()
            })
            .collect()
    }

    #[test]
    fn settings_values_never_wrap_and_share_one_column() {
        let mut world = menu_world(None);

        open_settings_menu(&mut world);

        let values = setting_values(&mut world);
        assert_eq!(values.len(), 4);
        let rows = values[0].2;
        for (linebreak, cell, parent) in &values {
            // A value wider than the column widens the column instead of
            // breaking onto a second line.
            assert_eq!(*linebreak, LineBreak::NoWrap);
            let cell = world.get::<Node>(*cell).expect("the cell has a node");
            assert_eq!(cell.width, Val::Auto);
            assert_eq!(cell.justify_self, JustifySelf::Center);
            // One grid holds every row, so the widest value sets the width
            // of the column for all of them and the arrows stay aligned.
            assert_eq!(*parent, rows);
        }
        let grid = world.get::<Node>(rows).expect("the rows have a node");
        assert_eq!(grid.display, Display::Grid);
        assert_eq!(
            grid.grid_template_columns,
            vec![
                GridTrack::minmax(
                    MinTrackSizingFunction::Px(200.0),
                    MaxTrackSizingFunction::MaxContent,
                ),
                GridTrack::auto(),
                GridTrack::minmax(
                    MinTrackSizingFunction::Px(80.0),
                    MaxTrackSizingFunction::MaxContent,
                ),
                GridTrack::auto(),
            ]
        );
        assert_eq!(grid.column_gap, Val::Px(12.0));
        assert_eq!(grid.row_gap, Val::Px(14.0));
        assert_eq!(grid.align_items, AlignItems::Center);
    }

    #[test]
    fn each_settings_row_reserves_room_for_its_widest_value() {
        let mut world = menu_world(None);

        open_settings_menu(&mut world);

        // The row keeps its width while the player changes the value.
        assert_eq!(sizers_beside::<FovLabel>(&mut world), ["120°"]);
        assert_eq!(sizers_beside::<VolumeLabel>(&mut world), ["100%"]);
        assert_eq!(sizers_beside::<RenderDistLabel>(&mut world), ["32 chunks"]);
        assert_eq!(sizers_beside::<SensitivityLabel>(&mut world), ["100%"]);
    }

    #[test]
    fn the_value_of_a_registered_setting_shares_the_column_of_the_built_in_ones() {
        let mut world = menu_world(None);
        let mut custom = crate::settings::CustomSettings::default();
        custom.register(crate::settings::SettingDef::toggle(
            "wide",
            "A wide value",
            false,
        ));
        world.insert_resource(custom);

        open_settings_menu(&mut world);

        let rows = setting_values(&mut world)[0].2;
        let mut query = world.query_filtered::<(&TextLayout, &ChildOf), With<CustomSettingLabel>>();
        let (layout, parent) = query.single(&world).expect("one registered value");
        assert_eq!(layout.linebreak, LineBreak::NoWrap);
        let cell = parent.parent();
        assert_eq!(world.get::<ChildOf>(cell).expect("a parent").parent(), rows);
        assert_eq!(
            sizers_beside::<CustomSettingLabel>(&mut world),
            ["On", "Off"]
        );
    }

    #[test]
    fn settings_labels_never_wrap_and_widen_their_column() {
        let mut world = menu_world(None);
        let mut custom = crate::settings::CustomSettings::default();
        custom.register(crate::settings::SettingDef::toggle(
            "long",
            "A registered setting with a rather long name",
            false,
        ));
        world.insert_resource(custom);

        open_settings_menu(&mut world);

        let rows = setting_values(&mut world)[0].2;
        let mut query = world.query::<(&Text, &TextLayout, &Node, &ChildOf)>();
        for label in [
            "Field of View",
            "SFX Volume",
            "Render Distance",
            "Sensitivity",
            "A registered setting with a rather long name",
        ] {
            let (_, layout, node, parent) = query
                .iter(&world)
                .find(|(text, ..)| text.0 == label)
                .unwrap_or_else(|| panic!("label {label} is spawned"));
            // A label wider than the column widens the column instead of
            // breaking onto a second line.
            assert_eq!(layout.linebreak, LineBreak::NoWrap, "{label}");
            assert_eq!(node.width, Val::Auto, "{label}");
            assert_eq!(parent.parent(), rows, "{label}");
        }
    }

    #[test]
    fn settings_menu_without_a_theme_resource_keeps_the_previous_look() {
        let mut world = menu_world(None);

        open_settings_menu(&mut world);

        let (root, overlay_bg) = overlay::<SettingsMenuRoot>(&mut world);
        assert_eq!(overlay_bg, Color::srgba(0.0, 0.0, 0.0, 0.78));
        let (panel_bg, panel_node, panel_parent) = panel(&mut world);
        assert_eq!(panel_parent, root);
        assert_eq!(panel_bg, Color::NONE);
        assert_eq!(panel_node.width, Val::Auto);
        assert_eq!(panel_node.padding, UiRect::ZERO);

        assert_eq!(text_color(&mut world, "SETTINGS"), Color::WHITE);
        assert_eq!(
            text_color(&mut world, "Field of View"),
            Color::srgb(0.8, 0.8, 0.8)
        );
        let mut values = world.query_filtered::<&TextColor, With<FovLabel>>();
        assert_eq!(
            values.single(&world).expect("one FOV value").0,
            Color::WHITE
        );
        let buttons = settings_buttons(&mut world, |_| true);
        assert_eq!(buttons.len(), 9);
        for (bg, radius) in buttons {
            assert_eq!(bg, Color::srgb(0.15, 0.15, 0.20));
            assert_eq!(radius, BorderRadius::ZERO);
        }
        assert_eq!(text_color(&mut world, "< Back"), Color::WHITE);
    }

    #[test]
    fn custom_theme_styles_the_settings_menu() {
        let theme = custom_theme();
        let mut world = menu_world(Some(theme.clone()));

        open_settings_menu(&mut world);

        let (root, overlay_bg) = overlay::<SettingsMenuRoot>(&mut world);
        assert_eq!(overlay_bg, theme.overlay);

        let (panel_bg, panel_node, panel_parent) = panel(&mut world);
        assert_eq!(panel_parent, root);
        assert_eq!(panel_bg, theme.panel);
        assert_eq!(panel_node.width, Val::Px(520.0));
        assert_eq!(panel_node.padding, UiRect::all(Val::Px(32.0)));
        assert_eq!(panel_node.border_radius, BorderRadius::all(Val::Px(9.0)));

        assert_eq!(text_color(&mut world, "SETTINGS"), theme.header);
        for label in [
            "Field of View",
            "SFX Volume",
            "Render Distance",
            "Sensitivity",
        ] {
            assert_eq!(text_color(&mut world, label), theme.label);
        }
        let mut values = world.query_filtered::<&TextColor, With<FovLabel>>();
        assert_eq!(values.single(&world).expect("one FOV value").0, theme.text);

        let radius = BorderRadius::all(Val::Px(9.0));
        assert_eq!(
            settings_buttons(&mut world, |b| matches!(b, SettingsButton::Back)),
            vec![(PRIMARY.normal, radius)]
        );
        assert_eq!(
            settings_buttons(&mut world, |b| !matches!(b, SettingsButton::Back)),
            vec![(SECONDARY.normal, radius); 8]
        );
        assert_eq!(text_color(&mut world, "< Back"), PRIMARY.text);
    }

    /// World with what both button handlers need, and optionally a theme.
    fn handler_world(theme: Option<PauseMenuTheme>) -> World {
        let mut world = World::new();
        world.insert_resource(SfxConfig::default());
        world.init_resource::<NextState<PauseMenuState>>();
        world.init_resource::<NextState<PauseState>>();
        world.init_resource::<Messages<SaveSettingsRequest>>();
        world.init_resource::<Messages<SfxRequest>>();
        world.init_resource::<Messages<AppExit>>();
        if let Some(theme) = theme {
            world.insert_resource(theme);
        }
        world
    }

    /// Spawns a button in the given interaction state with a background no
    /// theme uses, so the handler must be what sets the asserted color.
    fn spawn_button<A: Component>(world: &mut World, action: A, state: Interaction) -> Entity {
        world
            .spawn((Button, state, BackgroundColor(Color::NONE), action))
            .id()
    }

    fn background(world: &World, entity: Entity) -> Color {
        world
            .get::<BackgroundColor>(entity)
            .expect("button should exist")
            .0
    }

    #[test]
    fn pause_buttons_take_theme_colors_per_interaction_state() {
        let mut world = handler_world(Some(custom_theme()));
        let primary_idle = spawn_button(&mut world, PauseButton::Resume, Interaction::None);
        let primary_hovered = spawn_button(&mut world, PauseButton::Resume, Interaction::Hovered);
        let primary_pressed = spawn_button(&mut world, PauseButton::Resume, Interaction::Pressed);
        let secondary_idle = spawn_button(&mut world, PauseButton::Settings, Interaction::None);
        let secondary_hovered = spawn_button(&mut world, PauseButton::Quit, Interaction::Hovered);
        let secondary_pressed =
            spawn_button(&mut world, PauseButton::Settings, Interaction::Pressed);

        world
            .run_system_once(handle_pause_buttons)
            .expect("handle_pause_buttons should run");

        assert_eq!(background(&world, primary_idle), PRIMARY.normal);
        assert_eq!(background(&world, primary_hovered), PRIMARY.hovered);
        assert_eq!(background(&world, primary_pressed), PRIMARY.pressed);
        assert_eq!(background(&world, secondary_idle), SECONDARY.normal);
        assert_eq!(background(&world, secondary_hovered), SECONDARY.hovered);
        assert_eq!(background(&world, secondary_pressed), SECONDARY.pressed);
    }

    #[test]
    fn settings_buttons_take_theme_colors_per_interaction_state() {
        let mut world = handler_world(Some(custom_theme()));
        let primary_idle = spawn_button(&mut world, SettingsButton::Back, Interaction::None);
        let primary_hovered = spawn_button(&mut world, SettingsButton::Back, Interaction::Hovered);
        let primary_pressed = spawn_button(&mut world, SettingsButton::Back, Interaction::Pressed);
        let secondary_idle = spawn_button(&mut world, SettingsButton::FovInc, Interaction::None);
        let secondary_hovered =
            spawn_button(&mut world, SettingsButton::VolumeDec, Interaction::Hovered);
        let secondary_pressed =
            spawn_button(&mut world, SettingsButton::FovDec, Interaction::Pressed);

        press(&mut world);

        assert_eq!(background(&world, primary_idle), PRIMARY.normal);
        assert_eq!(background(&world, primary_hovered), PRIMARY.hovered);
        assert_eq!(background(&world, primary_pressed), PRIMARY.pressed);
        assert_eq!(background(&world, secondary_idle), SECONDARY.normal);
        assert_eq!(background(&world, secondary_hovered), SECONDARY.hovered);
        assert_eq!(background(&world, secondary_pressed), SECONDARY.pressed);
    }

    #[test]
    fn buttons_without_a_theme_resource_use_the_previous_colors() {
        let mut world = handler_world(None);
        let pause_idle = spawn_button(&mut world, PauseButton::Settings, Interaction::None);
        let pause_hovered = spawn_button(&mut world, PauseButton::Resume, Interaction::Hovered);
        let pause_pressed = spawn_button(&mut world, PauseButton::Settings, Interaction::Pressed);
        let settings_idle = spawn_button(&mut world, SettingsButton::Back, Interaction::None);
        let settings_hovered =
            spawn_button(&mut world, SettingsButton::FovInc, Interaction::Hovered);
        let settings_pressed =
            spawn_button(&mut world, SettingsButton::FovDec, Interaction::Pressed);

        world
            .run_system_once(handle_pause_buttons)
            .expect("handle_pause_buttons should run");
        press(&mut world);

        for idle in [pause_idle, settings_idle] {
            assert_eq!(background(&world, idle), Color::srgb(0.15, 0.15, 0.20));
        }
        for hovered in [pause_hovered, settings_hovered] {
            assert_eq!(background(&world, hovered), Color::srgb(0.25, 0.25, 0.35));
        }
        for pressed in [pause_pressed, settings_pressed] {
            assert_eq!(background(&world, pressed), Color::srgb(0.35, 0.35, 0.50));
        }
    }

    // ─── Automation ids ───────────────────────────────────────────────────

    /// Every `AutomationId` in the world, with whether its entity is a button.
    fn automation_ids(world: &mut World) -> Vec<(String, Entity, bool)> {
        let mut query = world.query::<(Entity, &AutomationId, Has<Button>)>();
        query
            .iter(world)
            .map(|(entity, id, button)| (id.as_str().to_string(), entity, button))
            .collect()
    }

    /// The single entity tagged `id`, and whether it is a button.
    fn tagged(ids: &[(String, Entity, bool)], id: &str) -> (Entity, bool) {
        let found: Vec<_> = ids.iter().filter(|(name, ..)| name == id).collect();
        assert_eq!(found.len(), 1, "{id} must be on exactly one entity");
        (found[0].1, found[0].2)
    }

    #[test]
    fn the_pause_menu_names_its_overlay_and_buttons() {
        let mut world = menu_world(None);
        open_pause_menu(&mut world);
        let ids = automation_ids(&mut world);

        let (overlay, _) = tagged(&ids, "pause.menu");
        assert!(world.get::<PauseMenuRoot>(overlay).is_some());
        for (id, expected) in [
            ("pause.resume", "Resume"),
            ("pause.settings", "Settings"),
            ("pause.quit", "Quit"),
        ] {
            let (entity, is_button) = tagged(&ids, id);
            assert!(is_button, "{id} must be on the button");
            let label = world.get::<Children>(entity).unwrap()[0];
            assert_eq!(world.get::<Text>(label).unwrap().0, expected);
        }
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn the_settings_menu_names_every_arrow_and_value() {
        let mut world = world_with_custom_options();
        let ids = automation_ids(&mut world);

        let (overlay, _) = tagged(&ids, "settings.menu");
        assert!(world.get::<SettingsMenuRoot>(overlay).is_some());
        assert!(tagged(&ids, "settings.back").1);
        let rows = [
            ("settings.fov", "90°"),
            ("settings.sfx_volume", "100%"),
            ("settings.render_distance", "10 chunks"),
            ("settings.sensitivity", "100%"),
            ("settings.custom.chamfer", "On"),
            ("settings.custom.scale", "1.00"),
        ];
        for (row, value) in rows {
            for arrow in ["decrease", "increase"] {
                let id = format!("{row}.{arrow}");
                assert!(tagged(&ids, &id).1, "{id} must be on the button");
            }
            let id = format!("{row}.value");
            let (entity, is_button) = tagged(&ids, &id);
            assert!(!is_button);
            let text = &world.get::<Text>(entity).expect("a value text").0;
            assert!(world.get::<SettingValueSizer>(entity).is_none());
            assert_eq!(text, value, "{id}");
        }
        assert_eq!(ids.len(), 2 + rows.len() * 3);
    }

    #[test]
    fn the_arrow_ids_press_the_matching_setting() {
        let mut world = world_with_custom_options();
        let ids = automation_ids(&mut world);
        let (decrease, _) = tagged(&ids, "settings.fov.decrease");
        let (increase, _) = tagged(&ids, "settings.fov.increase");
        assert!(matches!(
            world.get::<SettingsButton>(decrease),
            Some(SettingsButton::FovDec)
        ));
        assert!(matches!(
            world.get::<SettingsButton>(increase),
            Some(SettingsButton::FovInc)
        ));
        let (custom, _) = tagged(&ids, "settings.custom.scale.increase");
        let button = world.get::<CustomSettingButton>(custom).unwrap();
        assert_eq!(button.key, "scale");
        assert!(button.increase);
    }
}

#[cfg(all(test, feature = "items"))]
mod gameplay_input_tests {
    use super::*;
    use crate::chunk::Chunk;
    use crate::interaction::{
        MiningConfig, MiningInputPlugin, MiningPlugin, PlacementInputPlugin, PlacementPlugin,
    };
    use crate::items::{DefaultItem, HotbarPlugin, HotbarState};
    use crate::voxel::DefaultVoxel as V;
    use crate::world::{ChunkModified, GameplayInputSystems};
    use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
    use bevy::state::app::StatesPlugin;

    /// Headless app with the three input adapters, a wall of dirt at `z = 4`
    /// in front of a camera looking down -Z, and dirt to place in hotbar
    /// slot 3. With `pause_menu`, the
    /// pause state and the gameplay input wiring of [`PauseMenuPlugin`].
    fn adapters_app(pause_menu: bool) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .init_resource::<Time>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<MouseWheel>()
            .add_message::<ChunkModified>()
            .insert_resource(ChunkManager::new(32.0, 48.0))
            .add_plugins((MiningPlugin, PlacementPlugin, HotbarPlugin))
            .add_plugins(MiningInputPlugin::<V, DefaultItem>::new())
            .add_plugins(PlacementInputPlugin::<V, DefaultItem>::new())
            .insert_resource(MiningConfig {
                break_time: 1.0,
                ..Default::default()
            })
            .insert_resource({
                let mut items = crate::content::ItemRegistry::<DefaultItem>::default();
                items
                    .register(
                        crate::content::ItemDefinition::new("dirt", DefaultItem::Dirt)
                            .places(V::Dirt),
                    )
                    .unwrap();
                items
            });
        // Dirt to place in slot 3, the one the tests select with Digit4.
        let mut container = crate::items::PlayerInventory::<DefaultItem>::new();
        container
            .set_hotbar_slot(
                3,
                Some(crate::items::inventory::InventorySlot {
                    item: DefaultItem::Dirt,
                    count: 64,
                }),
            )
            .unwrap();
        app.world_mut().spawn(container);
        if pause_menu {
            app.add_plugins(PausePlugin);
            app.add_sub_state::<PauseMenuState>();
        }
        let mut chunk = Chunk::<V>::new();
        for x in 0..16 {
            for y in 0..16 {
                chunk.set(x, y, 4, V::Dirt);
            }
        }
        let entity = app.world_mut().spawn(chunk).id();
        app.world_mut()
            .resource_mut::<ChunkManager>()
            .register(IVec3::ZERO, entity);
        app.world_mut().spawn((
            Camera3d::default(),
            crate::world::InteractionCamera,
            GlobalTransform::from_translation(Vec3::new(8.5, 8.5, 9.0)),
        ));
        app.update();
        (app, entity)
    }

    /// Runs one frame of 500 ms (a dirt voxel breaks in 500 ms), then clears
    /// the just-pressed state, as Bevy's input systems do.
    fn frame(app: &mut App) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(500));
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
    }

    fn set_state(app: &mut App, state: PauseState) {
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(state);
        frame(app);
    }

    fn solid(app: &App, entity: Entity) -> usize {
        let chunk = app.world().get::<Chunk<V>>(entity).unwrap();
        let mut n = 0;
        for x in 0..16 {
            for y in 0..16 {
                for z in 0..16 {
                    if chunk.get(x, y, z) != V::Air {
                        n += 1;
                    }
                }
            }
        }
        n
    }

    fn selected(app: &App) -> usize {
        app.world().resource::<HotbarState>().selected()
    }

    fn tap_key(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        frame(app);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(key);
    }

    fn tap_button(app: &mut App, button: MouseButton) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(button);
        frame(app);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(button);
    }

    fn scroll(app: &mut App) {
        app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: -1.0,
            window: Entity::PLACEHOLDER,
        });
        frame(app);
    }

    fn hold_left(app: &mut App, frames: usize) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        for _ in 0..frames {
            frame(app);
        }
    }

    fn release_left(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        frame(app);
    }

    #[test]
    fn menu_open_ignores_keys_wheel_and_placement_until_playing_again() {
        for menu in [PauseMenuState::Main, PauseMenuState::Settings] {
            let (mut app, chunk) = adapters_app(true);
            let before = solid(&app, chunk);
            set_state(&mut app, PauseState::Paused);
            app.world_mut()
                .resource_mut::<NextState<PauseMenuState>>()
                .set(menu);
            frame(&mut app);

            tap_button(&mut app, MouseButton::Right);
            scroll(&mut app);
            tap_key(&mut app, KeyCode::Digit4);
            hold_left(&mut app, 4);
            release_left(&mut app);
            assert_eq!(solid(&app, chunk), before, "{menu:?}: no voxel changes");
            assert_eq!(selected(&app), 0, "{menu:?}: hotbar unchanged");

            set_state(&mut app, PauseState::Playing);
            tap_key(&mut app, KeyCode::Digit4);
            assert_eq!(selected(&app), 3, "{menu:?}: keys work again");
            tap_button(&mut app, MouseButton::Right);
            assert_eq!(
                solid(&app, chunk),
                before + 1,
                "{menu:?}: placement works again"
            );
        }
    }

    #[test]
    fn button_held_through_resume_breaks_nothing_until_pressed_again() {
        let (mut app, chunk) = adapters_app(true);
        let before = solid(&app, chunk);
        set_state(&mut app, PauseState::Paused);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        frame(&mut app);

        set_state(&mut app, PauseState::Playing);
        for _ in 0..4 {
            frame(&mut app);
        }
        assert_eq!(
            solid(&app, chunk),
            before,
            "the held press is not gameplay input"
        );

        release_left(&mut app);
        hold_left(&mut app, 4);
        assert!(solid(&app, chunk) < before, "a new press mines");
    }

    #[test]
    fn a_game_condition_on_the_set_stops_the_adapters() {
        let (mut app, _) = adapters_app(false);
        app.configure_sets(Update, GameplayInputSystems.run_if(|| false));
        tap_key(&mut app, KeyCode::Digit4);
        assert_eq!(selected(&app), 0);
    }

    /// Runs one frame of 100 ms: a fifth of the time a dirt voxel needs.
    fn short_frame(app: &mut App) {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(100));
        app.update();
    }

    fn mining_progress(app: &App) -> (bool, f32) {
        let state = app.world().resource::<crate::interaction::MiningState>();
        (state.target.is_some(), state.progress)
    }

    #[derive(Resource)]
    struct InputOpen(bool);

    #[test]
    fn half_done_mining_is_discarded_while_the_set_does_not_run() {
        let (mut app, chunk) = adapters_app(false);
        app.insert_resource(InputOpen(true));
        app.configure_sets(
            Update,
            GameplayInputSystems.run_if(|open: Res<InputOpen>| open.0),
        );
        let before = solid(&app, chunk);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        short_frame(&mut app);
        short_frame(&mut app);
        let (mining, progress) = mining_progress(&app);
        assert!(mining && progress > 0.0, "the held button mines");

        app.insert_resource(InputOpen(false));
        short_frame(&mut app);
        assert_eq!(mining_progress(&app), (false, 0.0), "progress discarded");
        assert_eq!(solid(&app, chunk), before);

        // Still held at the same voxel: mining starts again from zero.
        app.insert_resource(InputOpen(true));
        short_frame(&mut app);
        let (mining, progress) = mining_progress(&app);
        assert!(mining);
        assert!(progress <= 0.25, "restarted from zero, got {progress}");
        assert_eq!(solid(&app, chunk), before);
    }

    #[test]
    fn half_done_mining_is_discarded_when_the_menu_opens() {
        let (mut app, _) = adapters_app(true);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        short_frame(&mut app);
        short_frame(&mut app);
        assert!(mining_progress(&app).1 > 0.0);

        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(PauseState::Paused);
        short_frame(&mut app);
        short_frame(&mut app);
        assert_eq!(mining_progress(&app), (false, 0.0));
    }

    #[test]
    fn without_the_pause_menu_the_adapters_run() {
        let (mut app, chunk) = adapters_app(false);
        let before = solid(&app, chunk);
        tap_key(&mut app, KeyCode::Digit4);
        assert_eq!(selected(&app), 3);
        tap_button(&mut app, MouseButton::Right);
        assert_eq!(solid(&app, chunk), before + 1);
        // Mine the placed voxel and more.
        hold_left(&mut app, 4);
        assert!(solid(&app, chunk) <= before);
    }
}
