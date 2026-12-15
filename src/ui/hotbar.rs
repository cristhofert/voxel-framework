//! Optional hotbar presentation and inventory content.

use crate::automation::AutomationId;
use crate::items::HotbarState;
use bevy::prelude::*;

mod content;
pub use content::{HotbarContentPlugin, HotbarPickupPulse, ItemIconPalette};

// ─── Hotbar UI ────────────────────────────────────────────────────────────────
//
// Gated on the `items` feature: presentation reads the shared HotbarState.

/// Visual configuration for the [`HotbarUiPlugin`] slot row.
///
/// Insert this resource before adding [`HotbarUiPlugin`] to customize the
/// hotbar. Visibility and slot count are consumed on `Startup`; rebuilding the
/// slot count at runtime is unsupported. Colors and sizing are read each frame.
///
/// # Default values
///
/// | Field            | Default                             |
/// |------------------|-------------------------------------|
/// | `visible`        | `true`                              |
/// | `slot_size`      | `50.0` px                           |
/// | `slot_gap`       | `4.0` px                            |
/// | `slot_color`     | `[0.15, 0.15, 0.15, 0.85]` (dark)  |
/// | `selected_color` | `[0.45, 0.45, 0.45, 0.95]` (light) |
#[derive(Resource, Debug, Clone)]
pub struct HotbarUiConfig {
    /// When `false`, the hotbar is not spawned. Use this to disable the hotbar
    /// entirely without removing [`HotbarUiPlugin`] from the app.
    pub visible: bool,
    /// Preferred square slot size in logical pixels; shrinks to fit the row.
    /// Content mode caps this at 50px; legacy mode preserves larger sizes.
    pub slot_size: f32,
    /// Horizontal gap between adjacent slot nodes in logical pixels.
    pub slot_gap: f32,
    /// RGBA background color applied to unselected hotbar slots in sRGB.
    pub slot_color: [f32; 4],
    /// RGBA background color applied to the currently selected slot in sRGB. Updated from [`HotbarState`] every frame.
    pub selected_color: [f32; 4],
}

impl Default for HotbarUiConfig {
    fn default() -> Self {
        Self {
            visible: true,
            slot_size: 50.0,
            slot_gap: 4.0,
            slot_color: [0.15, 0.15, 0.15, 0.85],
            selected_color: [0.45, 0.45, 0.45, 0.95],
        }
    }
}

/// Border and empty-slot styling for the [`HotbarUiPlugin`] slot row.
///
/// [`HotbarUiPlugin`] initializes this resource with defaults that reproduce
/// the look the hotbar always had; insert your own value (before or after the
/// plugin) to change it. The style is read every frame, so it can be changed at
/// runtime. It lives next to [`HotbarUiConfig`] instead of inside it so that
/// existing `HotbarUiConfig { .. }` literals keep compiling.
///
/// Widths are logical pixels. A width that is negative or not finite draws no
/// border, and a border never grows past half of the fitted slot size. Colors
/// are sRGB RGBA, like the fill colors in [`HotbarUiConfig`].
///
/// `empty_slot_alpha` multiplies the alpha of the fill and of the border of
/// slots known to be empty. Only [`HotbarContentPlugin`] knows what a slot
/// holds, so without it no slot is faded. The selected slot is never faded, so
/// the selection stays visible on an empty slot. Values are clamped to
/// `0.0..=1.0`; a value that is not finite fades nothing.
///
/// # Default values
///
/// | Field                   | Default                |
/// |-------------------------|------------------------|
/// | `border_width`          | `2.0` px               |
/// | `border_color`          | `[0.6, 0.6, 0.6, 0.6]` |
/// | `selected_border_width` | `2.0` px               |
/// | `selected_border_color` | `[0.6, 0.6, 0.6, 0.6]` |
/// | `empty_slot_alpha`      | `1.0` (no fading)      |
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .insert_resource(HotbarSlotStyle {
///         border_width: 1.0,
///         selected_border_width: 3.0,
///         selected_border_color: [1.0, 1.0, 1.0, 1.0],
///         empty_slot_alpha: 0.2,
///         ..Default::default()
///     })
///     .insert_resource(HotbarPickupPulse {
///         scale: 1.15,
///         duration: 0.2,
///     })
///     .add_plugins((
///         HotbarPlugin,
///         HotbarUiPlugin,
///         HotbarContentPlugin::<DefaultItem>::new(),
///     ));
/// ```
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct HotbarSlotStyle {
    /// Border width of unselected slots in logical pixels.
    pub border_width: f32,
    /// sRGB RGBA border color of unselected slots.
    pub border_color: [f32; 4],
    /// Border width of the selected slot in logical pixels.
    pub selected_border_width: f32,
    /// sRGB RGBA border color of the selected slot.
    pub selected_border_color: [f32; 4],
    /// Alpha multiplier for the fill and border of empty, unselected slots.
    pub empty_slot_alpha: f32,
}

impl Default for HotbarSlotStyle {
    fn default() -> Self {
        Self {
            border_width: 2.0,
            border_color: [0.6, 0.6, 0.6, 0.6],
            selected_border_width: 2.0,
            selected_border_color: [0.6, 0.6, 0.6, 0.6],
            empty_slot_alpha: 1.0,
        }
    }
}

impl HotbarSlotStyle {
    // Border width that is safe to hand to the layout: never negative or NaN.
    fn width(&self, selected: bool) -> f32 {
        let width = if selected {
            self.selected_border_width
        } else {
            self.border_width
        };
        if width.is_finite() {
            width.max(0.0)
        } else {
            0.0
        }
    }

    // Alpha multiplier for a slot: 1.0 unless it is an empty, unselected slot.
    fn fade(&self, selected: bool, empty: bool) -> f32 {
        if selected || !empty || !self.empty_slot_alpha.is_finite() {
            1.0
        } else {
            self.empty_slot_alpha.clamp(0.0, 1.0)
        }
    }

    fn border_color(&self, selected: bool, empty: bool) -> Color {
        let [r, g, b, a] = if selected {
            self.selected_border_color
        } else {
            self.border_color
        };
        Color::srgba(r, g, b, a * self.fade(selected, empty))
    }
}

/// Where [`HotbarUiPlugin`] places the hotbar on screen.
///
/// The hotbar is centred horizontally; `bottom` is the distance in logical
/// pixels from the bottom edge of the window to the bottom edge of the slot
/// row (the held-item label sits above the row and moves with it). The
/// default, `16.0`, is where the hotbar always was.
///
/// Insert the resource before or after the plugin; it is read every frame,
/// so changing it moves the hotbar on the next frame. It applies in both
/// [`HudMode`](crate::ui::HudMode)s: the visor arcs and leans the hotbar
/// around the bottom edge of the row wherever the row is placed. A negative
/// value counts as `0.0` and a value that is not finite as the default.
///
/// It is a resource of its own, not a field of [`HotbarUiConfig`], so that
/// existing `HotbarUiConfig { .. }` literals keep compiling.
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
///     // Raise the hotbar well above the bottom edge.
///     .insert_resource(HotbarPlacement::new(96.0));
/// ```
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct HotbarPlacement {
    bottom: f32,
}

impl HotbarPlacement {
    /// The default distance from the bottom edge, in logical pixels.
    pub const DEFAULT_BOTTOM: f32 = 16.0;

    /// The hotbar `bottom` logical pixels above the bottom edge of the window.
    pub fn new(bottom: f32) -> Self {
        Self { bottom }
    }

    /// The distance from the bottom edge as given, before it is made valid.
    pub fn bottom(&self) -> f32 {
        self.bottom
    }

    /// The distance the layout uses: never negative, the default when the
    /// given value is not finite.
    fn effective_bottom(&self) -> f32 {
        if self.bottom.is_finite() {
            self.bottom.max(0.0)
        } else {
            Self::DEFAULT_BOTTOM
        }
    }
}

impl Default for HotbarPlacement {
    fn default() -> Self {
        Self::new(Self::DEFAULT_BOTTOM)
    }
}

/// Marker for the hotbar root container.
#[derive(Component)]
struct HotbarUiRoot;

#[derive(Component)]
struct HotbarUiRow;

/// Marker for individual hotbar slot nodes. Holds the slot index.
#[derive(Component)]
struct HotbarSlot(usize);

/// Whether a slot's inventory entry is empty. Added and kept up to date by the
/// content extension; a slot without it is not known to be empty.
#[derive(Component)]
struct SlotContent {
    empty: bool,
}

fn spawn_hotbar_ui(
    mut commands: Commands,
    config: Res<HotbarUiConfig>,
    hotbar: Res<HotbarState>,
    content: Option<Res<content::ContentEnabled>>,
    style: Option<Res<HotbarSlotStyle>>,
    placement: Option<Res<HotbarPlacement>>,
) {
    if !config.visible {
        return;
    }
    let style = style.as_deref().cloned().unwrap_or_default();
    let size = if content.is_some() {
        config.slot_size.clamp(0.0, 50.0)
    } else {
        config.slot_size.max(0.0)
    };
    commands
        .spawn((
            HotbarUiRoot,
            crate::ui::VisorHudZone::Bottom,
            AutomationId::new("hotbar"),
            Node {
                width: percent(100),
                position_type: PositionType::Absolute,
                bottom: px(placement
                    .as_deref()
                    .copied()
                    .unwrap_or_default()
                    .effective_bottom()),
                padding: UiRect::horizontal(px(16)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                HotbarUiRow,
                Node {
                    width: percent(100),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    column_gap: px(config.slot_gap.max(0.0)),
                    ..default()
                },
            ))
            .with_children(|row| {
                for i in 0..hotbar.slot_count() {
                    let selected = i == hotbar.selected();
                    row.spawn((
                        HotbarSlot(i),
                        crate::ui::visor::VisorArcSlot {
                            index: i,
                            count: hotbar.slot_count(),
                        },
                        AutomationId::new(format!("hotbar.slot.{i}")),
                        Node {
                            width: px(size),
                            min_width: px(0),
                            aspect_ratio: Some(1.0),
                            flex_shrink: 1.0,
                            border: UiRect::all(px(style.width(selected))),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(slot_color(&config, selected, 1.0)),
                        BorderColor::all(style.border_color(selected, false)),
                    ));
                }
            });
        });
}

// Flex shrinking alone does not recompute the aspect-ratio-derived height.
fn fit_hotbar(
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    scale: Option<Res<bevy::ui::UiScale>>,
    config: Res<HotbarUiConfig>,
    content: Option<Res<content::ContentEnabled>>,
    mode: Option<Res<crate::ui::HudMode>>,
    mut slots: Query<&mut Node, With<HotbarSlot>>,
    mut rows: Query<&mut Node, (With<HotbarUiRow>, Without<HotbarSlot>)>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let scale = scale.map_or(1.0, |scale| scale.0).max(f32::EPSILON);
    let available = (window.width() / scale - 32.0).max(0.0);
    let count = slots.iter().count();
    let gaps = count.saturating_sub(1) as f32;
    let preferred = if content.is_some() {
        config.slot_size.clamp(0.0, 50.0)
    } else {
        config.slot_size.max(0.0)
    };
    let (size, gap) = match crate::ui::visor::visor_slot_gap(mode.as_deref()) {
        // The visor gap is in slot sizes: slots and gaps shrink together.
        Some(ratio) => {
            let size = (available / (count.max(1) as f32 + ratio * gaps)).clamp(0.0, preferred);
            (size, ratio * size)
        }
        None => {
            let gap = config.slot_gap.max(0.0).min(available / gaps.max(1.0));
            let size = ((available - gap * gaps) / count.max(1) as f32).clamp(0.0, preferred);
            (size, gap)
        }
    };
    for mut node in &mut slots {
        if node.width != px(size) || node.height != px(size) {
            node.width = px(size);
            node.height = px(size);
            node.flex_shrink = 0.0;
        }
    }
    for mut row in &mut rows {
        if row.column_gap != px(gap) {
            row.column_gap = px(gap);
        }
    }
}

// Moves the hotbar to the distance from the bottom edge that
// `HotbarPlacement` asks for.
fn place_hotbar(
    placement: Option<Res<HotbarPlacement>>,
    mut roots: Query<&mut Node, With<HotbarUiRoot>>,
) {
    let bottom = px(placement
        .as_deref()
        .copied()
        .unwrap_or_default()
        .effective_bottom());
    for mut root in &mut roots {
        if root.bottom != bottom {
            root.bottom = bottom;
        }
    }
}

pub(super) fn slot_color(config: &HotbarUiConfig, selected: bool, fade: f32) -> Color {
    let [r, g, b, a] = if selected {
        config.selected_color
    } else {
        config.slot_color
    };
    Color::srgba(r, g, b, a * fade)
}

// Applies selection, border style and empty-slot fading. Runs after
// `fit_hotbar` (borders are limited to half of the fitted size) and after the
// content extension has published which slots are empty.
fn update_hotbar_selection(
    hotbar: Res<HotbarState>,
    config: Res<HotbarUiConfig>,
    style: Option<Res<HotbarSlotStyle>>,
    mut slots: Query<(
        &HotbarSlot,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
        Option<&SlotContent>,
    )>,
) {
    let style = style.as_deref().cloned().unwrap_or_default();
    for (slot, mut node, mut bg, mut border_color, content) in &mut slots {
        let selected = slot.0 == hotbar.selected();
        let empty = content.is_some_and(|content| content.empty);
        let color = slot_color(&config, selected, style.fade(selected, empty));
        if bg.0 != color {
            bg.0 = color;
        }
        let color = BorderColor::all(style.border_color(selected, empty));
        if *border_color != color {
            *border_color = color;
        }
        // Until `fit_hotbar` has sized the slot there is no size to limit by.
        let limit = match (node.width, node.height) {
            (Val::Px(width), Val::Px(_)) => width / 2.0,
            _ => f32::INFINITY,
        };
        let border = UiRect::all(px(style.width(selected).min(limit)));
        if node.border != border {
            node.border = border;
        }
    }
}

/// Plugin that renders a horizontal hotbar at the bottom center of the screen.
///
/// Reads [`HotbarState`] on startup to determine the number of slots, spawns
/// one [`Node`] quad per slot, and reads selection in PostUpdate before UI layout.
/// It works without an inventory. Add [`HotbarContentPlugin<I>`] for item content.
///
/// Customize via [`HotbarUiConfig`] inserted before this plugin; move it up
/// with [`HotbarPlacement`]. Borders and
/// the alpha of empty slots come from [`HotbarSlotStyle`]; the optional pickup
/// reaction is [`HotbarPickupPulse`].
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::ui::{HotbarUiPlugin, HotbarUiConfig};
///
/// App::new()
///     .insert_resource(HotbarUiConfig {
///         slot_size: 64.0,
///         slot_gap: 6.0,
///         ..Default::default()
///     })
///     .add_plugins(HotbarUiPlugin);
/// ```
pub struct HotbarUiPlugin;

impl Plugin for HotbarUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HotbarUiConfig>();
        app.init_resource::<HotbarSlotStyle>();
        crate::ui::visor::register_visor(app);
        app.add_systems(Startup, spawn_hotbar_ui);
        app.add_systems(
            PostUpdate,
            (place_hotbar, fit_hotbar, update_hotbar_selection)
                .chain()
                .before(bevy::ui::UiSystems::Prepare),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fourteen_slots_reserve_horizontal_screen_margin() {
        let mut app = App::new();
        app.insert_resource(HotbarState::with_slots(14))
            .add_plugins(HotbarUiPlugin);
        app.update();
        let world = app.world_mut();
        let root = world
            .query_filtered::<&Node, With<HotbarUiRoot>>()
            .single(world)
            .unwrap();
        assert_eq!(root.padding.left, Val::Px(16.0));
        assert_eq!(root.padding.right, Val::Px(16.0));
        assert_eq!(world.query::<&HotbarSlot>().iter(world).count(), 14);
    }
    fn root_bottom(app: &mut App) -> Val {
        let world = app.world_mut();
        world
            .query_filtered::<&Node, With<HotbarUiRoot>>()
            .single(world)
            .unwrap()
            .bottom
    }

    #[test]
    fn placement_moves_the_hotbar_up_and_follows_runtime_changes() {
        let mut app = App::new();
        app.insert_resource(HotbarState::default())
            .add_plugins(HotbarUiPlugin);
        app.update();
        assert_eq!(root_bottom(&mut app), Val::Px(16.0), "the default margin");

        app.insert_resource(HotbarPlacement::new(120.0));
        app.update();
        assert_eq!(root_bottom(&mut app), Val::Px(120.0));

        // Values the layout cannot use fall back to the nearest valid one.
        app.insert_resource(HotbarPlacement::new(-5.0));
        app.update();
        assert_eq!(root_bottom(&mut app), Val::Px(0.0));
        app.insert_resource(HotbarPlacement::new(f32::NAN));
        app.update();
        assert_eq!(root_bottom(&mut app), Val::Px(16.0));
    }

    #[test]
    fn placement_inserted_before_startup_is_used_at_spawn() {
        let mut app = App::new();
        app.insert_resource(HotbarState::default())
            .insert_resource(HotbarPlacement::new(80.0))
            .add_plugins(HotbarUiPlugin);
        app.update();
        assert_eq!(root_bottom(&mut app), Val::Px(80.0));
        assert_eq!(HotbarPlacement::default().bottom(), 16.0);
    }

    #[test]
    fn the_hotbar_names_its_root_and_slots() {
        let mut app = App::new();
        app.insert_resource(HotbarState::with_slots(3))
            .add_plugins(HotbarUiPlugin);
        app.update();
        let world = app.world_mut();
        let mut query = world.query::<(
            &crate::automation::AutomationId,
            Has<HotbarUiRoot>,
            Option<&HotbarSlot>,
        )>();
        let mut ids: Vec<String> = query
            .iter(world)
            .map(|(id, root, slot)| {
                match (root, slot) {
                    (true, _) => assert_eq!(id.as_str(), "hotbar"),
                    (_, Some(slot)) => assert_eq!(id.as_str(), format!("hotbar.slot.{}", slot.0)),
                    _ => panic!("unexpected id {}", id.as_str()),
                }
                id.as_str().to_string()
            })
            .collect();
        ids.sort();
        assert_eq!(
            ids,
            ["hotbar", "hotbar.slot.0", "hotbar.slot.1", "hotbar.slot.2"]
        );
    }
    #[test]
    fn legacy_ui_needs_no_inventory_or_content_plugin() {
        let mut app = App::new();
        app.insert_resource(HotbarState::default())
            .add_plugins(HotbarUiPlugin);
        app.update();
        app.world_mut().resource_mut::<HotbarState>().select(8);
        app.update();
        let config = app.world().resource::<HotbarUiConfig>().clone();
        let world = app.world_mut();
        assert_eq!(world.query::<&HotbarSlot>().iter(world).count(), 9);
        for (slot, bg) in world.query::<(&HotbarSlot, &BackgroundColor)>().iter(world) {
            assert_eq!(bg.0, slot_color(&config, slot.0 == 8, 1.0));
        }
        assert_eq!(world.query::<&Text>().iter(world).count(), 0);
    }
    #[test]
    fn fourteen_slots_resize_both_dimensions_and_respect_ui_scale() {
        let mut app = App::new();
        app.insert_resource(HotbarState::with_slots(14))
            .insert_resource(bevy::ui::UiScale(1.0))
            .add_plugins(HotbarUiPlugin);
        let window = app
            .world_mut()
            .spawn((
                Window {
                    resolution: (600, 600).into(),
                    ..default()
                },
                bevy::window::PrimaryWindow,
            ))
            .id();
        for (width, scale) in [(600, 1.0), (800, 1.0), (1280, 1.0), (1920, 1.0), (800, 2.0)] {
            app.world_mut()
                .get_mut::<Window>(window)
                .unwrap()
                .resolution
                .set(width as f32, 600.0);
            app.world_mut().resource_mut::<bevy::ui::UiScale>().0 = scale;
            app.update();
            let expected = ((width as f32 / scale - 32.0 - 13.0 * 4.0) / 14.0).min(50.0);
            let world = app.world_mut();
            for node in world
                .query_filtered::<&Node, With<HotbarSlot>>()
                .iter(world)
            {
                assert_eq!(node.width, px(expected));
                assert_eq!(node.height, px(expected));
            }
        }
    }

    #[test]
    fn the_hotbar_is_the_bottom_visor_zone_and_its_slots_follow_the_arc() {
        let mut app = App::new();
        app.insert_resource(HotbarState::with_slots(3))
            .add_plugins(HotbarUiPlugin);
        app.update();
        let world = app.world_mut();
        let zone = world
            .query_filtered::<&crate::ui::VisorHudZone, With<HotbarUiRoot>>()
            .single(world)
            .unwrap();
        assert_eq!(*zone, crate::ui::VisorHudZone::Bottom);
        let mut arcs: Vec<_> = world
            .query::<(&HotbarSlot, &crate::ui::visor::VisorArcSlot)>()
            .iter(world)
            .map(|(slot, arc)| (slot.0, arc.index, arc.count))
            .collect();
        arcs.sort();
        assert_eq!(arcs, vec![(0, 0, 3), (1, 1, 3), (2, 2, 3)]);
        assert_eq!(
            *world.resource::<crate::ui::HudMode>(),
            crate::ui::HudMode::Flat
        );
    }

    #[test]
    fn the_visor_slot_gap_is_in_slot_sizes_and_still_fits() {
        let mut app = App::new();
        app.insert_resource(HotbarState::with_slots(9))
            .insert_resource(crate::ui::HudMode::Visor(crate::ui::VisorHudConfig {
                slot_gap: Some(0.2),
                ..default()
            }))
            .add_plugins(HotbarUiPlugin);
        let window = app
            .world_mut()
            .spawn((
                Window {
                    resolution: (1280, 720).into(),
                    ..default()
                },
                bevy::window::PrimaryWindow,
            ))
            .id();
        let gap_and_size = |app: &mut App| {
            let world = app.world_mut();
            let row = world
                .query_filtered::<&Node, With<HotbarUiRow>>()
                .single(world)
                .unwrap()
                .column_gap;
            let slot = world
                .query_filtered::<&Node, With<HotbarSlot>>()
                .iter(world)
                .next()
                .unwrap()
                .width;
            (row, slot)
        };
        app.update();
        assert_eq!(gap_and_size(&mut app), (px(10.0), px(50.0)));
        // A narrow window shrinks slot and gap together: 9 s + 8 × 0.2 s = 268.
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(300.0, 600.0);
        app.update();
        let size = 268.0 / (9.0 + 0.2 * 8.0);
        assert_eq!(gap_and_size(&mut app), (px(size * 0.2), px(size)));
        // Back to the flat mode: the pixel gap of the configuration.
        app.insert_resource(crate::ui::HudMode::Flat);
        app.update();
        assert_eq!(gap_and_size(&mut app).0, px(4.0));
    }

    const BORDER: [f32; 4] = [0.1, 0.2, 0.3, 0.4];
    const SELECTED_BORDER: [f32; 4] = [0.9, 0.8, 0.7, 1.0];

    fn styled_app(style: HotbarSlotStyle) -> App {
        let mut app = App::new();
        app.insert_resource(HotbarState::with_slots(3))
            .insert_resource(style)
            .add_plugins(HotbarUiPlugin);
        app
    }

    // (border, border color, fill) of every slot, by slot index.
    fn slots(app: &mut App) -> Vec<(UiRect, BorderColor, Color)> {
        let world = app.world_mut();
        let mut slots: Vec<_> = world
            .query::<(&HotbarSlot, &Node, &BorderColor, &BackgroundColor)>()
            .iter(world)
            .map(|(slot, node, border, bg)| (slot.0, node.border, *border, bg.0))
            .collect();
        slots.sort_by_key(|slot| slot.0);
        slots
            .into_iter()
            .map(|(_, border, color, bg)| (border, color, bg))
            .collect()
    }

    fn color([r, g, b, a]: [f32; 4]) -> BorderColor {
        BorderColor::all(Color::srgba(r, g, b, a))
    }

    #[test]
    fn default_style_keeps_the_historical_borders_and_fills() {
        assert_eq!(
            HotbarSlotStyle::default(),
            HotbarSlotStyle {
                border_width: 2.0,
                border_color: [0.6, 0.6, 0.6, 0.6],
                selected_border_width: 2.0,
                selected_border_color: [0.6, 0.6, 0.6, 0.6],
                empty_slot_alpha: 1.0,
            }
        );
        let mut app = App::new();
        app.insert_resource(HotbarState::with_slots(3))
            .add_plugins(HotbarUiPlugin);
        assert_eq!(
            *app.world().resource::<HotbarSlotStyle>(),
            HotbarSlotStyle::default()
        );
        for _ in 0..2 {
            app.update();
            let slots = slots(&mut app);
            assert_eq!(slots.len(), 3);
            for (index, (border, border_color, bg)) in slots.into_iter().enumerate() {
                assert_eq!(border, UiRect::all(Val::Px(2.0)));
                assert_eq!(
                    border_color,
                    BorderColor::all(Color::srgba(0.6, 0.6, 0.6, 0.6))
                );
                let expected = if index == 0 {
                    Color::srgba(0.45, 0.45, 0.45, 0.95)
                } else {
                    Color::srgba(0.15, 0.15, 0.15, 0.85)
                };
                assert_eq!(bg, expected);
            }
        }
    }

    #[test]
    fn configured_borders_distinguish_the_selected_slot_and_follow_it() {
        let mut app = styled_app(HotbarSlotStyle {
            border_width: 1.0,
            border_color: BORDER,
            selected_border_width: 4.0,
            selected_border_color: SELECTED_BORDER,
            ..default()
        });
        let normal = (UiRect::all(Val::Px(1.0)), color(BORDER));
        let selected = (UiRect::all(Val::Px(4.0)), color(SELECTED_BORDER));
        let borders = |app: &mut App| -> Vec<(UiRect, BorderColor)> {
            slots(app)
                .into_iter()
                .map(|(border, color, _)| (border, color))
                .collect()
        };
        app.update();
        assert_eq!(borders(&mut app), vec![selected, normal, normal]);
        app.world_mut().resource_mut::<HotbarState>().select(2);
        app.update();
        assert_eq!(borders(&mut app), vec![normal, normal, selected]);
        // The style is read every frame.
        app.world_mut()
            .resource_mut::<HotbarSlotStyle>()
            .border_width = 3.0;
        app.update();
        assert_eq!(borders(&mut app)[0].0, UiRect::all(Val::Px(3.0)));
        assert_eq!(borders(&mut app)[2], selected);
    }

    #[test]
    fn negative_or_non_finite_border_widths_draw_no_border() {
        for width in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -3.0] {
            let mut app = styled_app(HotbarSlotStyle {
                border_width: width,
                selected_border_width: width,
                ..default()
            });
            // Checked at spawn and again after a styling pass.
            for _ in 0..2 {
                app.update();
                for (border, _, _) in slots(&mut app) {
                    assert_eq!(border, UiRect::all(Val::Px(0.0)), "width {width}");
                }
            }
        }
    }

    #[test]
    fn borders_never_exceed_half_of_the_fitted_slot() {
        let mut app = styled_app(HotbarSlotStyle {
            border_width: 30.0,
            selected_border_width: 40.0,
            ..default()
        });
        let window = app
            .world_mut()
            .spawn((
                Window {
                    resolution: (132, 600).into(),
                    ..default()
                },
                bevy::window::PrimaryWindow,
            ))
            .id();
        app.update();
        // 132 - 32 of margin - two 4px gaps leaves 92 for three slots.
        let size = (132.0_f32 - 32.0 - 2.0 * 4.0) / 3.0;
        let world = app.world_mut();
        for node in world
            .query_filtered::<&Node, With<HotbarSlot>>()
            .iter(world)
        {
            assert_eq!(node.width, px(size));
            assert_eq!(node.border, UiRect::all(px(size / 2.0)));
        }
        // A wide window fits the preferred 50px, so the widths apply unclamped.
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(800.0, 600.0);
        app.update();
        let slots = slots(&mut app);
        assert_eq!(slots[0].0, UiRect::all(Val::Px(25.0)));
        assert_eq!(slots[1].0, UiRect::all(Val::Px(25.0)));
    }

    #[test]
    fn slot_style_resource_is_optional() {
        let mut app = styled_app(HotbarSlotStyle {
            border_width: 7.0,
            selected_border_width: 7.0,
            border_color: BORDER,
            selected_border_color: BORDER,
            ..default()
        });
        // Removed before Startup: slots spawn with the defaults.
        app.world_mut().remove_resource::<HotbarSlotStyle>();
        app.update();
        app.update();
        for (border, border_color, _) in slots(&mut app) {
            assert_eq!(border, UiRect::all(Val::Px(2.0)));
            assert_eq!(border_color, color([0.6, 0.6, 0.6, 0.6]));
        }
        // Inserted later: picked up on the next frame.
        app.insert_resource(HotbarSlotStyle {
            border_width: 5.0,
            ..default()
        });
        app.update();
        assert_eq!(slots(&mut app)[1].0, UiRect::all(Val::Px(5.0)));
    }

    #[test]
    fn slots_without_inventory_content_are_never_faded() {
        let mut app = styled_app(HotbarSlotStyle {
            empty_slot_alpha: 0.1,
            ..default()
        });
        app.update();
        app.update();
        let slots = slots(&mut app);
        assert_eq!(slots[1].1, color([0.6, 0.6, 0.6, 0.6]));
        assert_eq!(slots[1].2, Color::srgba(0.15, 0.15, 0.15, 0.85));
    }
}
