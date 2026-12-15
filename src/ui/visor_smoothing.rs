//! Smooth edges for the nodes the visor HUD draws in perspective.
//!
//! Bevy anti-aliases a UI node with a signed distance field evaluated inside
//! the node's own quad. On a flat HUD the edge of a node lies on a pixel
//! border, so that is enough. Once [`HudMode::Visor`](crate::ui::HudMode)
//! turns a node, its outer edge is the edge of the quad itself and is
//! rasterised without any blending: slot outlines and bars look jagged. Text
//! has the same problem when the glyph atlas is sampled with the nearest
//! texel, which is what a game gets from `ImagePlugin::default_nearest()`.
//!
//! This module fixes both for the nodes the visor moves, and only for them:
//!
//! - After Bevy has extracted the UI, every untextured background of such a
//!   node is drawn from a quad one screen pixel larger on each side, with the
//!   shape inset by the same amount, so the whole edge is blended. Every
//!   square border is drawn as up to four such strips.
//! - While the visor moves anything, the glyph atlases of smoothed fonts are
//!   sampled linearly.
//!
//! Textured nodes (item icons) and rounded borders keep Bevy's drawing.

use bevy::ecs::entity::EntityHashSet;
use bevy::image::ImageSampler;
use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::render::sync_world::TemporaryRenderEntity;
use bevy::render::{Extract, ExtractSchedule, RenderApp};
use bevy::sprite::BorderRect;
use bevy::text::{FontAtlasSet, FontSmoothing};
use bevy::ui::ResolvedBorderRadius;
use bevy::ui_render::{
    ExtractedUiItem, ExtractedUiNode, ExtractedUiNodes, NodeType, RenderUiSystems, shader_flags,
};

/// The nodes the visor drew in perspective this frame, as main-world
/// entities. Written by the visor transform system, read by the extraction.
#[derive(Resource, Debug, Default, Clone)]
pub(crate) struct VisorDrawnNodes(pub(crate) EntityHashSet);

/// Font atlas images whose sampler the visor switched to linear, to give
/// them back their own sampler when nothing is drawn in perspective.
#[derive(Resource, Debug, Default)]
struct LinearFontAtlases(Vec<AssetId<Image>>);

/// Adds the smoothing systems once the render app exists.
pub(crate) struct VisorSmoothingPlugin;

impl Plugin for VisorSmoothingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VisorDrawnNodes>()
            .init_resource::<LinearFontAtlases>()
            .add_systems(Last, sample_font_atlases_linearly);
    }

    fn finish(&self, app: &mut App) {
        // Only with Bevy's UI renderer: headless apps and tests have none.
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        if !render_app.world().contains_resource::<ExtractedUiNodes>() {
            return;
        }
        render_app.add_systems(
            ExtractSchedule,
            smooth_visor_edges.after(RenderUiSystems::ExtractDebug),
        );
    }
}

// Switches the atlases of smoothed fonts to linear sampling while the visor
// draws something in perspective, and back afterwards. Only images that
// follow the app's default sampler are changed: an atlas with a sampler of
// its own (unsmoothed fonts) keeps it.
fn sample_font_atlases_linearly(
    drawn: Res<VisorDrawnNodes>,
    atlases: Option<Res<FontAtlasSet>>,
    mut switched: ResMut<LinearFontAtlases>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let Some(mut images) = images else {
        return;
    };
    if drawn.0.is_empty() {
        for id in switched.0.drain(..) {
            if let Some(image) = images.get_mut(id) {
                image.sampler = ImageSampler::Default;
            }
        }
        return;
    }
    let Some(atlases) = atlases else {
        return;
    };
    for (key, list) in atlases.iter() {
        if key.2 == FontSmoothing::None {
            continue;
        }
        for atlas in list {
            let id = atlas.texture.id();
            if switched.0.contains(&id) {
                continue;
            }
            let follows_default = images
                .get(id)
                .is_some_and(|image| matches!(image.sampler, ImageSampler::Default));
            if follows_default && let Some(image) = images.get_mut(id) {
                image.sampler = ImageSampler::linear();
                switched.0.push(id);
            }
        }
    }
}

/// A transform that turns, shears or scales: the edges of its quad no longer
/// lie on pixel borders.
pub(crate) fn is_turned_or_scaled(transform: &Affine2) -> bool {
    let m = transform.matrix2;
    let eps = 1e-4;
    (m.x_axis.x - 1.0).abs() > eps
        || m.x_axis.y.abs() > eps
        || m.y_axis.x.abs() > eps
        || (m.y_axis.y - 1.0).abs() > eps
}

/// One screen pixel in the node's own units, the width of the blended edge.
fn pixel_margin(transform: &Affine2) -> f32 {
    let m = transform.matrix2;
    let scale = m.x_axis.length().min(m.y_axis.length());
    if scale.is_finite() && scale > 0.05 {
        1.0 / scale
    } else {
        0.0
    }
}

/// A background drawn from a quad `margin` larger on each side, with the
/// shape inset by the same amount: the same shape, its edge inside the quad.
fn grow_background(
    rect: &mut Rect,
    border: &mut BorderRect,
    radius: &mut ResolvedBorderRadius,
    margin: f32,
) {
    rect.min -= Vec2::splat(margin);
    rect.max += Vec2::splat(margin);
    border.min_inset += Vec2::splat(margin);
    border.max_inset += Vec2::splat(margin);
    // The inset shape loses `margin` of radius (see `sd_inset_rounded_box`).
    for corner in [
        &mut radius.top_left,
        &mut radius.top_right,
        &mut radius.bottom_right,
        &mut radius.bottom_left,
    ] {
        if *corner > 0.0 {
            *corner += margin;
        }
    }
}

/// The strips that draw a square border of a node of `size`, as `(centre,
/// size)` in the node's units relative to its centre. Top and bottom span
/// the whole width; left and right fill the height between them, or the
/// whole height when the top or bottom side is not drawn.
fn border_strips(size: Vec2, border: &BorderRect, flags: u32) -> Vec<(Vec2, Vec2)> {
    let half = size * 0.5;
    let (left, top) = (border.min_inset.x, border.min_inset.y);
    let (right, bottom) = (border.max_inset.x, border.max_inset.y);
    let top_on = flags & shader_flags::BORDER_TOP != 0 && top > 0.0;
    let bottom_on = flags & shader_flags::BORDER_BOTTOM != 0 && bottom > 0.0;
    let mut strips = Vec::new();
    if top_on {
        strips.push((Vec2::new(0.0, -half.y + top * 0.5), Vec2::new(size.x, top)));
    }
    if bottom_on {
        strips.push((
            Vec2::new(0.0, half.y - bottom * 0.5),
            Vec2::new(size.x, bottom),
        ));
    }
    let y_min = if top_on { -half.y + top } else { -half.y };
    let y_max = if bottom_on { half.y - bottom } else { half.y };
    let height = y_max - y_min;
    if height > 0.0 {
        let y = (y_min + y_max) * 0.5;
        if flags & shader_flags::BORDER_LEFT != 0 && left > 0.0 {
            strips.push((Vec2::new(-half.x + left * 0.5, y), Vec2::new(left, height)));
        }
        if flags & shader_flags::BORDER_RIGHT != 0 && right > 0.0 {
            strips.push((Vec2::new(half.x - right * 0.5, y), Vec2::new(right, height)));
        }
    }
    strips
}

fn is_square(radius: &ResolvedBorderRadius) -> bool {
    radius.top_left <= 0.0
        && radius.top_right <= 0.0
        && radius.bottom_right <= 0.0
        && radius.bottom_left <= 0.0
}

// Rewrites the extracted backgrounds and borders of the nodes the visor drew
// in perspective so that their edges are blended.
fn smooth_visor_edges(
    mut commands: Commands,
    drawn: Extract<Option<Res<VisorDrawnNodes>>>,
    mut extracted: ResMut<ExtractedUiNodes>,
) {
    let Some(drawn) = drawn.as_deref() else {
        return;
    };
    if drawn.0.is_empty() {
        return;
    }
    let mut strips_to_add = Vec::new();
    for node in &mut extracted.uinodes {
        if !drawn.0.contains(&node.main_entity.id())
            || node.image != AssetId::default()
            || !is_turned_or_scaled(&node.transform)
        {
            continue;
        }
        let margin = pixel_margin(&node.transform);
        if margin <= 0.0 {
            continue;
        }
        let ExtractedUiItem::Node {
            rect,
            border,
            border_radius,
            node_type,
            color,
            ..
        } = &mut node.item
        else {
            continue;
        };
        match *node_type {
            NodeType::Rect => grow_background(rect, border, border_radius, margin),
            NodeType::Border(flags) if is_square(border_radius) => {
                for (centre, size) in border_strips(rect.size(), border, flags) {
                    let mut strip_rect = Rect::from_corners(Vec2::ZERO, size);
                    let mut strip_border = BorderRect::ZERO;
                    let mut strip_radius = ResolvedBorderRadius::ZERO;
                    grow_background(
                        &mut strip_rect,
                        &mut strip_border,
                        &mut strip_radius,
                        margin,
                    );
                    strips_to_add.push((
                        node.z_order,
                        node.clip,
                        node.extracted_camera_entity,
                        node.main_entity,
                        node.transform * Affine2::from_translation(centre),
                        *color,
                        strip_rect,
                        strip_border,
                    ));
                }
                // The strips replace the border: draw nothing here.
                *color = LinearRgba::NONE;
            }
            NodeType::Border(_) => {}
        }
    }
    for (z_order, clip, camera, main_entity, transform, color, rect, border) in strips_to_add {
        extracted.uinodes.push(ExtractedUiNode {
            z_order,
            image: AssetId::default(),
            clip,
            extracted_camera_entity: camera,
            item: ExtractedUiItem::Node {
                color,
                rect,
                atlas_scaling: None,
                flip_x: false,
                flip_y: false,
                border_radius: ResolvedBorderRadius::ZERO,
                border,
                node_type: NodeType::Rect,
            },
            main_entity,
            render_entity: commands.spawn(TemporaryRenderEntity).id(),
            transform,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insets(left: f32, top: f32, right: f32, bottom: f32) -> BorderRect {
        BorderRect {
            min_inset: Vec2::new(left, top),
            max_inset: Vec2::new(right, bottom),
        }
    }

    #[test]
    fn only_turned_or_scaled_transforms_need_smoothing() {
        assert!(!is_turned_or_scaled(&Affine2::from_translation(Vec2::new(
            10.5, 3.0
        ))));
        assert!(is_turned_or_scaled(&Affine2::from_angle(0.05)));
        assert!(is_turned_or_scaled(&Affine2::from_scale(Vec2::splat(0.9))));
    }

    #[test]
    fn the_margin_is_one_screen_pixel() {
        assert_eq!(pixel_margin(&Affine2::from_scale(Vec2::splat(0.5))), 2.0);
        let turned = Affine2::from_angle(0.3);
        assert!((pixel_margin(&turned) - 1.0).abs() < 1e-5);
        assert_eq!(pixel_margin(&Affine2::from_scale(Vec2::ZERO)), 0.0);
    }

    #[test]
    fn a_grown_background_keeps_its_shape_inside_a_larger_quad() {
        let mut rect = Rect::from_corners(Vec2::ZERO, Vec2::new(50.0, 20.0));
        let mut border = insets(2.0, 2.0, 2.0, 2.0);
        let mut radius = ResolvedBorderRadius {
            top_left: 4.0,
            ..ResolvedBorderRadius::ZERO
        };
        grow_background(&mut rect, &mut border, &mut radius, 1.0);
        assert_eq!(rect.size(), Vec2::new(52.0, 22.0));
        // The drawn shape is the quad minus the insets: the same 46×16 fill.
        let inner = rect.size() - border.min_inset - border.max_inset;
        assert_eq!(inner, Vec2::new(46.0, 16.0));
        assert_eq!(radius.top_left, 5.0);
        assert_eq!(radius.top_right, 0.0, "a square corner stays square");
    }

    #[test]
    fn border_strips_cover_the_ring_once() {
        let size = Vec2::new(50.0, 50.0);
        let strips = border_strips(size, &insets(2.0, 3.0, 4.0, 5.0), shader_flags::BORDER_ALL);
        assert_eq!(strips.len(), 4);
        let area: f32 = strips.iter().map(|(_, s)| s.x * s.y).sum();
        let ring = 50.0 * 50.0 - (50.0 - 6.0) * (50.0 - 8.0);
        assert!((area - ring).abs() < 1e-3, "{area} != {ring}");
        // Every strip lies inside the node.
        for (centre, strip) in &strips {
            let min = *centre - *strip * 0.5;
            let max = *centre + *strip * 0.5;
            assert!(min.cmpge(-size * 0.5 - 1e-4).all() && max.cmple(size * 0.5 + 1e-4).all());
        }
    }

    #[test]
    fn only_flagged_sides_get_a_strip() {
        let size = Vec2::new(40.0, 20.0);
        let strips = border_strips(size, &insets(2.0, 2.0, 2.0, 2.0), shader_flags::BORDER_LEFT);
        // Without top and bottom, the left side spans the whole height.
        assert_eq!(strips, vec![(Vec2::new(-19.0, 0.0), Vec2::new(2.0, 20.0))]);
        assert!(
            border_strips(size, &insets(0.0, 0.0, 0.0, 0.0), shader_flags::BORDER_ALL).is_empty()
        );
    }
}
