//! Opt-in perspective ("visor") presentation of the HUD.
//!
//! See [`HudMode`] for the overview.

use bevy::math::{Affine2, Mat2};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, ComputedUiRenderTargetInfo, UiGlobalTransform, UiSystems};
use bevy::window::PrimaryWindow;
use serde::{Deserialize, Serialize};

use crate::settings::{CustomSettings, RegisterSettingExt, SettingDef};

/// Which presentation the HUD is drawn with.
///
/// The framework reads this resource every frame, so inserting or changing
/// it takes effect on the next frame without rebuilding the HUD. Without the
/// resource, or with [`HudMode::Flat`], the HUD is drawn exactly as it always
/// was.
///
/// [`HudMode::Visor`] draws the HUD in perspective, as if projected on the
/// inside of a helmet visor. It is purely presentational: it changes where
/// and how HUD elements are drawn, never which elements exist, the slot
/// count or how a slot is selected. Pointer hit-testing follows the drawing,
/// because Bevy tests the pointer against the same transforms. The visor
/// mode needs no plugin of its own: the plugins that draw the HUD
/// ([`HotbarUiPlugin`](crate::ui::HotbarUiPlugin),
/// [`VoxelHudPlugin`](crate::ui::VoxelHudPlugin) and
/// `PickupNotificationPlugin`) apply it.
///
/// The HUD is split in three zones, each with its own transform:
///
/// - **Bottom**: the hotbar with its held-item label. It is bent into an arc
///   by [`VisorHudConfig::hotbar_curve`] and then leaned around the bottom
///   edge of the slot row by [`VisorHudConfig::hotbar_tilt_deg`].
/// - **Left** and **Right**: retained HUD elements on the left or right
///   [`HudAnchor`](crate::ui::HudAnchor)s and the pickup notifications when
///   anchored to a side. They are turned towards the centre of the view by
///   [`VisorHudConfig::side_tilt_deg`] around the screen border, the right
///   side mirroring the left.
///
/// Elements on the centre anchors, the crosshair and the menus stay flat. A
/// game puts its own UI panel in a zone with the [`VisorHudZone`] component.
///
/// Both types are plain `serde` data (missing fields take their defaults), so
/// a game can keep the mode in its own data files and insert it; the
/// framework reads no file for it. To let the player change a parameter, see
/// [`RegisterVisorSettingExt::register_visor_setting`].
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(VoxelPlugin::<DefaultVoxel>::new())
///     .insert_resource(HudMode::Visor(VisorHudConfig {
///         hotbar_curve: -0.5,
///         slot_gap: Some(0.12),
///         side_tilt_deg: 16.0,
///         ..default()
///     }));
/// ```
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub enum HudMode {
    /// The flat 2D HUD. The default.
    #[default]
    Flat,
    /// The HUD drawn in perspective with this configuration.
    Visor(VisorHudConfig),
}

impl HudMode {
    /// The visor configuration in effect, clamped to the documented ranges,
    /// or `None` in flat mode.
    pub fn visor(&self) -> Option<VisorHudConfig> {
        match self {
            Self::Flat => None,
            Self::Visor(config) => Some(config.clamped()),
        }
    }
}

/// Parameters of [`HudMode::Visor`].
///
/// Lengths are relative to the slot size or to the viewport, so the look is
/// the same at any resolution. [`VisorHudConfig::default`] draws exactly
/// like the flat mode. Values outside a range are moved to the nearest limit,
/// and values that are not finite count as the default (see
/// [`VisorHudConfig::clamped`]).
///
/// | Field | Unit | Range | Default | Effect |
/// |---|---|---|---|---|
/// | `hotbar_tilt_deg` | degrees | −30 to 60 | `0` | Leans the hotbar and its label back (positive) or forward (negative) around the bottom edge of the slot row |
/// | `hotbar_curve` | slot sizes | −1 to 1 | `0` | Bends the hotbar into an arc: positive raises the ends, negative lowers them |
/// | `slot_gap` | slot sizes | 0 to 0.4 | `None` | Space between hotbar slots; `None` keeps [`HotbarUiConfig::slot_gap`](crate::ui::HotbarUiConfig::slot_gap) |
/// | `side_tilt_deg` | degrees | 0 to 45 | `0` | Turns left and right panels towards the centre of the view |
/// | `perspective` | viewport widths | 0.5 to 3 | `1` | Distance of the virtual eye; smaller values exaggerate the tilts |
/// | `panel_backdrop_alpha` | alpha | 0 to 0.5 | `None` | Opacity of side-panel backgrounds; `None` keeps each panel's own colour |
///
/// A "side-panel background" is the background colour of a left or right
/// zone root and of its direct children (a retained HUD element, a pickup
/// notification) when that colour is not fully transparent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisorHudConfig {
    /// Lean of the hotbar in degrees, around the bottom edge of the slot row.
    /// Positive leans the top away from the eye, negative towards it.
    pub hotbar_tilt_deg: f32,
    /// Arc of the hotbar in slot sizes. Each slot, at a position `d` from
    /// `-1` (first) to `1` (last), is raised by `hotbar_curve × slot size ×
    /// d²` and turned to stay tangent to that parabola.
    pub hotbar_curve: f32,
    /// Space between hotbar slots in slot sizes, or `None` for the pixel gap
    /// of [`HotbarUiConfig`](crate::ui::HotbarUiConfig).
    pub slot_gap: Option<f32>,
    /// Turn of the side panels in degrees around the screen border: the outer
    /// edge stays on the border and the inner edge recedes.
    pub side_tilt_deg: f32,
    /// Distance of the virtual eye from the screen, in viewport widths.
    pub perspective: f32,
    /// Alpha of side-panel backgrounds, or `None` to keep their own colour.
    pub panel_backdrop_alpha: Option<f32>,
}

impl Default for VisorHudConfig {
    fn default() -> Self {
        Self {
            hotbar_tilt_deg: 0.0,
            hotbar_curve: 0.0,
            slot_gap: None,
            side_tilt_deg: 0.0,
            perspective: 1.0,
            panel_backdrop_alpha: None,
        }
    }
}

impl VisorHudConfig {
    /// This configuration with every field moved into its range, and fields
    /// that are not finite replaced by their default. A `slot_gap` or
    /// `panel_backdrop_alpha` that is not finite becomes `None`.
    pub fn clamped(&self) -> Self {
        let clamp = |param: VisorHudParam, value: f32, default: f32| {
            let (min, max) = param.range();
            if value.is_finite() {
                value.clamp(min, max)
            } else {
                default
            }
        };
        let optional = |param: VisorHudParam, value: Option<f32>| {
            let (min, max) = param.range();
            value.filter(|v| v.is_finite()).map(|v| v.clamp(min, max))
        };
        let default = Self::default();
        Self {
            hotbar_tilt_deg: clamp(
                VisorHudParam::HotbarTiltDeg,
                self.hotbar_tilt_deg,
                default.hotbar_tilt_deg,
            ),
            hotbar_curve: clamp(
                VisorHudParam::HotbarCurve,
                self.hotbar_curve,
                default.hotbar_curve,
            ),
            slot_gap: optional(VisorHudParam::SlotGap, self.slot_gap),
            side_tilt_deg: clamp(
                VisorHudParam::SideTiltDeg,
                self.side_tilt_deg,
                default.side_tilt_deg,
            ),
            perspective: clamp(
                VisorHudParam::Perspective,
                self.perspective,
                default.perspective,
            ),
            panel_backdrop_alpha: optional(
                VisorHudParam::PanelBackdropAlpha,
                self.panel_backdrop_alpha,
            ),
        }
    }

    /// Whether the (clamped) configuration moves or turns anything.
    fn has_geometry(&self) -> bool {
        self.hotbar_tilt_deg != 0.0 || self.hotbar_curve != 0.0 || self.side_tilt_deg != 0.0
    }

    /// The value of one parameter.
    pub fn get(&self, param: VisorHudParam) -> Option<f32> {
        match param {
            VisorHudParam::HotbarTiltDeg => Some(self.hotbar_tilt_deg),
            VisorHudParam::HotbarCurve => Some(self.hotbar_curve),
            VisorHudParam::SlotGap => self.slot_gap,
            VisorHudParam::SideTiltDeg => Some(self.side_tilt_deg),
            VisorHudParam::Perspective => Some(self.perspective),
            VisorHudParam::PanelBackdropAlpha => self.panel_backdrop_alpha,
        }
    }

    /// Sets one parameter. The value is clamped when the configuration is
    /// used, not here.
    pub fn set(&mut self, param: VisorHudParam, value: f32) {
        match param {
            VisorHudParam::HotbarTiltDeg => self.hotbar_tilt_deg = value,
            VisorHudParam::HotbarCurve => self.hotbar_curve = value,
            VisorHudParam::SlotGap => self.slot_gap = Some(value),
            VisorHudParam::SideTiltDeg => self.side_tilt_deg = value,
            VisorHudParam::Perspective => self.perspective = value,
            VisorHudParam::PanelBackdropAlpha => self.panel_backdrop_alpha = Some(value),
        }
    }
}

/// One numeric parameter of [`VisorHudConfig`], to expose as a player
/// setting with [`RegisterVisorSettingExt::register_visor_setting`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum VisorHudParam {
    /// [`VisorHudConfig::hotbar_tilt_deg`].
    HotbarTiltDeg,
    /// [`VisorHudConfig::hotbar_curve`].
    HotbarCurve,
    /// [`VisorHudConfig::slot_gap`].
    SlotGap,
    /// [`VisorHudConfig::side_tilt_deg`].
    SideTiltDeg,
    /// [`VisorHudConfig::perspective`].
    Perspective,
    /// [`VisorHudConfig::panel_backdrop_alpha`].
    PanelBackdropAlpha,
}

impl VisorHudParam {
    /// The `(min, max)` range of the parameter.
    pub fn range(self) -> (f32, f32) {
        match self {
            Self::HotbarTiltDeg => (-30.0, 60.0),
            Self::HotbarCurve => (-1.0, 1.0),
            Self::SlotGap => (0.0, 0.4),
            Self::SideTiltDeg => (0.0, 45.0),
            Self::Perspective => (0.5, 3.0),
            Self::PanelBackdropAlpha => (0.0, 0.5),
        }
    }
}

/// Puts a UI node, with everything below it, in a zone of the visor HUD.
///
/// The framework tags its own HUD with it; a game tags its own panel (a chat,
/// a list of effects) so that [`HudMode::Visor`] turns it with the rest. The
/// node keeps its layout; only its drawing and hit-testing change. Zones do
/// not nest: do not tag a node inside another tagged node. In
/// [`HudMode::Flat`] the component does nothing.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VisorHudZone {
    /// Bottom centre. Leaned around the bottom edge of the tagged node by
    /// [`VisorHudConfig::hotbar_tilt_deg`].
    Bottom,
    /// Left edge. Turned around the left screen border.
    Left,
    /// Right edge. Turned around the right screen border.
    Right,
}

/// The zone of content anchored at `anchor`: left and right anchors are side
/// zones, centre ones stay flat.
pub(crate) fn side_zone(anchor: crate::ui::HudAnchor) -> Option<VisorHudZone> {
    use crate::ui::HudAnchor;
    match anchor {
        HudAnchor::TopLeft | HudAnchor::CenterLeft | HudAnchor::BottomLeft => {
            Some(VisorHudZone::Left)
        }
        HudAnchor::TopRight | HudAnchor::CenterRight | HudAnchor::BottomRight => {
            Some(VisorHudZone::Right)
        }
        HudAnchor::TopCenter | HudAnchor::Center | HudAnchor::BottomCenter => None,
    }
}

/// A hotbar slot that follows the arc of [`VisorHudConfig::hotbar_curve`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VisorArcSlot {
    pub(crate) index: usize,
    pub(crate) count: usize,
}

/// The colour a side-panel node has of its own while the visor replaces its
/// alpha, and the colour the visor last wrote.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct VisorBackdrop {
    own: Color,
    written: Color,
}

/// Player settings bound to visor parameters.
#[derive(Resource, Debug, Clone, Default)]
struct VisorSettingBindings(Vec<(String, VisorHudParam)>);

/// Adds [`register_visor_setting`](Self::register_visor_setting) to [`App`].
pub trait RegisterVisorSettingExt {
    /// Lets the player change one visor parameter from the settings menu.
    ///
    /// Registers `def` as an ordinary game setting (see
    /// [`RegisterSettingExt::register_setting`]), so `SettingsPlugin` shows it
    /// and saves it with the other game settings, and copies its value into
    /// the [`HudMode::Visor`] configuration whenever it changes, including
    /// when the saved value is loaded at startup. The value is clamped to
    /// [`VisorHudParam::range`]. In [`HudMode::Flat`] nothing is changed: the
    /// game decides the mode. A toggle setting is ignored.
    ///
    /// ```rust,no_run
    /// use bevy::prelude::*;
    /// use voxel_framework::prelude::*;
    ///
    /// let (min, max) = VisorHudParam::SideTiltDeg.range();
    /// App::new()
    ///     .insert_resource(HudMode::Visor(VisorHudConfig::default()))
    ///     .register_visor_setting(
    ///         VisorHudParam::SideTiltDeg,
    ///         SettingDef::stepper("visor.side_tilt", "Visor side tilt", min, max, 2.0, 0.0),
    ///     );
    /// ```
    fn register_visor_setting(&mut self, param: VisorHudParam, def: SettingDef) -> &mut Self;
}

impl RegisterVisorSettingExt for App {
    fn register_visor_setting(&mut self, param: VisorHudParam, def: SettingDef) -> &mut Self {
        let key = def.key().to_string();
        self.register_setting(def);
        register_visor(self);
        let mut bindings = self
            .world_mut()
            .get_resource_or_insert_with(VisorSettingBindings::default);
        bindings.0.retain(|(known, _)| *known != key);
        bindings.0.push((key, param));
        if !self.world().contains_resource::<VisorSettingsWired>() {
            self.insert_resource(VisorSettingsWired);
            self.add_systems(Update, apply_visor_settings);
        }
        self
    }
}

#[derive(Resource)]
struct VisorSettingsWired;

#[derive(Resource)]
struct VisorRegistered;

/// Adds the visor systems once, whichever HUD plugin asks first.
pub(crate) fn register_visor(app: &mut App) {
    if app.world().contains_resource::<VisorRegistered>() {
        return;
    }
    app.insert_resource(VisorRegistered)
        .init_resource::<HudMode>()
        .add_plugins(crate::ui::visor_smoothing::VisorSmoothingPlugin)
        .add_systems(
            PostUpdate,
            (apply_visor_transforms, apply_visor_backdrops).in_set(UiSystems::PostLayout),
        );
}

fn apply_visor_settings(
    settings: Option<Res<CustomSettings>>,
    bindings: Res<VisorSettingBindings>,
    mut mode: ResMut<HudMode>,
) {
    let Some(settings) = settings else {
        return;
    };
    // `mode.is_changed()` covers a switch to the visor mode after the
    // settings were loaded.
    if !settings.is_changed() && !mode.is_changed() {
        return;
    }
    let HudMode::Visor(config) = *mode else {
        return;
    };
    let mut next = config;
    for (key, param) in &bindings.0 {
        if let Some(value) = settings.number(key) {
            next.set(*param, value);
        }
    }
    let next = HudMode::Visor(next);
    if *mode != next {
        *mode = next;
    }
}

/// The visor gap of the hotbar in slot sizes, when the visor mode sets one.
#[cfg(any(feature = "items", test))]
pub(crate) fn visor_slot_gap(mode: Option<&HudMode>) -> Option<f32> {
    mode.and_then(HudMode::visor)
        .and_then(|config| config.slot_gap)
}

/// Exact projective map of one zone, in physical pixels with y down.
#[derive(Debug, Clone, Copy)]
struct ZoneMap {
    zone: VisorHudZone,
    /// Viewport size.
    viewport: Vec2,
    /// Eye distance.
    eye: f32,
    /// Tilt angle in radians (hotbar tilt or side tilt).
    angle: f32,
    /// Bottom edge of the bottom zone.
    pivot_y: f32,
}

impl ZoneMap {
    fn project(&self, x: f32, y: f32, z: f32) -> Vec2 {
        let centre = self.viewport * 0.5;
        // Keep the point in front of the eye whatever the input.
        let scale = self.eye / (self.eye + z).max(1.0);
        Vec2::new(
            centre.x + (x - centre.x) * scale,
            centre.y + (y - centre.y) * scale,
        )
    }

    fn apply(&self, p: Vec2) -> Vec2 {
        let (sin, cos) = self.angle.sin_cos();
        match self.zone {
            VisorHudZone::Bottom => {
                let h = self.pivot_y - p.y;
                self.project(p.x, self.pivot_y - h * cos, h * sin)
            }
            VisorHudZone::Left => self.project(p.x * cos, p.y, p.x * sin),
            VisorHudZone::Right => {
                let u = self.viewport.x - p.x;
                self.project(self.viewport.x - u * cos, p.y, u * sin)
            }
        }
    }
}

/// Rigid motion of one hotbar slot along the arc: about the slot centre.
#[derive(Debug, Clone, Copy)]
struct Arc {
    centre: Vec2,
    offset: Vec2,
    rotation: Mat2,
}

impl Arc {
    fn apply(&self, p: Vec2) -> Vec2 {
        self.centre + self.offset + self.rotation * (p - self.centre)
    }
}

/// The arc of slot `index` of `count`, `curve` slot sizes deep.
fn slot_arc(
    index: usize,
    count: usize,
    curve: f32,
    centre: Vec2,
    size: f32,
    half_span: f32,
) -> Arc {
    let d = if count > 1 {
        2.0 * index as f32 / (count - 1) as f32 - 1.0
    } else {
        0.0
    };
    // y grows downwards: a positive curve raises the ends.
    let offset = Vec2::new(0.0, -curve * size * d * d);
    let slope = if half_span > 0.0 {
        -2.0 * curve * size * d / half_span
    } else {
        0.0
    };
    Arc {
        centre,
        offset,
        rotation: Mat2::from_angle(slope.atan()),
    }
}

/// The local affine approximation of `map` at `centre`, applied to the flat
/// global transform `flat`.
fn approximate(map: impl Fn(Vec2) -> Vec2, flat: Affine2) -> Affine2 {
    let c = flat.translation;
    let dx = (map(c + Vec2::X) - map(c - Vec2::X)) * 0.5;
    let dy = (map(c + Vec2::Y) - map(c - Vec2::Y)) * 0.5;
    let jacobian = Mat2::from_cols(dx, dy);
    Affine2::from_mat2_translation(jacobian * flat.matrix2, map(c))
}

fn viewport_size(
    target: Option<&ComputedUiRenderTargetInfo>,
    window: Option<&Window>,
) -> Option<Vec2> {
    let size = target
        .map(|target| target.physical_size().as_vec2())
        .filter(|size| size.x > 0.0 && size.y > 0.0)
        .or_else(|| window.map(|window| window.physical_size().as_vec2()))?;
    (size.x > 0.0 && size.y > 0.0).then_some(size)
}

// Replaces the global transform of every node of a zone by the local affine
// approximation of the zone's projective map. `ui_layout_system` rewrites
// every global transform from scratch each frame, so nothing accumulates.
fn apply_visor_transforms(
    mode: Option<Res<HudMode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    zones: Query<(Entity, &VisorHudZone)>,
    children: Query<&Children>,
    arc_slots: Query<&VisorArcSlot>,
    mut drawn_nodes: Option<ResMut<crate::ui::visor_smoothing::VisorDrawnNodes>>,
    mut nodes: ZoneNodes,
) {
    let mut drawn = Vec::new();
    let config = mode.as_deref().and_then(HudMode::visor);
    if let Some(config) = config.filter(VisorHudConfig::has_geometry) {
        transform_zones(
            &config,
            windows.single().ok(),
            &zones,
            &children,
            &arc_slots,
            &mut nodes,
            &mut drawn,
        );
    }
    // The extraction smooths the edges of exactly these nodes.
    if let Some(set) = drawn_nodes.as_deref_mut()
        && (!drawn.is_empty() || !set.0.is_empty())
    {
        set.0.clear();
        set.0.extend(drawn);
    }
}

type ZoneNodes<'w, 's> = Query<
    'w,
    's,
    (
        &'static ComputedNode,
        &'static mut UiGlobalTransform,
        Option<&'static ComputedUiRenderTargetInfo>,
    ),
>;

fn transform_zones(
    config: &VisorHudConfig,
    window: Option<&Window>,
    zones: &Query<(Entity, &VisorHudZone)>,
    children: &Query<&Children>,
    arc_slots: &Query<&VisorArcSlot>,
    nodes: &mut ZoneNodes,
    drawn: &mut Vec<Entity>,
) {
    for (root, zone) in zones {
        let Ok((root_node, root_transform, target)) = nodes.get(root) else {
            continue;
        };
        let Some(viewport) = viewport_size(target, window) else {
            continue;
        };
        let angle = match zone {
            VisorHudZone::Bottom => config.hotbar_tilt_deg,
            VisorHudZone::Left | VisorHudZone::Right => config.side_tilt_deg,
        }
        .to_radians();
        let map = ZoneMap {
            zone: *zone,
            viewport,
            eye: config.perspective * viewport.x,
            angle,
            pivot_y: root_transform.translation.y + root_node.size.y * 0.5,
        };

        // Every node of the zone, with the slot it belongs to.
        let mut entities = Vec::new();
        let mut stack = vec![(root, None::<Entity>)];
        while let Some((entity, slot)) = stack.pop() {
            let slot = if arc_slots.contains(entity) {
                Some(entity)
            } else {
                slot
            };
            entities.push((entity, slot));
            if let Ok(kids) = children.get(entity) {
                stack.extend(kids.iter().map(|kid| (kid, slot)));
            }
        }

        // The arc of each slot, from the flat slot positions.
        let mut arcs: Vec<(Entity, Arc)> = Vec::new();
        if *zone == VisorHudZone::Bottom && config.hotbar_curve != 0.0 {
            let slots: Vec<(Entity, VisorArcSlot, Vec2, f32)> = entities
                .iter()
                .filter_map(|(entity, _)| {
                    let slot = arc_slots.get(*entity).ok()?;
                    let (node, transform, _) = nodes.get(*entity).ok()?;
                    Some((*entity, *slot, transform.translation, node.size.x))
                })
                .collect();
            let first = slots.iter().find(|(_, slot, ..)| slot.index == 0);
            let last = slots
                .iter()
                .find(|(_, slot, ..)| slot.index + 1 == slot.count);
            let half_span = match (first, last) {
                (Some(first), Some(last)) => (last.2 - first.2).length() * 0.5,
                _ => 0.0,
            };
            for (entity, slot, centre, size) in slots {
                arcs.push((
                    entity,
                    slot_arc(
                        slot.index,
                        slot.count,
                        config.hotbar_curve,
                        centre,
                        size,
                        half_span,
                    ),
                ));
            }
        }

        for (entity, slot) in entities {
            let arc = slot.and_then(|slot| {
                arcs.iter()
                    .find(|(known, _)| *known == slot)
                    .map(|(_, arc)| *arc)
            });
            let Ok((_, mut transform, _)) = nodes.get_mut(entity) else {
                continue;
            };
            let flat = **transform;
            let projected = match arc {
                Some(arc) => approximate(|p| map.apply(arc.apply(p)), flat),
                None => approximate(|p| map.apply(p), flat),
            };
            if crate::ui::visor_smoothing::is_turned_or_scaled(&projected) {
                drawn.push(entity);
            }
            *transform = projected.into();
        }
    }
}

// Replaces the alpha of side-panel backgrounds while the visor sets one, and
// gives each node its own colour back afterwards. A colour written by
// another system (the retained HUD renderer, a game) becomes the node's own
// colour.
fn apply_visor_backdrops(
    mut commands: Commands,
    mode: Option<Res<HudMode>>,
    zones: Query<(Entity, &VisorHudZone)>,
    children: Query<&Children>,
    mut backgrounds: Query<(Entity, &mut BackgroundColor, Option<&mut VisorBackdrop>)>,
) {
    let alpha = mode
        .as_deref()
        .and_then(HudMode::visor)
        .and_then(|config| config.panel_backdrop_alpha);

    let mut panels = Vec::new();
    if alpha.is_some() {
        for (root, zone) in &zones {
            if *zone == VisorHudZone::Bottom {
                continue;
            }
            panels.push(root);
            if let Ok(kids) = children.get(root) {
                panels.extend(kids.iter());
            }
        }
    }

    for (entity, mut background, backdrop) in &mut backgrounds {
        let panel = panels.contains(&entity);
        match (alpha.filter(|_| panel), backdrop) {
            (Some(alpha), Some(mut backdrop)) => {
                if background.0 != backdrop.written {
                    backdrop.own = background.0;
                }
                let next = if backdrop.own.alpha() > 0.0 {
                    backdrop.own.with_alpha(alpha)
                } else {
                    backdrop.own
                };
                backdrop.written = next;
                if background.0 != next {
                    background.0 = next;
                }
            }
            (Some(alpha), None) => {
                let own = background.0;
                let next = if own.alpha() > 0.0 {
                    own.with_alpha(alpha)
                } else {
                    own
                };
                commands
                    .entity(entity)
                    .insert(VisorBackdrop { own, written: next });
                if background.0 != next {
                    background.0 = next;
                }
            }
            (None, Some(backdrop)) => {
                if background.0 == backdrop.written {
                    background.0 = backdrop.own;
                }
                commands.entity(entity).remove::<VisorBackdrop>();
            }
            (None, None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: Vec2 = Vec2::new(1280.0, 720.0);

    fn app(mode: Option<HudMode>) -> App {
        let mut app = App::new();
        app.add_systems(Update, (apply_visor_transforms, apply_visor_backdrops));
        if let Some(mode) = mode {
            app.insert_resource(mode);
        }
        app.world_mut().spawn((
            Window {
                resolution: (VIEWPORT.x as u32, VIEWPORT.y as u32).into(),
                ..default()
            },
            PrimaryWindow,
        ));
        app
    }

    fn node(app: &mut App, centre: Vec2, size: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                ComputedNode { size, ..default() },
                UiGlobalTransform::from(Affine2::from_translation(centre)),
            ))
            .id()
    }

    /// A hotbar zone of `count` 50 px slots with a 4 px gap, its bottom edge
    /// 16 px above the bottom of the viewport, and a label above it.
    struct Hotbar {
        root: Entity,
        slots: Vec<Entity>,
        label: Entity,
    }

    fn hotbar(app: &mut App, count: usize) -> Hotbar {
        let bottom = VIEWPORT.y - 16.0;
        let root = node(
            app,
            Vec2::new(VIEWPORT.x / 2.0, bottom - 40.0),
            Vec2::new(VIEWPORT.x, 80.0),
        );
        app.world_mut()
            .entity_mut(root)
            .insert(VisorHudZone::Bottom);
        let span = count as f32 * 54.0 - 4.0;
        let slots: Vec<Entity> = (0..count)
            .map(|index| {
                let x = VIEWPORT.x / 2.0 - span / 2.0 + 25.0 + index as f32 * 54.0;
                let slot = node(app, Vec2::new(x, bottom - 25.0), Vec2::splat(50.0));
                app.world_mut()
                    .entity_mut(slot)
                    .insert((VisorArcSlot { index, count }, ChildOf(root)));
                slot
            })
            .collect();
        let label = node(
            app,
            Vec2::new(VIEWPORT.x / 2.0, bottom - 68.0),
            Vec2::new(120.0, 20.0),
        );
        app.world_mut().entity_mut(label).insert(ChildOf(root));
        Hotbar { root, slots, label }
    }

    fn side(app: &mut App, zone: VisorHudZone, centre: Vec2) -> (Entity, Entity) {
        let root = node(app, VIEWPORT / 2.0, VIEWPORT);
        app.world_mut().entity_mut(root).insert(zone);
        let panel = node(app, centre, Vec2::new(200.0, 40.0));
        app.world_mut().entity_mut(panel).insert((
            ChildOf(root),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
        ));
        (root, panel)
    }

    fn transform(app: &App, entity: Entity) -> Affine2 {
        **app.world().get::<UiGlobalTransform>(entity).unwrap()
    }

    // What `ui_layout_system` does each frame: the flat transform comes back.
    fn reset(app: &mut App, flat: &[(Entity, Affine2)]) {
        for (entity, affine) in flat {
            *app.world_mut()
                .get_mut::<UiGlobalTransform>(*entity)
                .unwrap() = (*affine).into();
        }
    }

    fn all_transforms(app: &mut App) -> Vec<(Entity, Affine2)> {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &UiGlobalTransform)>();
        let mut all: Vec<_> = query.iter(world).map(|(e, t)| (e, **t)).collect();
        all.sort_by_key(|(e, _)| e.to_bits());
        all
    }

    fn drawn_centre(app: &App, entity: Entity) -> Vec2 {
        transform(app, entity).translation
    }

    // Height of the drawn node: length of its transformed vertical axis.
    fn drawn_scale(app: &App, entity: Entity) -> Vec2 {
        let matrix = transform(app, entity).matrix2;
        Vec2::new(matrix.x_axis.length(), matrix.y_axis.length())
    }

    const MOTORCYCLE: VisorHudConfig = VisorHudConfig {
        hotbar_tilt_deg: 0.0,
        hotbar_curve: -0.5,
        slot_gap: Some(0.12),
        side_tilt_deg: 16.0,
        perspective: 1.0,
        panel_backdrop_alpha: None,
    };

    fn populated(mode: Option<HudMode>) -> (App, Hotbar, Entity, Entity) {
        let mut app = app(mode);
        let bar = hotbar(&mut app, 9);
        let (_, left) = side(&mut app, VisorHudZone::Left, Vec2::new(116.0, 200.0));
        let (_, right) = side(&mut app, VisorHudZone::Right, Vec2::new(1164.0, 200.0));
        (app, bar, left, right)
    }

    #[test]
    fn flat_mode_and_default_visor_change_nothing() {
        let (mut reference, ..) = populated(None);
        reference.update();
        let expected = all_transforms(&mut reference);
        for mode in [
            None,
            Some(HudMode::Flat),
            Some(HudMode::Visor(VisorHudConfig::default())),
            // The eye distance alone moves nothing while nothing is tilted.
            Some(HudMode::Visor(VisorHudConfig {
                perspective: 0.5,
                ..default()
            })),
        ] {
            let (mut app, _, left, _) = populated(mode);
            for _ in 0..3 {
                app.update();
                assert_eq!(all_transforms(&mut app), expected, "{mode:?}");
                assert_eq!(
                    app.world().get::<BackgroundColor>(left).unwrap().0,
                    Color::srgba(0.0, 0.0, 0.0, 0.65)
                );
            }
        }
    }

    #[test]
    fn default_config_is_the_documented_one() {
        assert_eq!(
            VisorHudConfig::default(),
            VisorHudConfig {
                hotbar_tilt_deg: 0.0,
                hotbar_curve: 0.0,
                slot_gap: None,
                side_tilt_deg: 0.0,
                perspective: 1.0,
                panel_backdrop_alpha: None,
            }
        );
        assert_eq!(HudMode::default(), HudMode::Flat);
    }

    #[test]
    fn out_of_range_values_are_clamped_and_non_finite_ones_fall_back() {
        let config = VisorHudConfig {
            hotbar_tilt_deg: 90.0,
            hotbar_curve: f32::NAN,
            slot_gap: Some(f32::INFINITY),
            side_tilt_deg: -10.0,
            perspective: 10.0,
            panel_backdrop_alpha: Some(0.9),
        }
        .clamped();
        assert_eq!(
            config,
            VisorHudConfig {
                hotbar_tilt_deg: 60.0,
                hotbar_curve: 0.0,
                slot_gap: None,
                side_tilt_deg: 0.0,
                perspective: 3.0,
                panel_backdrop_alpha: Some(0.5),
            }
        );
        let low = VisorHudConfig {
            hotbar_tilt_deg: -45.0,
            hotbar_curve: -3.0,
            slot_gap: Some(-1.0),
            perspective: 0.1,
            ..default()
        }
        .clamped();
        assert_eq!(low.hotbar_tilt_deg, -30.0);
        assert_eq!(low.hotbar_curve, -1.0);
        assert_eq!(low.slot_gap, Some(0.0));
        assert_eq!(low.perspective, 0.5);
    }

    #[test]
    fn partial_data_takes_the_defaults() {
        let mode: HudMode = serde_json::from_str(r#"{ "Visor": { "side_tilt_deg": 16.0 } }"#)
            .expect("partial visor data");
        assert_eq!(
            mode,
            HudMode::Visor(VisorHudConfig {
                side_tilt_deg: 16.0,
                ..default()
            })
        );
        let flat: HudMode = serde_json::from_str(r#""Flat""#).unwrap();
        assert_eq!(flat, HudMode::Flat);
        let round_trip: HudMode =
            serde_json::from_str(&serde_json::to_string(&HudMode::Visor(MOTORCYCLE)).unwrap())
                .unwrap();
        assert_eq!(round_trip, HudMode::Visor(MOTORCYCLE));
    }

    fn assert_close(a: f32, b: f32, what: &str) {
        assert!((a - b).abs() < 1e-2, "{what}: {a} != {b}");
    }

    #[test]
    fn curve_raises_or_lowers_the_ends_and_turns_them_apart() {
        for curve in [0.5_f32, -0.5] {
            let mut app = app(Some(HudMode::Visor(VisorHudConfig {
                hotbar_curve: curve,
                ..default()
            })));
            let bar = hotbar(&mut app, 9);
            let flat: Vec<Vec2> = bar
                .slots
                .iter()
                .map(|slot| drawn_centre(&app, *slot))
                .collect();
            app.update();
            let centre = drawn_centre(&app, bar.slots[4]);
            assert_eq!(centre, flat[4], "the centre slot stays");
            for end in [0, 8] {
                let drawn = drawn_centre(&app, bar.slots[end]);
                // Raised (y smaller) by curve × slot size at d = ±1.
                assert_close(flat[end].y - drawn.y, curve * 50.0, "rise of the end");
                assert_close(drawn.x, flat[end].x, "x of the end");
            }
            // Ends turn in opposite directions, tangent to the parabola.
            let angle = |slot| {
                let axis = transform(&app, slot).matrix2.x_axis;
                axis.y.atan2(axis.x)
            };
            let (first, last) = (angle(bar.slots[0]), angle(bar.slots[8]));
            assert_close(first, -last, "mirrored turn");
            let half_span = 4.0 * 54.0;
            let expected = (2.0 * curve * 50.0 / half_span).atan();
            assert_close(first, expected, "tangent at the first slot");
            // A child of a slot follows the slot's arc.
            let child = node(&mut app, flat[0] + Vec2::new(10.0, 0.0), Vec2::splat(10.0));
            app.world_mut()
                .entity_mut(child)
                .insert(ChildOf(bar.slots[0]));
            reset(
                &mut app,
                &[(bar.slots[0], Affine2::from_translation(flat[0]))],
            );
            app.update();
            let slot = transform(&app, bar.slots[0]);
            let expected_child = slot.transform_point2(Vec2::new(10.0, 0.0));
            let drawn_child = drawn_centre(&app, child);
            assert_close(drawn_child.x, expected_child.x, "child x");
            assert_close(drawn_child.y, expected_child.y, "child y");
        }
    }

    #[test]
    fn tilt_leans_the_hotbar_around_its_bottom_edge() {
        let flat_label;
        let flat_slot;
        {
            let mut app = app(None);
            let bar = hotbar(&mut app, 9);
            app.update();
            flat_label = drawn_centre(&app, bar.label);
            flat_slot = drawn_centre(&app, bar.slots[4]);
        }
        for (tilt, back) in [(30.0_f32, true), (-30.0, false)] {
            let mut app = app(Some(HudMode::Visor(VisorHudConfig {
                hotbar_tilt_deg: tilt,
                ..default()
            })));
            let bar = hotbar(&mut app, 9);
            app.update();
            let label = drawn_centre(&app, bar.label);
            let scale = drawn_scale(&app, bar.label);
            if back {
                assert!(label.y > flat_label.y, "leaning back lowers the label");
                assert!(scale.x < 1.0 && scale.y < 1.0, "and shrinks it: {scale}");
            } else {
                // Leaning forward brings the label towards the eye: it grows.
                // It is below the eye, so it is drawn lower too.
                assert!(scale.x > 1.0 && scale.y < 1.0, "grows wider: {scale}");
                assert!(label.y > flat_label.y);
            }
            // The bottom edge of the row stays where it was: exactly under
            // the map, within half a pixel under the slot's affine
            // approximation.
            let slot = transform(&app, bar.slots[4]);
            let bottom = slot.transform_point2(Vec2::new(0.0, 25.0));
            assert!(
                (bottom.y - (flat_slot.y + 25.0)).abs() < 0.5,
                "bottom edge {bottom}"
            );
            assert_close(bottom.x, flat_slot.x, "bottom edge x");
            let _ = bar.root;
        }
    }

    #[test]
    fn side_tilt_keeps_the_outer_edge_and_mirrors_the_sides() {
        let (mut app, _, left, right) = populated(Some(HudMode::Visor(MOTORCYCLE)));
        app.update();
        let l = transform(&app, left);
        let r = transform(&app, right);
        let left_outer = l.transform_point2(Vec2::new(-100.0, 0.0));
        let right_outer = r.transform_point2(Vec2::new(100.0, 0.0));
        let left_inner = l.transform_point2(Vec2::new(100.0, 0.0));
        assert_close(
            left_outer.x,
            VIEWPORT.x - right_outer.x,
            "mirrored outer edge",
        );
        assert_close(
            l.translation.x,
            VIEWPORT.x - r.translation.x,
            "mirrored centre",
        );
        assert_close(l.translation.y, r.translation.y, "same height");
        // Turned towards the eye, the panel faces it a little more, so it
        // is not narrower; its height shrinks with the depth.
        assert!(left_inner.x > left_outer.x);
        let ls = drawn_scale(&app, left);
        let rs = drawn_scale(&app, right);
        assert!(ls.y < 1.0, "lower: {ls}");
        assert_close(ls.x, rs.x, "mirrored scale");
        // The exact map keeps the screen border and makes things further
        // from it smaller, so a stack of elements recedes towards the centre.
        let map = ZoneMap {
            zone: VisorHudZone::Left,
            viewport: VIEWPORT,
            eye: VIEWPORT.x,
            angle: 16f32.to_radians(),
            pivot_y: 0.0,
        };
        for y in [0.0, 200.0, 720.0] {
            assert_close(map.apply(Vec2::new(0.0, y)).x, 0.0, "border stays");
        }
        let height = |x: f32| map.apply(Vec2::new(x, 300.0)).y - map.apply(Vec2::new(x, 100.0)).y;
        assert!(height(400.0) < height(100.0) && height(100.0) < height(0.0));
    }

    #[test]
    fn runtime_changes_apply_on_the_next_frame() {
        let (mut app, bar, left, _) = populated(None);
        app.update();
        let flat = all_transforms(&mut app);
        let entities_before = app.world().entities().len();
        app.insert_resource(HudMode::Visor(MOTORCYCLE));
        app.update();
        assert_ne!(
            transform(&app, bar.slots[0]),
            flat.iter().find(|(e, _)| *e == bar.slots[0]).unwrap().1
        );
        assert_ne!(
            transform(&app, left),
            flat.iter().find(|(e, _)| *e == left).unwrap().1
        );
        // Layout restores the flat transforms each frame; back to flat, the
        // visor writes nothing more.
        reset(&mut app, &flat);
        app.insert_resource(HudMode::Flat);
        app.update();
        assert_eq!(all_transforms(&mut app), flat);
        assert_eq!(app.world().entities().len(), entities_before);
    }

    #[test]
    fn the_pointer_hits_each_slot_where_it_is_drawn() {
        for config in [
            VisorHudConfig {
                hotbar_tilt_deg: 30.0,
                hotbar_curve: -0.5,
                ..default()
            },
            VisorHudConfig {
                hotbar_tilt_deg: 60.0,
                hotbar_curve: 1.0,
                ..default()
            },
            VisorHudConfig {
                hotbar_tilt_deg: -30.0,
                hotbar_curve: -1.0,
                ..default()
            },
        ] {
            let mut app = app(Some(HudMode::Visor(config)));
            let bar = hotbar(&mut app, 9);
            app.update();
            for (index, slot) in bar.slots.iter().enumerate() {
                let point = drawn_centre(&app, *slot);
                // Bevy's UI picking and focus systems use this very test.
                let hits: Vec<usize> = bar
                    .slots
                    .iter()
                    .enumerate()
                    .filter(|(_, other)| {
                        let node = app.world().get::<ComputedNode>(**other).unwrap();
                        let transform = *app.world().get::<UiGlobalTransform>(**other).unwrap();
                        node.contains_point(transform, point)
                    })
                    .map(|(i, _)| i)
                    .collect();
                assert_eq!(hits, vec![index], "{config:?}");
            }
        }
    }

    #[test]
    fn backdrop_alpha_replaces_side_panel_alpha_and_restores_it() {
        let (mut app, _, left, right) = populated(Some(HudMode::Visor(VisorHudConfig {
            panel_backdrop_alpha: Some(0.25),
            ..default()
        })));
        let transparent = node(&mut app, Vec2::new(116.0, 300.0), Vec2::splat(10.0));
        let left_root = app.world().get::<ChildOf>(left).unwrap().parent();
        app.world_mut()
            .entity_mut(transparent)
            .insert((ChildOf(left_root), BackgroundColor(Color::NONE)));
        let own = Color::srgba(0.0, 0.0, 0.0, 0.65);
        app.update();
        app.update();
        for panel in [left, right] {
            assert_eq!(
                app.world().get::<BackgroundColor>(panel).unwrap().0,
                own.with_alpha(0.25)
            );
        }
        assert_eq!(
            app.world().get::<BackgroundColor>(transparent).unwrap().0,
            Color::NONE
        );
        // A colour written by its renderer becomes the panel's own colour.
        let red = Color::srgba(1.0, 0.0, 0.0, 0.9);
        app.world_mut().get_mut::<BackgroundColor>(left).unwrap().0 = red;
        app.update();
        assert_eq!(
            app.world().get::<BackgroundColor>(left).unwrap().0,
            red.with_alpha(0.25)
        );
        app.insert_resource(HudMode::Flat);
        app.update();
        assert_eq!(app.world().get::<BackgroundColor>(left).unwrap().0, red);
        assert_eq!(app.world().get::<BackgroundColor>(right).unwrap().0, own);
    }

    #[test]
    fn a_setting_drives_its_parameter_only_in_visor_mode() {
        let mut app = App::new();
        app.insert_resource(HudMode::Visor(VisorHudConfig::default()))
            .register_visor_setting(
                VisorHudParam::HotbarTiltDeg,
                SettingDef::stepper("visor.tilt", "Visor tilt", -30.0, 60.0, 5.0, 10.0),
            );
        app.update();
        let tilt = |app: &App| match app.world().resource::<HudMode>() {
            HudMode::Visor(config) => Some(config.hotbar_tilt_deg),
            HudMode::Flat => None,
        };
        assert_eq!(tilt(&app), Some(10.0), "the registered default applies");
        app.world_mut()
            .resource_mut::<CustomSettings>()
            .set("visor.tilt", crate::settings::SettingValue::Number(20.0));
        app.update();
        assert_eq!(tilt(&app), Some(20.0));
        app.insert_resource(HudMode::Flat);
        app.world_mut()
            .resource_mut::<CustomSettings>()
            .set("visor.tilt", crate::settings::SettingValue::Number(30.0));
        app.update();
        assert_eq!(*app.world().resource::<HudMode>(), HudMode::Flat);
    }

    #[test]
    fn the_nodes_drawn_in_perspective_are_recorded_for_smoothing() {
        use crate::ui::visor_smoothing::VisorDrawnNodes;
        let (mut app, bar, left, right) = populated(None);
        app.init_resource::<VisorDrawnNodes>();
        app.update();
        let flat = all_transforms(&mut app);
        assert!(app.world().resource::<VisorDrawnNodes>().0.is_empty());

        // Only the side zones turn: the hotbar keeps its flat transforms.
        app.insert_resource(HudMode::Visor(VisorHudConfig {
            side_tilt_deg: 16.0,
            ..default()
        }));
        app.update();
        let drawn = app.world().resource::<VisorDrawnNodes>().0.clone();
        assert!(drawn.contains(&left) && drawn.contains(&right));
        assert!(!drawn.contains(&bar.slots[0]) && !drawn.contains(&bar.label));

        reset(&mut app, &flat);
        app.insert_resource(HudMode::Flat);
        app.update();
        assert!(app.world().resource::<VisorDrawnNodes>().0.is_empty());
    }

    #[test]
    fn slot_gap_is_read_from_the_visor_mode() {
        assert_eq!(visor_slot_gap(None), None);
        assert_eq!(visor_slot_gap(Some(&HudMode::Flat)), None);
        assert_eq!(
            visor_slot_gap(Some(&HudMode::Visor(MOTORCYCLE))),
            Some(0.12)
        );
        assert_eq!(
            visor_slot_gap(Some(&HudMode::Visor(VisorHudConfig {
                slot_gap: Some(2.0),
                ..default()
            }))),
            Some(0.4)
        );
    }
}
