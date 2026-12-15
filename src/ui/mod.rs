//! HUD overlay plugins for voxel game user interfaces.
//!
//! This module provides four legacy overlay plugins plus the explicit,
//! author-defined [`VoxelHudPlugin`]. Each plugin is self-contained and can be
//! added independently; [`UiPlugin`] remains an umbrella for only the four
//! existing overlays and does not add [`VoxelHudPlugin`].
//!
//! # Available plugins
//!
//! | Plugin | What it provides |
//! |--------|-----------------|
//! | [`CrosshairPlugin`] | Center-screen crosshair: four `Node` quads by default, other shapes through [`CrosshairStyles`] |
//! | [`LoadingScreenPlugin`] | Full-screen overlay with progress bar while the world loads |
//! | `HotbarUiPlugin` *(feature `items`)* | Bottom-center row of inventory slots |
#![cfg_attr(
    feature = "items",
    doc = "| [`PickupNotificationPlugin`] | Timed pop-up text on item pickup, top-right by default |"
)]
#![cfg_attr(
    not(feature = "items"),
    doc = "| `PickupNotificationPlugin` *(feature `items`)* | Timed pop-up text on item pickup, top-right by default |"
)]
//! | [`VoxelHudPlugin`] | Retained, game-neutral text, bar, icon, and segment elements |
//!
//! # Choosing between [`UiPlugin`] and individual plugins
//!
//! Use [`UiPlugin`] for the crosshair, the loading screen and, with the
//! `items` feature, the hotbar, with zero configuration. It adds no plugin
//! that is generic over an item type: add
//! `PickupNotificationPlugin::<YourItem>` yourself for pickup notifications.
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use voxel_framework::ui::UiPlugin;
//!
//! App::new().add_plugins(UiPlugin);
//! ```
//!
//! Use individual plugins when you want to omit specific HUD elements, or need to insert
//! configuration resources before the plugin initializes them:
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use voxel_framework::ui::{CrosshairPlugin, CrosshairConfig};
//!
//! App::new()
//!     .insert_resource(CrosshairConfig {
//!         color: [1.0, 0.3, 0.3, 1.0],
//!         size: 14.0,
//!         ..Default::default()
//!     })
//!     .add_plugins(CrosshairPlugin);
//!
//! // With the default `items` feature enabled, you can also add `HotbarUiPlugin`.
//! ```
//!
//! # Pause menu
//!
//! The optional [`PauseMenuPlugin`] lives in the
//! `pause_menu` submodule and is re-exported from this module. It is **not**
//! included in [`UiPlugin`] because it manages its own [`PauseMenuState`],
//! which must be coordinated with your game's state machine. It works together
//! with [`PlayerPlugin`](crate::player::PlayerPlugin), which pauses with it and
//! supplies first-click cursor capture and focus-loss release.
//!
//! # Colors
//!
//! The pause menu and the loading screen take their colors from two optional
//! resources, [`PauseMenuTheme`] and [`LoadingScreenTheme`]. Both default to
//! the framework's built-in look.
//!
//! # Fonts
//!
//! The loading screen, the retained HUD, the hotbar content and the pickup
//! notifications take their fonts from the optional [`UiFonts`] resource. Its
//! default selects the engine default font, and a change at runtime is applied
//! to the text already on screen.

use bevy::prelude::*;

use crate::automation::AutomationId;
#[cfg(feature = "items")]
use crate::items::inventory::ItemPickedUp;
#[cfg(feature = "items")]
use crate::items::inventory::ItemType;
use crate::world::loading::{LoadingProgress, WorldLoadingState};

/// Author-defined, game-neutral HUD data model and stores.
pub mod hud;
pub use hud::{
    HudAnchor, HudBar, HudBindingKind, HudConditionalStyle, HudDefinitionError, HudDiagnostic,
    HudDiagnosticKind, HudElementDefinition, HudElementId, HudElementSnapshot, HudIcon,
    HudIconSource, HudPlacement, HudPresentation, HudRegistry, HudRegistryError, HudScalar,
    HudScalarField, HudSegments, HudStackDirection, HudStyleCondition, HudStyleOverride,
    HudSystemSet, HudText, HudTheme, HudValue, HudValueChanged, HudValueError, HudValueId,
    HudValueKind, HudValueSet, HudValueSnapshot, MAX_HUD_SEGMENTS, VoxelHudPlugin,
    remove_hud_value, set_hud_value,
};

// ─── Visor mode ───────────────────────────────────────────────────────────────

pub(crate) mod visor;
pub(crate) mod visor_smoothing;
pub use visor::{HudMode, RegisterVisorSettingExt, VisorHudConfig, VisorHudParam, VisorHudZone};

// ─── Fonts ────────────────────────────────────────────────────────────────────

mod fonts;
pub use fonts::UiFonts;

pub(crate) mod text_shadow;
use fonts::{FontWeightFromFile, UiFontRole, register_ui_fonts};
pub use text_shadow::{ShadowedText, UiTextShadow};

// ─── Crosshair ────────────────────────────────────────────────────────────────

mod crosshair;
#[cfg(test)]
use crosshair::CrosshairNode;
pub use crosshair::{
    CrosshairConfig, CrosshairPlugin, CrosshairReach, CrosshairShape, CrosshairStyle,
    CrosshairStyles, CrosshairSystems, CrosshairTarget, CrosshairTargetPlugin,
    crosshair_target_system,
};

// ─── Loading Screen ───────────────────────────────────────────────────────────

/// Visual configuration for the [`LoadingScreenPlugin`] overlay.
///
/// Insert this resource before adding [`LoadingScreenPlugin`] to override
/// defaults. Values are read once on `Startup` when the overlay is spawned.
/// The colors of the progress bar are in [`LoadingScreenTheme`], and the font
/// of the title is [`UiFonts::display`].
///
/// # Default values
///
/// | Field              | Default                                   |
/// |--------------------|-------------------------------------------|
/// | `background_color` | `[0.05, 0.05, 0.05, 0.95]` (near-black)  |
/// | `text_color`       | `[1, 1, 1, 1]` (white)                    |
/// | `title`            | `"Loading..."`                             |
/// | `show_progress_bar`| `true`                                    |
#[derive(Resource, Debug, Clone)]
pub struct LoadingScreenConfig {
    /// RGBA background color of the full-screen overlay, in sRGB with straight
    /// alpha like every `[f32; 4]` color of the UI configuration. The
    /// default near-black with high alpha (`0.95`) fully obscures the 3D scene
    /// while the world loads.
    pub background_color: [f32; 4],
    /// RGBA color of the loading title text, in sRGB with straight alpha.
    pub text_color: [f32; 4],
    /// Text displayed in the center of the overlay. Updated dynamically with
    /// `"Loading… X/Y chunks"` as [`LoadingProgress`] messages arrive.
    pub title: String,
    /// When `true`, a 400×20 px progress bar is rendered below the title text.
    /// The bar fill advances from 0 % to 100 % as [`LoadingProgress::progress`]
    /// increases from `0.0` to `1.0`.
    pub show_progress_bar: bool,
}

impl Default for LoadingScreenConfig {
    fn default() -> Self {
        Self {
            background_color: [0.05, 0.05, 0.05, 0.95],
            text_color: [1.0, 1.0, 1.0, 1.0],
            title: "Loading...".to_string(),
            show_progress_bar: true,
        }
    }
}

/// Colors of the progress bar drawn by [`LoadingScreenPlugin`].
///
/// Insert this resource to recolor the bar; the plugin initializes it with
/// [`Default`] when the game has not inserted one, and never replaces one
/// that is already there. The default is the green bar on a dark grey track
/// that the loading screen has always drawn. The overlay background and the
/// text color stay in [`LoadingScreenConfig`]; the bar is only drawn when
/// [`LoadingScreenConfig::show_progress_bar`] is `true`.
///
/// Values are read once on `Startup`, when the overlay is spawned.
///
/// | Field            | Default                            |
/// |------------------|------------------------------------|
/// | `bar_color`      | `Color::srgba(0.2, 0.7, 0.3, 1.0)` |
/// | `bar_background` | `Color::srgba(0.2, 0.2, 0.2, 1.0)` |
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .insert_resource(LoadingScreenTheme {
///         bar_color: Color::srgb(0.2, 0.2, 0.2),
///         bar_background: Color::srgb(0.8, 0.8, 0.78),
///     })
///     .add_plugins(LoadingScreenPlugin)
///     .run();
/// ```
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct LoadingScreenTheme {
    /// Color of the part of the bar that fills as the world loads.
    pub bar_color: Color,
    /// Color of the bar's track, visible where the bar is not filled yet.
    pub bar_background: Color,
}

impl Default for LoadingScreenTheme {
    fn default() -> Self {
        Self {
            bar_color: Color::srgba(0.2, 0.7, 0.3, 1.0),
            bar_background: Color::srgba(0.2, 0.2, 0.2, 1.0),
        }
    }
}

/// Marker for the loading overlay root.
/// Lines and bar size of the loading screen.
///
/// [`LoadingScreenPlugin`] initializes it with the layout the screen always
/// had: one line of text and a bar of 400 by 20 pixels. It is read when the
/// overlay is spawned, except `status_format`, which is read on every
/// progress update.
///
/// With a `heading`, the screen has two lines: the heading, which never
/// changes, in the display font, and under it the progress line in the text
/// font. Without one, the single line starts as
/// [`LoadingScreenConfig::title`] and becomes the progress line, as before.
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .insert_resource(LoadingScreenLayout {
///         heading: Some("Ceres Belt".to_string()),
///         status_format: "Charting the field... {percent}%".to_string(),
///         status_font_size: 16.0,
///         bar_width: Val::Percent(30.0),
///         bar_height: Val::Px(2.0),
///         ..default()
///     })
///     .add_plugins(LoadingScreenPlugin);
/// ```
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct LoadingScreenLayout {
    /// A line that stays above the progress line. **Default: `None`.**
    pub heading: Option<String>,
    /// Font size of the heading. **Default: `32.0`.**
    pub heading_font_size: f32,
    /// Font size of the progress line. **Default: `32.0`.**
    pub status_font_size: f32,
    /// Text of the progress line. `{loaded}` and `{total}` are replaced by
    /// the chunk counts and `{percent}` by the progress from 0 to 100,
    /// without decimals. **Default: `"Loading... {loaded}/{total} chunks"`.**
    pub status_format: String,
    /// Width of the progress bar. **Default: `Val::Px(400.0)`.**
    pub bar_width: Val,
    /// Height of the progress bar. **Default: `Val::Px(20.0)`.**
    pub bar_height: Val,
    /// Space between the text and the bar. **Default: `Val::Px(20.0)`.**
    pub bar_margin_top: Val,
}

impl Default for LoadingScreenLayout {
    fn default() -> Self {
        Self {
            heading: None,
            heading_font_size: 32.0,
            status_font_size: 32.0,
            status_format: "Loading... {loaded}/{total} chunks".to_string(),
            bar_width: Val::Px(400.0),
            bar_height: Val::Px(20.0),
            bar_margin_top: Val::Px(20.0),
        }
    }
}

impl LoadingScreenLayout {
    /// The progress line for a progress update.
    pub fn status_text(&self, progress: &LoadingProgress) -> String {
        let percent = (progress.progress * 100.0).clamp(0.0, 100.0).round() as u32;
        self.status_format
            .replace("{loaded}", &progress.loaded.to_string())
            .replace("{total}", &progress.total.to_string())
            .replace("{percent}", &percent.to_string())
    }
}

#[derive(Component)]
struct LoadingOverlay;

/// The permanent line of [`LoadingScreenLayout::heading`].
#[derive(Component)]
struct LoadingHeading;

/// Marker for the loading text entity.
#[derive(Component)]
struct LoadingText;

/// Marker for the progress bar track (the background behind the fill).
#[derive(Component)]
struct LoadingProgressBarTrack;

/// Marker for the progress bar fill entity.
#[derive(Component)]
struct LoadingProgressBar;

fn spawn_loading_overlay(
    mut commands: Commands,
    config: Res<LoadingScreenConfig>,
    theme: Option<Res<LoadingScreenTheme>>,
    layout: Option<Res<LoadingScreenLayout>>,
    fonts: Option<Res<UiFonts>>,
) {
    // Absent when the system runs without `LoadingScreenPlugin`.
    let theme = theme.as_deref().cloned().unwrap_or_default();
    let layout = layout.as_deref().cloned().unwrap_or_default();
    let heading_role = UiFontRole::Display;
    // The single line of a screen without a heading keeps the display font.
    let title_role = if layout.heading.is_some() {
        UiFontRole::Text
    } else {
        UiFontRole::Display
    };
    let bg = Color::srgba(
        config.background_color[0],
        config.background_color[1],
        config.background_color[2],
        config.background_color[3],
    );
    let tc = Color::srgba(
        config.text_color[0],
        config.text_color[1],
        config.text_color[2],
        config.text_color[3],
    );

    commands
        .spawn((
            LoadingOverlay,
            AutomationId::new("loading.screen"),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(bg),
            ZIndex(100),
        ))
        .with_children(|parent| {
            if let Some(heading) = &layout.heading {
                parent.spawn((
                    LoadingHeading,
                    AutomationId::new("loading.heading"),
                    heading_role,
                    FontWeightFromFile,
                    Text::new(heading.clone()),
                    TextFont {
                        font: heading_role.font(fonts.as_deref()),
                        font_size: layout.heading_font_size,
                        ..default()
                    },
                    TextColor(tc),
                ));
            }

            // Title + progress text
            parent.spawn((
                LoadingText,
                AutomationId::new("loading.status"),
                title_role,
                FontWeightFromFile,
                Text::new(config.title.clone()),
                TextFont {
                    font: title_role.font(fonts.as_deref()),
                    font_size: layout.status_font_size,
                    ..default()
                },
                TextColor(tc),
            ));

            if config.show_progress_bar {
                // Progress bar background
                parent
                    .spawn((
                        LoadingProgressBarTrack,
                        AutomationId::new("loading.bar"),
                        Node {
                            width: layout.bar_width,
                            height: layout.bar_height,
                            margin: UiRect::top(layout.bar_margin_top),
                            ..default()
                        },
                        BackgroundColor(theme.bar_background),
                    ))
                    .with_children(|bar| {
                        // Fill
                        bar.spawn((
                            LoadingProgressBar,
                            AutomationId::new("loading.bar.fill"),
                            Node {
                                width: Val::Percent(0.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(theme.bar_color),
                        ));
                    });
            }
        });
}

fn update_loading_overlay(
    loading_state: Res<WorldLoadingState>,
    mut progress_reader: bevy::ecs::message::MessageReader<LoadingProgress>,
    mut overlay_query: Query<&mut Visibility, With<LoadingOverlay>>,
    mut text_query: Query<&mut Text, With<LoadingText>>,
    mut bar_query: Query<&mut Node, With<LoadingProgressBar>>,
    layout: Option<Res<LoadingScreenLayout>>,
) {
    // Hide overlay once world is ready
    if loading_state.ready {
        if let Ok(mut vis) = overlay_query.single_mut() {
            *vis = Visibility::Hidden;
        }
        return;
    }

    // Process latest progress message
    let mut latest: Option<LoadingProgress> = None;
    for msg in progress_reader.read() {
        latest = Some(msg.clone());
    }

    if let Some(progress) = latest {
        // Update text
        if let Ok(mut text) = text_query.single_mut() {
            let layout = layout.as_deref().cloned().unwrap_or_default();
            *text = Text::new(layout.status_text(&progress));
        }

        // Update progress bar width
        if let Ok(mut node) = bar_query.single_mut() {
            node.width = Val::Percent((progress.progress * 100.0).clamp(0.0, 100.0));
        }
    }
}

fn despawn_loading_overlay_on_ready(
    mut commands: Commands,
    loading_state: Res<WorldLoadingState>,
    overlay_query: Query<Entity, With<LoadingOverlay>>,
) {
    if loading_state.ready {
        for entity in overlay_query.iter() {
            commands.entity(entity).despawn();
        }
    }
}

/// Plugin that displays a full-screen loading overlay during world generation.
///
/// The overlay is spawned on `Startup` and updates every frame by reading
/// [`LoadingProgress`] messages broadcast by the chunk streaming system. Once
/// [`WorldLoadingState::ready`] flips to `true`, the overlay is hidden and then
/// despawned to free the UI node tree.
///
/// Customize appearance via [`LoadingScreenConfig`] (background, text, title),
/// [`LoadingScreenTheme`] (progress bar colors) and [`LoadingScreenLayout`]
/// (a heading, the wording of the progress line, the size of the bar)
/// inserted before `Startup`.
/// The title uses [`UiFonts::display`]; unlike the other two resources, a
/// change to [`UiFonts`] also reaches an overlay that is already spawned.
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::ui::{LoadingScreenPlugin, LoadingScreenConfig};
///
/// App::new()
///     .insert_resource(LoadingScreenConfig {
///         title: "Generating universe…".to_string(),
///         show_progress_bar: false,
///         ..Default::default()
///     })
///     .add_plugins(LoadingScreenPlugin);
/// ```
pub struct LoadingScreenPlugin;

impl Plugin for LoadingScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LoadingScreenConfig>();
        app.init_resource::<LoadingScreenTheme>();
        app.init_resource::<LoadingScreenLayout>();
        register_ui_fonts(app);
        app.add_systems(Startup, spawn_loading_overlay);
        app.add_systems(
            Update,
            (update_loading_overlay, despawn_loading_overlay_on_ready),
        );
    }
}

/// Hotbar layout and optional item content (requires `items`).
#[cfg(feature = "items")]
pub mod hotbar;
#[cfg(feature = "items")]
pub use hotbar::{
    HotbarContentPlugin, HotbarPickupPulse, HotbarPlacement, HotbarSlotStyle, HotbarUiConfig,
    HotbarUiPlugin, ItemIconPalette,
};

// ─── Pickup Notification ──────────────────────────────────────────────────────
//
// Gated on the `items` feature: the pickup notification system listens for
// `ItemPickedUp<I>` messages and is meaningless without an item palette.

/// Visual configuration for the [`PickupNotificationPlugin`] pop-up system.
///
/// Insert this resource before adding [`PickupNotificationPlugin`] to override
/// defaults. Configuration is read once per notification spawn. Which pickups
/// notify is set by [`PickupNotificationFilter`]; placement and decoration by
/// [`PickupNotificationLayout`]; the font by [`UiFonts::text`].
///
/// # Default values
///
/// | Field               | Default              |
/// |---------------------|----------------------|
/// | `visible`           | `true`               |
/// | `duration_secs`     | `3.0` s              |
/// | `text_color`        | `[1, 1, 1, 1]` (white) |
/// | `max_notifications` | `5`                  |
#[cfg(feature = "items")]
#[derive(Resource, Debug, Clone)]
pub struct PickupNotificationConfig {
    /// When `false`, no notification entities are spawned even when
    /// [`ItemPickedUp`] messages fire.
    pub visible: bool,
    /// How long each notification text persists on screen in seconds before
    /// being automatically despawned. Applied per-notification via a
    /// [`Timer`].
    pub duration_secs: f32,
    /// RGBA color of the notification text, in sRGB with straight alpha like
    /// every `[f32; 4]` color of the UI configuration.
    pub text_color: [f32; 4],
    /// Maximum number of notifications displayed at the same time. When a new
    /// pickup would exceed this limit, the oldest visible notification is
    /// despawned first to make room.
    pub max_notifications: usize,
}

#[cfg(feature = "items")]
impl Default for PickupNotificationConfig {
    fn default() -> Self {
        Self {
            visible: true,
            duration_secs: 3.0,
            text_color: [1.0, 1.0, 1.0, 1.0],
            max_notifications: 5,
        }
    }
}

/// Decides which pickups produce a notification.
///
/// A resource initialized by [`PickupNotificationPlugin`] with the default
/// [`PickupNotificationFilter::Every`], which is the behavior the plugin always
/// had. Insert another variant before or after adding the plugin; the filter is
/// read every time pickups are processed, so it can also be changed at runtime.
///
/// The filter applies only to [`ItemPickedUp`] messages. A
/// [`ShowPickupNotification`] message is an explicit request and is shown under
/// every variant.
///
/// # Example
///
/// Notify only the first time each item type is collected, in the bottom-left
/// corner, on a dark panel with an accent bar and a label line:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .insert_resource(PickupNotificationFilter::FirstPerItemType)
///     .insert_resource(PickupNotificationLayout {
///         anchor: HudAnchor::BottomLeft,
///         offset: [24.0, 96.0],
///         background: Some([0.0, 0.0, 0.0, 0.6]),
///         padding: [10.0, 6.0],
///         accent_bar: Some(PickupNotificationAccentBar {
///             color: [1.0, 0.8, 0.2, 1.0],
///             width: 4.0,
///         }),
///         label: Some(PickupNotificationLabel {
///             text: "New item".to_string(),
///             color: [1.0, 0.8, 0.2, 1.0],
///         }),
///     })
///     .add_plugins(PickupNotificationPlugin::<DefaultItem>::new());
/// ```
///
/// For a rule only the game can evaluate, use
/// [`PickupNotificationFilter::OnRequest`] and write a
/// [`ShowPickupNotification`] message from a game system:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// fn notify_large_pickups(
///     mut pickups: MessageReader<ItemPickedUp<DefaultItem>>,
///     mut requests: MessageWriter<ShowPickupNotification<DefaultItem>>,
/// ) {
///     for pickup in pickups.read() {
///         if pickup.count >= 10 {
///             requests.write(ShowPickupNotification::new(pickup.item, pickup.count));
///         }
///     }
/// }
///
/// App::new()
///     .insert_resource(PickupNotificationFilter::OnRequest)
///     .add_plugins(PickupNotificationPlugin::<DefaultItem>::new())
///     .add_systems(Update, notify_large_pickups);
/// ```
#[cfg(feature = "items")]
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PickupNotificationFilter {
    /// Every [`ItemPickedUp`] message produces a notification.
    #[default]
    Every,
    /// Only the first shown pickup of each item type produces a notification.
    ///
    /// The item types already shown are recorded in
    /// [`PickupNotificationSeen`]. A pickup that could not be shown (the
    /// overlay is hidden or full) is not recorded, so the next pickup of that
    /// type still notifies.
    FirstPerItemType,
    /// No [`ItemPickedUp`] message produces a notification by itself. The game
    /// decides with its own rule and writes [`ShowPickupNotification`].
    OnRequest,
}

/// Item types that already produced a notification under
/// [`PickupNotificationFilter::FirstPerItemType`].
///
/// Initialized empty by [`PickupNotificationPlugin`] and kept in memory only:
/// the framework does not persist it. A game that wants the record to survive
/// a restart saves the items itself and calls
/// [`insert`](PickupNotificationSeen::insert) for each of them on load;
/// [`clear`](PickupNotificationSeen::clear) starts over, for example for a new
/// world. Other filter variants neither read nor write this resource.
#[cfg(feature = "items")]
#[derive(Resource, Clone, Default)]
pub struct PickupNotificationSeen<I: ItemType> {
    seen: std::collections::HashSet<I>,
}

#[cfg(feature = "items")]
impl<I: ItemType> PickupNotificationSeen<I> {
    /// Returns `true` if `item` is recorded as already notified.
    pub fn contains(&self, item: I) -> bool {
        self.seen.contains(&item)
    }

    /// Records `item` as already notified. Returns `true` if it was not
    /// recorded before.
    pub fn insert(&mut self, item: I) -> bool {
        self.seen.insert(item)
    }

    /// Forgets every recorded item type.
    pub fn clear(&mut self) {
        self.seen.clear();
    }

    /// Number of recorded item types.
    pub fn len(&self) -> usize {
        self.seen.len()
    }

    /// Returns `true` if no item type is recorded.
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}

/// Explicit request to show one pickup notification.
///
/// Registered by [`PickupNotificationPlugin`]. Each message produces a
/// notification formatted like the ones for [`ItemPickedUp`], whatever the
/// [`PickupNotificationFilter`] is; [`PickupNotificationConfig::visible`] and
/// [`PickupNotificationConfig::max_notifications`] still apply. It is the way
/// to implement a game-defined rule: set
/// [`PickupNotificationFilter::OnRequest`], read [`ItemPickedUp`] in a game
/// system and write this message for the pickups that should be announced.
///
/// A request does not touch [`PickupNotificationSeen`].
#[cfg(feature = "items")]
#[derive(Message, Debug, Clone)]
pub struct ShowPickupNotification<I: ItemType> {
    /// Item whose name is shown.
    pub item: I,
    /// Amount shown after the `+` sign.
    pub count: u32,
}

#[cfg(feature = "items")]
impl<I: ItemType> ShowPickupNotification<I> {
    /// Creates a request to show `count` of `item`.
    pub fn new(item: I, count: u32) -> Self {
        Self { item, count }
    }
}

/// Accent bar drawn at the left edge of each pickup notification.
///
/// Used through [`PickupNotificationLayout::accent_bar`].
#[cfg(feature = "items")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickupNotificationAccentBar {
    /// RGBA color of the bar, in the same convention as
    /// [`PickupNotificationConfig::text_color`].
    pub color: [f32; 4],
    /// Width of the bar in logical pixels. The bar is as tall as the
    /// notification. A width that is not finite and positive draws no bar.
    pub width: f32,
}

/// Fixed line of text shown above the item line of each pickup notification.
///
/// Used through [`PickupNotificationLayout::label`]. It uses the same font
/// ([`UiFonts::text`]) and size as the item line.
#[cfg(feature = "items")]
#[derive(Debug, Clone, PartialEq)]
pub struct PickupNotificationLabel {
    /// Text of the line, for example `"New item"`.
    pub text: String,
    /// RGBA color of the line, in the same convention as
    /// [`PickupNotificationConfig::text_color`].
    pub color: [f32; 4],
}

/// Placement and decoration of the [`PickupNotificationPlugin`] pop-ups.
///
/// A resource initialized by [`PickupNotificationPlugin`]; its default is the
/// placement and style the plugin always had. Insert it before adding the
/// plugin, or change it later: placement is applied to the notification
/// container whenever the resource changes, and decoration is read when each
/// notification is spawned (notifications already on screen keep theirs).
///
/// # Default values
///
/// | Field        | Default        |
/// |--------------|----------------|
/// | `anchor`     | [`HudAnchor::TopRight`] |
/// | `offset`     | `[16, 16]` px  |
/// | `background` | `None`         |
/// | `padding`    | `[0, 0]` px    |
/// | `accent_bar` | `None`         |
/// | `label`      | `None`         |
///
/// See [`PickupNotificationFilter`] for a complete example.
#[cfg(feature = "items")]
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct PickupNotificationLayout {
    /// Screen location the stack of notifications is attached to.
    /// Notifications are aligned to the same side: right-aligned for the right
    /// anchors, centered for the center ones.
    pub anchor: HudAnchor,
    /// `[x, y]` offset in logical pixels. On an axis anchored to an edge it is
    /// the distance inward from that edge; on a centered axis it moves the
    /// stack right (`x`) or down (`y`). Non-finite components count as `0`.
    pub offset: [f32; 2],
    /// RGBA fill behind each notification, in the same convention as
    /// [`PickupNotificationConfig::text_color`]. `None` draws no fill.
    pub background: Option<[f32; 4]>,
    /// `[horizontal, vertical]` space in logical pixels between the edge of a
    /// notification and its text. Components that are not finite and positive
    /// count as `0`.
    pub padding: [f32; 2],
    /// Optional bar at the left edge of each notification.
    pub accent_bar: Option<PickupNotificationAccentBar>,
    /// Optional line of text above the item line.
    pub label: Option<PickupNotificationLabel>,
}

#[cfg(feature = "items")]
impl Default for PickupNotificationLayout {
    fn default() -> Self {
        Self {
            anchor: HudAnchor::TopRight,
            offset: [16.0, 16.0],
            background: None,
            padding: [0.0, 0.0],
            accent_bar: None,
            label: None,
        }
    }
}

/// Font size of the notification text lines.
#[cfg(feature = "items")]
const NOTIFICATION_FONT_SIZE: f32 = 18.0;

/// Timer component on each notification entity.
#[cfg(feature = "items")]
#[derive(Component)]
struct NotificationTimer(Timer);

/// Marker for the notification container.
#[cfg(feature = "items")]
#[derive(Component)]
struct NotificationContainer;

/// Marker for the accent bar node of a decorated notification.
#[cfg(feature = "items")]
#[derive(Component)]
struct NotificationAccentBar;

/// Marker for the label line of a decorated notification.
#[cfg(feature = "items")]
#[derive(Component)]
struct NotificationLabel;

/// Where the notification stack sits along one screen axis.
#[cfg(feature = "items")]
#[derive(Clone, Copy)]
enum NotificationAxis {
    Start,
    Center,
    End,
}

/// Splits an anchor into its `(horizontal, vertical)` axes.
#[cfg(feature = "items")]
fn notification_axes(anchor: HudAnchor) -> (NotificationAxis, NotificationAxis) {
    use NotificationAxis::{Center, End, Start};
    match anchor {
        HudAnchor::TopLeft => (Start, Start),
        HudAnchor::TopCenter => (Center, Start),
        HudAnchor::TopRight => (End, Start),
        HudAnchor::CenterLeft => (Start, Center),
        HudAnchor::Center => (Center, Center),
        HudAnchor::CenterRight => (End, Center),
        HudAnchor::BottomLeft => (Start, End),
        HudAnchor::BottomCenter => (Center, End),
        HudAnchor::BottomRight => (End, End),
    }
}

#[cfg(feature = "items")]
fn notification_align(axis: NotificationAxis) -> AlignItems {
    match axis {
        NotificationAxis::Start => AlignItems::FlexStart,
        NotificationAxis::Center => AlignItems::Center,
        NotificationAxis::End => AlignItems::FlexEnd,
    }
}

#[cfg(feature = "items")]
fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[cfg(feature = "items")]
fn positive_or_zero(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

#[cfg(feature = "items")]
fn notification_color(rgba: [f32; 4]) -> Color {
    Color::srgba(rgba[0], rgba[1], rgba[2], rgba[3])
}

/// Node of the notification container for `layout`.
///
/// An axis anchored to an edge sets only that edge. A centered axis spans the
/// screen (shifted by the offset) and centers its content.
#[cfg(feature = "items")]
fn notification_container_node(layout: &PickupNotificationLayout) -> Node {
    let [x, y] = layout.offset.map(finite_or_zero);
    let (horizontal, vertical) = notification_axes(layout.anchor);
    let mut node = Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(4.0),
        align_items: notification_align(horizontal),
        ..default()
    };
    match horizontal {
        NotificationAxis::Start => node.left = Val::Px(x),
        NotificationAxis::Center => {
            node.left = Val::Px(x);
            node.right = Val::Px(-x);
        }
        NotificationAxis::End => node.right = Val::Px(x),
    }
    match vertical {
        NotificationAxis::Start => node.top = Val::Px(y),
        NotificationAxis::Center => {
            node.top = Val::Px(y);
            node.bottom = Val::Px(-y);
            node.justify_content = JustifyContent::Center;
        }
        NotificationAxis::End => node.bottom = Val::Px(y),
    }
    node
}

#[cfg(feature = "items")]
fn spawn_notification_container(mut commands: Commands, layout: Res<PickupNotificationLayout>) {
    let mut container = commands.spawn((
        NotificationContainer,
        notification_container_node(&layout),
        BackgroundColor(Color::NONE),
    ));
    if let Some(zone) = visor::side_zone(layout.anchor) {
        container.insert(zone);
    }
}

/// Moves the container when [`PickupNotificationLayout`] changes.
#[cfg(feature = "items")]
fn apply_notification_layout(
    layout: Res<PickupNotificationLayout>,
    mut commands: Commands,
    mut container_query: Query<
        (Entity, &mut Node, Option<&VisorHudZone>),
        With<NotificationContainer>,
    >,
) {
    if !layout.is_changed() {
        return;
    }
    let desired = notification_container_node(&layout);
    let zone = visor::side_zone(layout.anchor);
    for (entity, mut node, current) in container_query.iter_mut() {
        if *node != desired {
            *node = desired.clone();
        }
        if current.copied() != zone {
            match zone {
                Some(zone) => commands.entity(entity).insert(zone),
                None => commands.entity(entity).remove::<VisorHudZone>(),
            };
        }
    }
}

/// Spawns one notification under `container`.
///
/// Without decoration the notification is a single text entity, as it always
/// was. With a background, padding, accent bar or label it is a row holding
/// the optional bar and a column with the optional label and the item line.
#[cfg(feature = "items")]
fn spawn_notification(
    commands: &mut Commands,
    container: Entity,
    config: &PickupNotificationConfig,
    layout: &PickupNotificationLayout,
    fonts: Option<&UiFonts>,
    text: String,
) {
    let timer = NotificationTimer(Timer::from_seconds(config.duration_secs, TimerMode::Once));
    let role = UiFontRole::Text;
    let text_font = TextFont {
        font: role.font(fonts),
        font_size: NOTIFICATION_FONT_SIZE,
        ..default()
    };
    let item_line = (
        role,
        FontWeightFromFile,
        ShadowedText,
        Text::new(text),
        text_font.clone(),
        TextColor(notification_color(config.text_color)),
        Node { ..default() },
    );

    let [pad_x, pad_y] = layout.padding.map(positive_or_zero);
    let accent_bar = layout
        .accent_bar
        .filter(|bar| positive_or_zero(bar.width) > 0.0);
    let decorated = layout.background.is_some()
        || accent_bar.is_some()
        || layout.label.is_some()
        || pad_x > 0.0
        || pad_y > 0.0;

    if !decorated {
        let notification = commands.spawn((timer, item_line)).id();
        commands.entity(container).add_child(notification);
        return;
    }

    let notification = commands
        .spawn((
            timer,
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Stretch,
                ..default()
            },
            BackgroundColor(
                layout
                    .background
                    .map(notification_color)
                    .unwrap_or(Color::NONE),
            ),
        ))
        .id();

    if let Some(bar) = accent_bar {
        let bar_entity = commands
            .spawn((
                NotificationAccentBar,
                Node {
                    width: Val::Px(bar.width),
                    ..default()
                },
                BackgroundColor(notification_color(bar.color)),
            ))
            .id();
        commands.entity(notification).add_child(bar_entity);
    }

    let (horizontal, _) = notification_axes(layout.anchor);
    let body = commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: notification_align(horizontal),
            padding: UiRect::axes(Val::Px(pad_x), Val::Px(pad_y)),
            ..default()
        })
        .id();
    commands.entity(notification).add_child(body);

    if let Some(label) = &layout.label {
        let label_entity = commands
            .spawn((
                NotificationLabel,
                role,
                FontWeightFromFile,
                ShadowedText,
                Text::new(label.text.clone()),
                text_font,
                TextColor(notification_color(label.color)),
                Node { ..default() },
            ))
            .id();
        commands.entity(body).add_child(label_entity);
    }

    let item_entity = commands.spawn(item_line).id();
    commands.entity(body).add_child(item_entity);
    commands.entity(container).add_child(notification);
}

#[cfg(feature = "items")]
fn on_item_picked_up<I: ItemType>(
    mut commands: Commands,
    mut pickup_reader: bevy::ecs::message::MessageReader<ItemPickedUp<I>>,
    mut request_reader: bevy::ecs::message::MessageReader<ShowPickupNotification<I>>,
    config: Res<PickupNotificationConfig>,
    filter: Res<PickupNotificationFilter>,
    layout: Res<PickupNotificationLayout>,
    fonts: Option<Res<UiFonts>>,
    mut seen: ResMut<PickupNotificationSeen<I>>,
    container_query: Query<Entity, With<NotificationContainer>>,
    existing_query: Query<Entity, With<NotificationTimer>>,
) {
    if !config.visible {
        return;
    }

    // Collect what should be shown this frame: filtered pickups first, then
    // explicit requests. The flag marks the entries that must be recorded as
    // seen once they are actually spawned.
    let mut pending: Vec<(I, u32, bool)> = Vec::new();
    for pickup in pickup_reader.read() {
        match *filter {
            PickupNotificationFilter::Every => pending.push((pickup.item, pickup.count, false)),
            PickupNotificationFilter::FirstPerItemType => {
                let queued = pending
                    .iter()
                    .any(|(item, _, first_of_type)| *first_of_type && *item == pickup.item);
                if !queued && !seen.contains(pickup.item) {
                    pending.push((pickup.item, pickup.count, true));
                }
            }
            PickupNotificationFilter::OnRequest => {}
        }
    }
    for request in request_reader.read() {
        pending.push((request.item, request.count, false));
    }

    if pending.is_empty() {
        return;
    }

    let Ok(container) = container_query.single() else {
        return;
    };

    // Enforce max_notifications — despawn oldest first
    let existing: Vec<Entity> = existing_query.iter().collect();
    let available = config.max_notifications.saturating_sub(existing.len());
    let spawn_count = pending.len().min(available);

    if existing.len() + pending.len() > config.max_notifications {
        let overflow = (existing.len() + pending.len()).saturating_sub(config.max_notifications);
        for entity in existing.iter().take(overflow) {
            commands.entity(*entity).despawn();
        }
    }

    for (item, count, first_of_type) in pending.into_iter().take(spawn_count) {
        if first_of_type {
            seen.insert(item);
        }
        let text = format!("+{count} {}", item.name());
        spawn_notification(
            &mut commands,
            container,
            &config,
            &layout,
            fonts.as_deref(),
            text,
        );
    }
}

#[cfg(feature = "items")]
fn tick_notifications(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut NotificationTimer)>,
) {
    for (entity, mut timer) in query.iter_mut() {
        timer.0.tick(time.delta());
        if timer.0.just_finished() {
            commands.entity(entity).despawn();
        }
    }
}

/// Plugin that displays timed item-pickup notifications, at the top-right
/// corner by default.
///
/// Listens for [`ItemPickedUp<I>`] messages and spawns a text node formatted as
/// `"+N ItemName"` for each pickup. Notifications fade out after
/// [`PickupNotificationConfig::duration_secs`] and are despawned automatically.
///
/// When the number of simultaneous notifications would exceed
/// [`PickupNotificationConfig::max_notifications`], the oldest notifications are
/// despawned first.
///
/// Three more resources are initialized with defaults that keep that behavior
/// and can be replaced by the game: [`PickupNotificationFilter`] chooses which
/// pickups notify, [`PickupNotificationLayout`] places and decorates the
/// notifications, and [`PickupNotificationSeen<I>`] records the item types
/// already announced. [`ShowPickupNotification<I>`] requests a notification
/// explicitly.
///
/// The text uses [`UiFonts::text`]. A change to [`UiFonts`] also reaches the
/// notifications that are already on screen.
///
/// The plugin is **generic over the item type** `I: ItemType`, and no bundle
/// adds it: add it for the item type of your game:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::ui::PickupNotificationPlugin;
/// # use voxel_framework::items::inventory::ItemType;
/// # #[derive(Copy, Clone, Default, PartialEq, Eq, Hash)]
/// # struct MyItem;
/// # impl ItemType for MyItem {
/// #     fn name(&self) -> &'static str { "item" }
/// #     fn color(&self) -> [f32; 4] { [1.0, 1.0, 1.0, 1.0] }
/// #     fn to_byte(&self) -> u8 { 0 }
/// #     fn from_byte(_: u8) -> Self { Self }
/// # }
///
/// App::new().add_plugins(PickupNotificationPlugin::<MyItem>::new());
/// ```
#[cfg(feature = "items")]
pub struct PickupNotificationPlugin<I: ItemType> {
    _marker: std::marker::PhantomData<I>,
}

#[cfg(feature = "items")]
impl<I: ItemType> PickupNotificationPlugin<I> {
    pub fn new() -> Self {
        Self {
            _marker: std::marker::PhantomData,
        }
    }
}

#[cfg(feature = "items")]
impl<I: ItemType> Default for PickupNotificationPlugin<I> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "items")]
impl<I: ItemType> Plugin for PickupNotificationPlugin<I> {
    fn build(&self, app: &mut App) {
        text_shadow::register_ui_text_shadow(app);
        visor::register_visor(app);
        app.init_resource::<PickupNotificationConfig>();
        app.init_resource::<PickupNotificationFilter>();
        app.init_resource::<PickupNotificationLayout>();
        app.init_resource::<PickupNotificationSeen<I>>();
        register_ui_fonts(app);
        // Ensure the message is registered even if DropsPlugin<V, I> is not used.
        app.add_message::<ItemPickedUp<I>>();
        app.add_message::<ShowPickupNotification<I>>();
        app.add_systems(Startup, spawn_notification_container);
        app.add_systems(
            Update,
            (
                apply_notification_layout,
                on_item_picked_up::<I>,
                tick_notifications,
            ),
        );
    }
}

mod pause_menu;
pub use pause_menu::{
    ButtonColors, ButtonOutline, PauseMenuButtonOutlines, PauseMenuConfig, PauseMenuPlugin,
    PauseMenuState, PauseMenuTheme,
};

// ─── Debug Overlay ────────────────────────────────────────────────────────────

use crate::chunk::world_to_chunk_coord;
use crate::player::Player;
use crate::world::ChunkManager;
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};

/// Tracks whether the debug overlay (F3) is currently visible.
#[derive(Resource, Default)]
pub struct DebugOverlayState {
    /// When `true` the overlay is rendered; toggle with **F3**.
    pub visible: bool,
}

/// Marker component for the debug overlay root node.
#[derive(Component)]
struct DebugOverlay;

/// Marker for the individual text lines (index 0–3).
#[derive(Component)]
struct DebugLine(usize);

fn spawn_debug_overlay(mut commands: Commands) {
    commands
        .spawn((
            DebugOverlay,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(8.0),
                left: Val::Px(8.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                padding: UiRect::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
            Visibility::Hidden,
            ZIndex(200),
        ))
        .with_children(|root| {
            let style = TextFont {
                font_size: 14.0,
                ..default()
            };
            let color = TextColor(Color::WHITE);
            for i in 0..4 {
                root.spawn((DebugLine(i), Text::new(""), style.clone(), color));
            }
        });
}

fn update_debug_overlay(
    input: crate::world::ActionInput,
    mut state: ResMut<DebugOverlayState>,
    mut overlay_q: Query<&mut Visibility, With<DebugOverlay>>,
    mut line_q: Query<(&DebugLine, &mut Text)>,
    player_q: Query<&Transform, With<Player>>,
    manager: Res<ChunkManager>,
    diagnostics: Res<DiagnosticsStore>,
) {
    // Toggle visibility on ToggleDebugOverlay (F3 by default).
    if input.just_pressed(crate::world::InputAction::ToggleDebugOverlay) {
        state.visible = !state.visible;
        if let Ok(mut vis) = overlay_q.single_mut() {
            *vis = if state.visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
    }

    if !state.visible {
        return;
    }

    let pos = player_q
        .single()
        .map(|t| t.translation)
        .unwrap_or(Vec3::ZERO);

    let chunk = world_to_chunk_coord(pos);
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    let chunk_count = manager.loaded_count();

    let lines = [
        format!("XYZ: {:.1} / {:.1} / {:.1}", pos.x, pos.y, pos.z),
        format!("Chunk: {} {} {}", chunk.x, chunk.y, chunk.z),
        format!("FPS: {fps:.0}"),
        format!("Chunks: {chunk_count}"),
    ];

    for (line_marker, mut text) in line_q.iter_mut() {
        if let Some(content) = lines.get(line_marker.0) {
            *text = Text::new(content.clone());
        }
    }
}

/// Plugin that renders a debug information overlay toggled with **F3**.
///
/// Shows player XYZ position, current chunk coordinate, FPS, and loaded chunk
/// count. The overlay is hidden by default; press **F3** to show or hide it.
///
/// Automatically adds [`FrameTimeDiagnosticsPlugin`] for FPS measurement.
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::ui::DebugOverlayPlugin;
///
/// App::new().add_plugins(DebugOverlayPlugin);
/// ```
pub struct DebugOverlayPlugin;

impl Plugin for DebugOverlayPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default());
        app.init_resource::<DebugOverlayState>();
        app.add_systems(Startup, spawn_debug_overlay);
        app.init_resource::<crate::world::InputBindings>();
        app.add_systems(Update, update_debug_overlay);
    }
}

// ─── (InventoryUiPlugin removed — games provide their own inventory UI) ───────

// ─── UiPlugin (umbrella) ──────────────────────────────────────────────────────

/// Umbrella plugin for the built-in HUD sub-plugins.
///
/// Adds [`CrosshairPlugin`] and [`LoadingScreenPlugin`] and, with the `items`
/// feature, `HotbarUiPlugin`. Configuration resources for each sub-plugin can
/// still be inserted individually before `UiPlugin` is added to override their
/// defaults.
///
/// It adds no plugin that is generic over an item type: for pickup
/// notifications, add `PickupNotificationPlugin::<YourItem>::new()` (feature
/// `items`) next to it.
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::ui::UiPlugin;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(UiPlugin);
/// ```
pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(CrosshairPlugin);
        app.add_plugins(LoadingScreenPlugin);
        #[cfg(feature = "items")]
        app.add_plugins(HotbarUiPlugin);
    }
}

#[cfg(test)]
mod loading_screen_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    fn spawn_overlay(world: &mut World) {
        world
            .run_system_once(spawn_loading_overlay)
            .expect("spawn_loading_overlay should run");
    }

    /// Background color of the bar's fill, and the entity it is a child of.
    fn bar_fill(world: &mut World) -> (Color, Entity) {
        let mut query =
            world.query_filtered::<(&BackgroundColor, &ChildOf), With<LoadingProgressBar>>();
        let (bg, child_of) = query.single(world).expect("one progress bar fill");
        (bg.0, child_of.parent())
    }

    /// Background color of the bar's track, and the track entity.
    fn bar_track(world: &mut World) -> (Color, Entity) {
        let mut query =
            world.query_filtered::<(&BackgroundColor, Entity), With<LoadingProgressBarTrack>>();
        let (bg, entity) = query.single(world).expect("one progress bar track");
        (bg.0, entity)
    }

    #[test]
    fn default_loading_theme_equals_the_previous_constants() {
        let theme = LoadingScreenTheme::default();
        assert_eq!(theme.bar_color, Color::srgba(0.2, 0.7, 0.3, 1.0));
        assert_eq!(theme.bar_background, Color::srgba(0.2, 0.2, 0.2, 1.0));
    }

    #[test]
    fn loading_bar_without_a_theme_resource_keeps_the_previous_colors() {
        let mut world = World::new();
        world.insert_resource(LoadingScreenConfig::default());

        spawn_overlay(&mut world);

        let (track_color, track) = bar_track(&mut world);
        let (fill_color, fill_parent) = bar_fill(&mut world);
        assert_eq!(track_color, Color::srgba(0.2, 0.2, 0.2, 1.0));
        assert_eq!(fill_color, Color::srgba(0.2, 0.7, 0.3, 1.0));
        assert_eq!(fill_parent, track);
    }

    #[test]
    fn custom_loading_theme_colors_the_bar_and_its_track() {
        let theme = LoadingScreenTheme {
            bar_color: Color::srgb(0.9, 0.1, 0.2),
            bar_background: Color::srgb(0.1, 0.2, 0.9),
        };
        let mut world = World::new();
        world.insert_resource(LoadingScreenConfig::default());
        world.insert_resource(theme.clone());

        spawn_overlay(&mut world);

        let (track_color, track) = bar_track(&mut world);
        let (fill_color, fill_parent) = bar_fill(&mut world);
        assert_eq!(track_color, theme.bar_background);
        assert_eq!(fill_color, theme.bar_color);
        assert_eq!(fill_parent, track);

        // The theme does not touch what `LoadingScreenConfig` owns.
        let mut overlay = world.query_filtered::<&BackgroundColor, With<LoadingOverlay>>();
        assert_eq!(
            overlay.single(&world).expect("one overlay").0,
            Color::srgba(0.05, 0.05, 0.05, 0.95)
        );
    }

    #[test]
    fn the_loading_screen_names_its_parts() {
        let mut world = World::new();
        world.insert_resource(LoadingScreenConfig::default());
        world.insert_resource(LoadingScreenLayout {
            heading: Some("Belt".to_string()),
            ..Default::default()
        });

        spawn_overlay(&mut world);

        let mut query = world.query::<(Entity, &crate::automation::AutomationId)>();
        let ids: Vec<(String, Entity)> = query
            .iter(&world)
            .map(|(entity, id)| (id.as_str().to_string(), entity))
            .collect();
        let entity = |name: &str| {
            let found: Vec<Entity> = ids
                .iter()
                .filter(|(id, _)| id == name)
                .map(|(_, entity)| *entity)
                .collect();
            assert_eq!(found.len(), 1, "{name} must be on exactly one entity");
            found[0]
        };
        assert!(
            world
                .get::<LoadingOverlay>(entity("loading.screen"))
                .is_some()
        );
        assert!(
            world
                .get::<LoadingHeading>(entity("loading.heading"))
                .is_some()
        );
        assert!(world.get::<LoadingText>(entity("loading.status")).is_some());
        assert!(
            world
                .get::<LoadingProgressBarTrack>(entity("loading.bar"))
                .is_some()
        );
        assert!(
            world
                .get::<LoadingProgressBar>(entity("loading.bar.fill"))
                .is_some()
        );
        assert_eq!(ids.len(), 5);
    }

    #[test]
    fn loading_theme_is_unused_when_the_bar_is_hidden() {
        let mut world = World::new();
        world.insert_resource(LoadingScreenConfig {
            show_progress_bar: false,
            ..Default::default()
        });
        world.insert_resource(LoadingScreenTheme::default());

        spawn_overlay(&mut world);

        let mut tracks = world.query_filtered::<Entity, With<LoadingProgressBarTrack>>();
        assert_eq!(tracks.iter(&world).count(), 0);
        let mut fills = world.query_filtered::<Entity, With<LoadingProgressBar>>();
        assert_eq!(fills.iter(&world).count(), 0);
    }

    fn progress(loaded: u32, total: u32) -> LoadingProgress {
        LoadingProgress {
            loaded,
            total,
            progress: loaded as f32 / total as f32,
        }
    }

    /// Text and font size of every text line of the overlay, top to bottom.
    fn lines(world: &mut World) -> Vec<(String, f32)> {
        let mut overlay = world.query_filtered::<&Children, With<LoadingOverlay>>();
        let children: Vec<Entity> = overlay.single(world).expect("one overlay").to_vec();
        children
            .into_iter()
            .filter_map(|child| {
                let text = world.get::<Text>(child)?;
                let font = world.get::<TextFont>(child)?;
                Some((text.0.clone(), font.font_size))
            })
            .collect()
    }

    #[test]
    fn the_default_layout_is_the_screen_as_it_always_was() {
        let mut world = World::new();
        world.insert_resource(LoadingScreenConfig::default());
        world.insert_resource(LoadingScreenLayout::default());

        spawn_overlay(&mut world);

        assert_eq!(lines(&mut world), vec![("Loading...".to_string(), 32.0)]);
        let (_, track) = bar_track(&mut world);
        let node = world.get::<Node>(track).unwrap();
        assert_eq!(node.width, Val::Px(400.0));
        assert_eq!(node.height, Val::Px(20.0));
        assert_eq!(node.margin, UiRect::top(Val::Px(20.0)));
        assert_eq!(
            LoadingScreenLayout::default().status_text(&progress(3, 12)),
            "Loading... 3/12 chunks"
        );
    }

    #[test]
    fn a_heading_stays_above_the_progress_line() {
        let mut app = loading_app();
        app.insert_resource(LoadingScreenConfig {
            title: "Starting".to_string(),
            ..Default::default()
        })
        .insert_resource(LoadingScreenLayout {
            heading: Some("Ceres Belt".to_string()),
            heading_font_size: 40.0,
            status_font_size: 16.0,
            status_format: "{percent}%".to_string(),
            ..Default::default()
        })
        .add_plugins(LoadingScreenPlugin);
        app.update();

        assert_eq!(
            lines(app.world_mut()),
            vec![
                ("Ceres Belt".to_string(), 40.0),
                ("Starting".to_string(), 16.0)
            ]
        );

        app.world_mut().write_message(progress(1, 4));
        app.update();

        assert_eq!(
            lines(app.world_mut()),
            vec![("Ceres Belt".to_string(), 40.0), ("25%".to_string(), 16.0)]
        );
    }

    #[test]
    fn a_heading_takes_the_display_font_and_leaves_the_text_font_to_the_progress_line() {
        let mut world = World::new();
        world.insert_resource(LoadingScreenConfig::default());
        world.insert_resource(UiFonts {
            display: fonts::test_fonts::display(),
            text: fonts::test_fonts::text(),
        });
        world.insert_resource(LoadingScreenLayout {
            heading: Some("Ceres Belt".to_string()),
            ..Default::default()
        });

        spawn_overlay(&mut world);

        let mut heading = world.query_filtered::<&TextFont, With<LoadingHeading>>();
        assert_eq!(
            heading.single(&world).unwrap().font,
            fonts::test_fonts::display()
        );
        assert_eq!(title_font(&mut world).font, fonts::test_fonts::text());
    }

    #[test]
    fn the_progress_line_is_worded_by_the_game() {
        let layout = LoadingScreenLayout {
            status_format: "Cargando {loaded} de {total} ({percent}%)".to_string(),
            ..Default::default()
        };

        assert_eq!(layout.status_text(&progress(5, 8)), "Cargando 5 de 8 (63%)");
        // A line without numbers is a format without placeholders.
        let fixed = LoadingScreenLayout {
            status_format: "Please wait".to_string(),
            ..Default::default()
        };
        assert_eq!(fixed.status_text(&progress(5, 8)), "Please wait");
    }

    #[test]
    fn the_percentage_stays_between_0_and_100() {
        let layout = LoadingScreenLayout {
            status_format: "{percent}".to_string(),
            ..Default::default()
        };
        let with = |progress: f32| LoadingProgress {
            loaded: 0,
            total: 0,
            progress,
        };

        assert_eq!(layout.status_text(&with(-0.5)), "0");
        assert_eq!(layout.status_text(&with(1.7)), "100");
        assert_eq!(layout.status_text(&with(f32::NAN)), "0");
    }

    #[test]
    fn the_bar_takes_the_size_of_the_layout() {
        let mut world = World::new();
        world.insert_resource(LoadingScreenConfig::default());
        world.insert_resource(LoadingScreenLayout {
            bar_width: Val::Percent(30.0),
            bar_height: Val::Px(2.0),
            bar_margin_top: Val::Px(8.0),
            ..Default::default()
        });

        spawn_overlay(&mut world);

        let (_, track) = bar_track(&mut world);
        let node = world.get::<Node>(track).unwrap();
        assert_eq!(node.width, Val::Percent(30.0));
        assert_eq!(node.height, Val::Px(2.0));
        assert_eq!(node.margin, UiRect::top(Val::Px(8.0)));
    }

    #[test]
    fn the_loading_plugin_keeps_a_layout_the_game_inserted_first() {
        let layout = LoadingScreenLayout {
            heading: Some("Mine".to_string()),
            ..Default::default()
        };
        let mut app = loading_app();
        app.insert_resource(layout.clone())
            .add_plugins(LoadingScreenPlugin);

        assert_eq!(*app.world().resource::<LoadingScreenLayout>(), layout);
    }

    fn title_font(world: &mut World) -> TextFont {
        let mut query = world.query_filtered::<&TextFont, With<LoadingText>>();
        query.single(world).expect("one loading title").clone()
    }

    fn loading_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<WorldLoadingState>();
        app.add_message::<LoadingProgress>();
        app
    }

    #[test]
    fn loading_texts_take_the_weight_of_their_font_file() {
        let mut world = World::new();
        world.insert_resource(LoadingScreenConfig::default());
        world.insert_resource(LoadingScreenLayout {
            heading: Some("Belt".to_string()),
            ..default()
        });

        spawn_overlay(&mut world);

        let mut query = world.query::<(&Text, Has<FontWeightFromFile>)>();
        let marked: Vec<bool> = query.iter(&world).map(|(_, marked)| marked).collect();
        assert_eq!(marked, [true, true]);
    }

    #[test]
    fn loading_title_without_a_fonts_resource_keeps_the_engine_default_font() {
        let mut world = World::new();
        world.insert_resource(LoadingScreenConfig::default());

        spawn_overlay(&mut world);

        assert_eq!(title_font(&mut world), TextFont::from_font_size(32.0));
        assert_eq!(title_font(&mut world).font, Handle::<Font>::default());
    }

    #[test]
    fn loading_title_with_default_fonts_keeps_the_engine_default_font() {
        let mut app = loading_app();
        app.add_plugins(LoadingScreenPlugin);
        app.update();

        assert_eq!(*app.world().resource::<UiFonts>(), UiFonts::default());
        assert_eq!(title_font(app.world_mut()), TextFont::from_font_size(32.0));
    }

    #[test]
    fn loading_title_uses_the_display_font() {
        let mut app = loading_app();
        app.insert_resource(UiFonts::new(
            fonts::test_fonts::display(),
            fonts::test_fonts::text(),
        ));
        app.add_plugins(LoadingScreenPlugin);
        app.update();

        assert_eq!(
            title_font(app.world_mut()),
            TextFont::from_font_size(32.0).with_font(fonts::test_fonts::display())
        );
    }

    #[test]
    fn fonts_changed_at_runtime_update_the_spawned_loading_title() {
        let mut app = loading_app();
        app.add_plugins(LoadingScreenPlugin);
        app.update();
        assert_eq!(title_font(app.world_mut()).font, Handle::<Font>::default());

        app.insert_resource(UiFonts::new(
            fonts::test_fonts::display(),
            fonts::test_fonts::text(),
        ));
        app.update();
        assert_eq!(
            title_font(app.world_mut()),
            TextFont::from_font_size(32.0).with_font(fonts::test_fonts::display())
        );

        // Progress updates replace the text, not the font.
        app.world_mut().write_message(LoadingProgress {
            loaded: 1,
            total: 4,
            progress: 0.25,
        });
        app.update();
        assert_eq!(
            title_font(app.world_mut()).font,
            fonts::test_fonts::display()
        );
    }
}

#[cfg(all(test, feature = "items"))]
mod pickup_notification_tests {
    use super::*;
    use crate::items::inventory::DefaultItem;

    #[test]
    fn ui_plugin_adds_no_item_typed_plugin() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin, UiPlugin));
        assert!(!app.is_plugin_added::<PickupNotificationPlugin<DefaultItem>>());
        assert!(
            !app.world()
                .contains_resource::<bevy::ecs::message::Messages<ShowPickupNotification<DefaultItem>>>()
        );
    }

    const BACKGROUND: [f32; 4] = [0.0, 0.0, 0.0, 0.6];
    const ACCENT: [f32; 4] = [1.0, 0.8, 0.2, 1.0];
    const LABEL: [f32; 4] = [0.4, 0.9, 1.0, 1.0];

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            PickupNotificationPlugin::<DefaultItem>::new(),
        ));
        app
    }

    fn pick_up(app: &mut App, item: DefaultItem, count: u32) {
        app.world_mut().write_message(ItemPickedUp { item, count });
        app.update();
    }

    fn line(item: DefaultItem, count: u32) -> String {
        format!("+{count} {}", item.name())
    }

    /// Number of text entities, and how many of them have a shadow.
    fn texts_and_shadows(app: &mut App) -> (usize, usize) {
        let world = app.world_mut();
        let mut query = world.query::<(&Text, Option<&bevy::ui::widget::TextShadow>)>();
        let all = query.iter(world).count();
        let shadowed = query
            .iter(world)
            .filter(|(_, shadow)| shadow.is_some())
            .count();
        (all, shadowed)
    }

    #[test]
    fn the_text_of_a_notification_takes_the_shared_shadow() {
        let mut app = app();
        app.insert_resource(UiTextShadow::default());
        app.insert_resource(PickupNotificationLayout {
            label: Some(PickupNotificationLabel {
                text: "New".to_string(),
                color: [1.0, 1.0, 1.0, 1.0],
            }),
            ..Default::default()
        });
        pick_up(&mut app, DefaultItem::IronOre, 2);
        app.update();

        let (all, shadowed) = texts_and_shadows(&mut app);
        assert_eq!(all, 2, "the label and the item line");
        assert_eq!(shadowed, 2);
    }

    #[test]
    fn the_text_of_a_notification_has_no_shadow_by_default() {
        let mut app = app();
        pick_up(&mut app, DefaultItem::IronOre, 2);
        app.update();

        let (all, shadowed) = texts_and_shadows(&mut app);
        assert_eq!(all, 1);
        assert_eq!(shadowed, 0);
    }

    /// Root entities of the notifications on screen.
    fn notifications(app: &mut App) -> Vec<Entity> {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<NotificationTimer>>();
        query.iter(world).collect()
    }

    /// Item lines on screen, sorted.
    fn item_lines(app: &mut App) -> Vec<String> {
        let world = app.world_mut();
        let mut query = world.query_filtered::<&Text, Without<NotificationLabel>>();
        let mut lines: Vec<String> = query.iter(world).map(|text| text.0.clone()).collect();
        lines.sort();
        lines
    }

    fn container(app: &mut App) -> (Entity, Node) {
        let world = app.world_mut();
        let mut query = world.query_filtered::<(Entity, &Node), With<NotificationContainer>>();
        let (entity, node) = query.single(world).unwrap();
        (entity, node.clone())
    }

    fn children(app: &App, entity: Entity) -> Vec<Entity> {
        app.world()
            .get::<Children>(entity)
            .map(|children| children.to_vec())
            .unwrap_or_default()
    }

    fn text(app: &App, entity: Entity) -> String {
        app.world().get::<Text>(entity).unwrap().0.clone()
    }

    #[test]
    fn the_container_is_in_the_visor_zone_of_its_side() {
        let mut app = app();
        app.update();
        let zone = |app: &mut App| {
            let (entity, _) = container(app);
            app.world().get::<VisorHudZone>(entity).copied()
        };
        assert_eq!(zone(&mut app), Some(VisorHudZone::Right));
        for (anchor, expected) in [
            (HudAnchor::BottomLeft, Some(VisorHudZone::Left)),
            (HudAnchor::TopCenter, None),
            (HudAnchor::CenterRight, Some(VisorHudZone::Right)),
        ] {
            app.world_mut()
                .resource_mut::<PickupNotificationLayout>()
                .anchor = anchor;
            app.update();
            assert_eq!(zone(&mut app), expected, "{anchor:?}");
        }
    }

    #[test]
    fn defaults_keep_the_top_right_plain_text() {
        let mut app = app();
        app.update();
        assert_eq!(
            *app.world().resource::<PickupNotificationFilter>(),
            PickupNotificationFilter::Every
        );
        assert_eq!(
            *app.world().resource::<PickupNotificationLayout>(),
            PickupNotificationLayout {
                anchor: HudAnchor::TopRight,
                offset: [16.0, 16.0],
                background: None,
                padding: [0.0, 0.0],
                accent_bar: None,
                label: None,
            }
        );
        let (container_entity, container_node) = container(&mut app);
        assert_eq!(
            container_node,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(16.0),
                right: Val::Px(16.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                align_items: AlignItems::FlexEnd,
                ..default()
            }
        );

        pick_up(&mut app, DefaultItem::Dirt, 2);
        let entities = notifications(&mut app);
        assert_eq!(entities.len(), 1);
        let entity = entities[0];
        assert!(children(&app, entity).is_empty());
        assert_eq!(text(&app, entity), line(DefaultItem::Dirt, 2));
        let world = app.world();
        assert_eq!(world.get::<TextFont>(entity).unwrap().font_size, 18.0);
        assert_eq!(
            world.get::<TextColor>(entity).unwrap().0,
            Color::srgba(1.0, 1.0, 1.0, 1.0)
        );
        assert_eq!(*world.get::<Node>(entity).unwrap(), Node::default());
        assert_eq!(world.get::<BackgroundColor>(entity).unwrap().0, Color::NONE);
        assert_eq!(
            world.get::<ChildOf>(entity).unwrap().parent(),
            container_entity
        );
    }

    #[test]
    fn plugin_keeps_resources_inserted_by_the_game() {
        let layout = PickupNotificationLayout {
            anchor: HudAnchor::BottomRight,
            ..default()
        };
        let mut app = App::new();
        app.insert_resource(PickupNotificationFilter::OnRequest)
            .insert_resource(layout.clone())
            .add_plugins((
                MinimalPlugins,
                PickupNotificationPlugin::<DefaultItem>::new(),
            ));
        app.update();
        assert_eq!(
            *app.world().resource::<PickupNotificationFilter>(),
            PickupNotificationFilter::OnRequest
        );
        assert_eq!(*app.world().resource::<PickupNotificationLayout>(), layout);
    }

    #[test]
    fn every_filter_notifies_each_pickup() {
        let mut app = app();
        pick_up(&mut app, DefaultItem::Dirt, 1);
        pick_up(&mut app, DefaultItem::Dirt, 3);
        assert_eq!(
            item_lines(&mut app),
            [line(DefaultItem::Dirt, 1), line(DefaultItem::Dirt, 3)]
        );
        assert!(
            app.world()
                .resource::<PickupNotificationSeen<DefaultItem>>()
                .is_empty()
        );
    }

    #[test]
    fn first_per_item_type_notifies_once_per_type() {
        let mut app = app();
        app.insert_resource(PickupNotificationFilter::FirstPerItemType);
        pick_up(&mut app, DefaultItem::Dirt, 1);
        pick_up(&mut app, DefaultItem::Dirt, 5);
        assert_eq!(item_lines(&mut app), [line(DefaultItem::Dirt, 1)]);

        pick_up(&mut app, DefaultItem::Sand, 2);
        assert_eq!(
            item_lines(&mut app),
            [line(DefaultItem::Dirt, 1), line(DefaultItem::Sand, 2)]
        );
        let seen = app
            .world()
            .resource::<PickupNotificationSeen<DefaultItem>>();
        assert!(seen.contains(DefaultItem::Dirt));
        assert!(seen.contains(DefaultItem::Sand));
        assert_eq!(seen.len(), 2);
    }

    #[test]
    fn first_per_item_type_merges_pickups_of_one_frame() {
        let mut app = app();
        app.insert_resource(PickupNotificationFilter::FirstPerItemType);
        app.world_mut().write_message(ItemPickedUp {
            item: DefaultItem::Wood,
            count: 1,
        });
        app.world_mut().write_message(ItemPickedUp {
            item: DefaultItem::Wood,
            count: 4,
        });
        app.update();
        assert_eq!(item_lines(&mut app), [line(DefaultItem::Wood, 1)]);
    }

    #[test]
    fn seen_record_can_be_restored_and_cleared_by_the_game() {
        let mut app = app();
        app.insert_resource(PickupNotificationFilter::FirstPerItemType);
        app.world_mut()
            .resource_mut::<PickupNotificationSeen<DefaultItem>>()
            .insert(DefaultItem::Dirt);
        pick_up(&mut app, DefaultItem::Dirt, 1);
        assert!(notifications(&mut app).is_empty());

        app.world_mut()
            .resource_mut::<PickupNotificationSeen<DefaultItem>>()
            .clear();
        pick_up(&mut app, DefaultItem::Dirt, 2);
        assert_eq!(item_lines(&mut app), [line(DefaultItem::Dirt, 2)]);
    }

    #[test]
    fn pickup_that_cannot_be_shown_is_not_recorded_as_seen() {
        let mut app = app();
        app.insert_resource(PickupNotificationFilter::FirstPerItemType)
            .insert_resource(PickupNotificationConfig {
                max_notifications: 0,
                ..default()
            });
        pick_up(&mut app, DefaultItem::Dirt, 1);
        assert!(notifications(&mut app).is_empty());
        assert!(
            app.world()
                .resource::<PickupNotificationSeen<DefaultItem>>()
                .is_empty()
        );

        app.world_mut()
            .resource_mut::<PickupNotificationConfig>()
            .max_notifications = 5;
        pick_up(&mut app, DefaultItem::Dirt, 3);
        assert_eq!(item_lines(&mut app), [line(DefaultItem::Dirt, 3)]);
    }

    #[test]
    fn on_request_shows_only_what_the_game_asks_for() {
        let mut app = app();
        app.insert_resource(PickupNotificationFilter::OnRequest);
        pick_up(&mut app, DefaultItem::Dirt, 1);
        assert!(notifications(&mut app).is_empty());

        app.world_mut()
            .write_message(ShowPickupNotification::new(DefaultItem::Sand, 7));
        app.update();
        assert_eq!(item_lines(&mut app), [line(DefaultItem::Sand, 7)]);
    }

    #[test]
    fn request_is_shown_under_other_filters_without_touching_seen() {
        let mut app = app();
        app.insert_resource(PickupNotificationFilter::FirstPerItemType);
        app.world_mut()
            .resource_mut::<PickupNotificationSeen<DefaultItem>>()
            .insert(DefaultItem::Dirt);
        app.world_mut()
            .write_message(ShowPickupNotification::new(DefaultItem::Dirt, 2));
        app.world_mut()
            .write_message(ShowPickupNotification::new(DefaultItem::Sand, 1));
        app.update();
        assert_eq!(
            item_lines(&mut app),
            [line(DefaultItem::Sand, 1), line(DefaultItem::Dirt, 2)]
        );
        let seen = app
            .world()
            .resource::<PickupNotificationSeen<DefaultItem>>();
        assert!(!seen.contains(DefaultItem::Sand));
        assert_eq!(seen.len(), 1);
    }

    #[test]
    fn anchor_and_offset_place_the_container() {
        let mut app = app();
        app.insert_resource(PickupNotificationLayout {
            anchor: HudAnchor::BottomLeft,
            offset: [24.0, 40.0],
            ..default()
        });
        app.update();
        assert_eq!(
            container(&mut app).1,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(24.0),
                bottom: Val::Px(40.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                align_items: AlignItems::FlexStart,
                ..default()
            }
        );
    }

    #[test]
    fn centered_anchor_spans_the_screen_shifted_by_the_offset() {
        let mut app = app();
        app.insert_resource(PickupNotificationLayout {
            anchor: HudAnchor::Center,
            offset: [10.0, -20.0],
            ..default()
        });
        app.update();
        assert_eq!(
            container(&mut app).1,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                right: Val::Px(-10.0),
                top: Val::Px(-20.0),
                bottom: Val::Px(20.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            }
        );
    }

    #[test]
    fn layout_change_at_runtime_moves_the_container() {
        let mut app = app();
        app.update();
        assert_eq!(container(&mut app).1.right, Val::Px(16.0));

        app.insert_resource(PickupNotificationLayout {
            anchor: HudAnchor::TopLeft,
            offset: [8.0, f32::NAN],
            ..default()
        });
        app.update();
        let node = container(&mut app).1;
        assert_eq!(node.left, Val::Px(8.0));
        assert_eq!(node.top, Val::Px(0.0));
        assert_eq!(node.right, Val::Auto);
        assert_eq!(node.align_items, AlignItems::FlexStart);
    }

    #[test]
    fn background_accent_bar_and_label_are_spawned_on_the_notification() {
        let mut app = app();
        app.insert_resource(PickupNotificationLayout {
            background: Some(BACKGROUND),
            padding: [10.0, 6.0],
            accent_bar: Some(PickupNotificationAccentBar {
                color: ACCENT,
                width: 4.0,
            }),
            label: Some(PickupNotificationLabel {
                text: "New item".to_string(),
                color: LABEL,
            }),
            ..default()
        });
        pick_up(&mut app, DefaultItem::Dirt, 1);

        let entities = notifications(&mut app);
        assert_eq!(entities.len(), 1);
        let root = entities[0];
        let root_children = children(&app, root);
        assert_eq!(root_children.len(), 2);
        let (bar, body) = (root_children[0], root_children[1]);
        let body_children = children(&app, body);
        assert_eq!(body_children.len(), 2);
        let (label, item) = (body_children[0], body_children[1]);
        assert_eq!(text(&app, label), "New item");
        assert_eq!(text(&app, item), line(DefaultItem::Dirt, 1));

        let world = app.world();
        assert!(world.get::<Text>(root).is_none());
        assert_eq!(
            world.get::<BackgroundColor>(root).unwrap().0,
            notification_color(BACKGROUND)
        );
        assert_eq!(
            world.get::<Node>(root).unwrap().flex_direction,
            FlexDirection::Row
        );

        assert!(world.get::<NotificationAccentBar>(bar).is_some());
        assert_eq!(world.get::<Node>(bar).unwrap().width, Val::Px(4.0));
        assert_eq!(
            world.get::<BackgroundColor>(bar).unwrap().0,
            notification_color(ACCENT)
        );

        let body_node = world.get::<Node>(body).unwrap();
        assert_eq!(body_node.padding, UiRect::axes(Val::Px(10.0), Val::Px(6.0)));
        assert_eq!(body_node.flex_direction, FlexDirection::Column);
        assert_eq!(body_node.align_items, AlignItems::FlexEnd);

        assert!(world.get::<NotificationLabel>(label).is_some());
        assert_eq!(
            world.get::<TextColor>(label).unwrap().0,
            notification_color(LABEL)
        );
        assert_eq!(world.get::<TextFont>(label).unwrap().font_size, 18.0);
        assert_eq!(
            world.get::<TextColor>(item).unwrap().0,
            Color::srgba(1.0, 1.0, 1.0, 1.0)
        );
    }

    #[test]
    fn background_alone_adds_no_bar_and_no_label() {
        let mut app = app();
        app.insert_resource(PickupNotificationLayout {
            background: Some(BACKGROUND),
            accent_bar: Some(PickupNotificationAccentBar {
                color: ACCENT,
                width: 0.0,
            }),
            ..default()
        });
        pick_up(&mut app, DefaultItem::Sand, 3);

        let entities = notifications(&mut app);
        assert_eq!(entities.len(), 1);
        let root_children = children(&app, entities[0]);
        assert_eq!(root_children.len(), 1);
        let body_children = children(&app, root_children[0]);
        assert_eq!(body_children.len(), 1);
        assert_eq!(text(&app, body_children[0]), line(DefaultItem::Sand, 3));

        let world = app.world_mut();
        let mut bars = world.query_filtered::<Entity, With<NotificationAccentBar>>();
        assert_eq!(bars.iter(world).count(), 0);
        let mut labels = world.query_filtered::<Entity, With<NotificationLabel>>();
        assert_eq!(labels.iter(world).count(), 0);
    }

    fn labeled_layout() -> PickupNotificationLayout {
        PickupNotificationLayout {
            label: Some(PickupNotificationLabel {
                text: "New item".to_string(),
                color: LABEL,
            }),
            ..default()
        }
    }

    /// Fonts of every text line on screen: item lines and labels.
    fn line_fonts(app: &mut App) -> Vec<TextFont> {
        let world = app.world_mut();
        let mut query = world.query_filtered::<&TextFont, With<Text>>();
        query.iter(world).cloned().collect()
    }

    #[test]
    fn notification_lines_take_the_weight_of_their_font_file() {
        let mut app = app();
        app.insert_resource(labeled_layout());
        pick_up(&mut app, DefaultItem::Dirt, 1);

        let world = app.world_mut();
        let mut query = world.query::<(&Text, Has<FontWeightFromFile>)>();
        let marked: Vec<bool> = query.iter(world).map(|(_, marked)| marked).collect();
        assert_eq!(marked, [true, true]);
    }

    #[test]
    fn default_fonts_keep_the_engine_default_font() {
        let mut app = app();
        app.insert_resource(labeled_layout());
        pick_up(&mut app, DefaultItem::Dirt, 1);

        assert_eq!(*app.world().resource::<UiFonts>(), UiFonts::default());
        let lines = line_fonts(&mut app);
        assert_eq!(lines.len(), 2);
        for font in lines {
            assert_eq!(font, TextFont::from_font_size(18.0));
            assert_eq!(font.font, Handle::<Font>::default());
        }
    }

    #[test]
    fn item_line_and_label_use_the_text_font() {
        let mut app = app();
        app.insert_resource(UiFonts::new(
            fonts::test_fonts::display(),
            fonts::test_fonts::text(),
        ));
        app.insert_resource(labeled_layout());
        pick_up(&mut app, DefaultItem::Dirt, 1);

        let lines = line_fonts(&mut app);
        assert_eq!(lines.len(), 2);
        for font in lines {
            assert_eq!(
                font,
                TextFont::from_font_size(18.0).with_font(fonts::test_fonts::text())
            );
        }
    }

    #[test]
    fn fonts_changed_at_runtime_update_visible_and_later_notifications() {
        let mut app = app();
        app.insert_resource(labeled_layout());
        pick_up(&mut app, DefaultItem::Dirt, 1);
        assert!(
            line_fonts(&mut app)
                .iter()
                .all(|font| font.font == Handle::<Font>::default())
        );

        app.insert_resource(UiFonts::uniform(fonts::test_fonts::other()));
        app.update();
        let visible = line_fonts(&mut app);
        assert_eq!(visible.len(), 2);
        assert!(
            visible
                .iter()
                .all(|font| font.font == fonts::test_fonts::other())
        );

        pick_up(&mut app, DefaultItem::Sand, 2);
        let all = line_fonts(&mut app);
        assert_eq!(all.len(), 4);
        for font in all {
            assert_eq!(
                font,
                TextFont::from_font_size(18.0).with_font(fonts::test_fonts::other())
            );
        }
    }
}
