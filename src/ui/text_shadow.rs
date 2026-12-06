//! Shadow behind the text the framework draws over the 3D scene.
//!
//! Light text over a bright scene is hard to read without a box behind it.
//! [`UiTextShadow`] gives every text entity marked with [`ShadowedText`] a
//! shadow, so the text stays readable with nothing behind it.

use bevy::prelude::*;

/// Shadow of every text entity marked with [`ShadowedText`].
///
/// No plugin inserts this resource: without it the text has no shadow, as
/// before it existed. Insert it at any time, change it, or remove it; the
/// marked text follows in the same frame.
///
/// The framework marks the text of the retained HUD
/// ([`VoxelHudPlugin`](crate::ui::VoxelHudPlugin)), of the hotbar content and
/// of the pickup notifications. Menus and the loading screen are not marked:
/// their text sits on a background.
///
/// The shadow is one copy of the glyphs, moved by `offset` and drawn in
/// `color` behind the text. Bevy has no outline for UI text.
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// App::new()
///     .add_plugins(VoxelHudPlugin)
///     .insert_resource(UiTextShadow::default());
/// ```
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct UiTextShadow {
    /// Displacement of the shadow in logical pixels; positive `y` is down.
    /// **Default: `(1.0, 1.0)`.**
    pub offset: Vec2,
    /// Color of the shadow. **Default: black at 75% opacity.**
    pub color: Color,
}

impl Default for UiTextShadow {
    fn default() -> Self {
        Self {
            offset: Vec2::splat(1.0),
            color: Color::srgba(0.0, 0.0, 0.0, 0.75),
        }
    }
}

/// Marks a UI text entity that takes the shadow of [`UiTextShadow`].
///
/// The framework puts it on the text it draws over the scene. Add it to text
/// of the game to give it the same shadow:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use voxel_framework::prelude::*;
///
/// fn spawn_label(mut commands: Commands) {
///     commands.spawn((Text::new("Sector 7"), ShadowedText));
/// }
/// ```
///
/// The shadow is applied by a system that the framework registers with its
/// HUD, hotbar content and pickup notification plugins. While
/// [`UiTextShadow`] exists that system owns the [`TextShadow`] component of
/// the marked entity; do not set it by hand on the same entity.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ShadowedText;

/// Keeps [`TextShadow`] on marked text in step with [`UiTextShadow`].
fn apply_ui_text_shadow(
    shadow: Option<Res<UiTextShadow>>,
    mut had_shadow: Local<bool>,
    added: Query<Entity, Added<ShadowedText>>,
    marked: Query<Entity, With<ShadowedText>>,
    mut commands: Commands,
) {
    let Some(shadow) = shadow else {
        if *had_shadow {
            for entity in &marked {
                commands.entity(entity).try_remove::<TextShadow>();
            }
            *had_shadow = false;
        }
        return;
    };

    let component = TextShadow {
        offset: shadow.offset,
        color: shadow.color,
    };
    if shadow.is_changed() || !*had_shadow {
        for entity in &marked {
            commands.entity(entity).try_insert(component);
        }
    } else {
        for entity in &added {
            commands.entity(entity).try_insert(component);
        }
    }
    *had_shadow = true;
}

/// Adds the shadow system once per app.
struct UiTextShadowPlugin;

impl Plugin for UiTextShadowPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            apply_ui_text_shadow.before(bevy::ui::UiSystems::Prepare),
        );
    }
}

/// Registers the shadow system once per app, whichever UI plugins are added.
pub(crate) fn register_ui_text_shadow(app: &mut App) {
    if !app.is_plugin_added::<UiTextShadowPlugin>() {
        app.add_plugins(UiTextShadowPlugin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHADOW: UiTextShadow = UiTextShadow {
        offset: Vec2::new(2.0, 3.0),
        color: Color::srgba(0.1, 0.2, 0.3, 0.5),
    };

    fn app() -> App {
        let mut app = App::new();
        register_ui_text_shadow(&mut app);
        app
    }

    fn shadow_of(app: &App, entity: Entity) -> Option<(Vec2, Color)> {
        app.world()
            .get::<TextShadow>(entity)
            .map(|shadow| (shadow.offset, shadow.color))
    }

    #[test]
    fn marked_text_has_no_shadow_without_the_resource() {
        let mut app = app();
        let text = app.world_mut().spawn((Text::new("a"), ShadowedText)).id();

        app.update();

        assert_eq!(shadow_of(&app, text), None);
    }

    #[test]
    fn marked_text_takes_the_shadow_of_the_resource() {
        let mut app = app();
        app.insert_resource(SHADOW);
        let text = app.world_mut().spawn((Text::new("a"), ShadowedText)).id();

        app.update();

        assert_eq!(shadow_of(&app, text), Some((SHADOW.offset, SHADOW.color)));
    }

    #[test]
    fn text_without_the_marker_is_left_alone() {
        let mut app = app();
        app.insert_resource(SHADOW);
        let plain = app.world_mut().spawn(Text::new("a")).id();
        let own = TextShadow {
            offset: Vec2::splat(9.0),
            color: Color::WHITE,
        };
        let styled_by_the_game = app.world_mut().spawn((Text::new("b"), own)).id();

        app.update();

        assert_eq!(shadow_of(&app, plain), None);
        assert_eq!(
            shadow_of(&app, styled_by_the_game),
            Some((own.offset, own.color))
        );
    }

    #[test]
    fn text_marked_later_takes_the_shadow_too() {
        let mut app = app();
        app.insert_resource(SHADOW);
        app.update();
        let late = app.world_mut().spawn((Text::new("a"), ShadowedText)).id();

        app.update();

        assert_eq!(shadow_of(&app, late), Some((SHADOW.offset, SHADOW.color)));
    }

    #[test]
    fn a_resource_inserted_later_reaches_text_that_already_exists() {
        let mut app = app();
        let text = app.world_mut().spawn((Text::new("a"), ShadowedText)).id();
        app.update();

        app.insert_resource(SHADOW);
        app.update();

        assert_eq!(shadow_of(&app, text), Some((SHADOW.offset, SHADOW.color)));
    }

    #[test]
    fn a_changed_resource_changes_the_shadow_of_existing_text() {
        let mut app = app();
        app.insert_resource(SHADOW);
        let text = app.world_mut().spawn((Text::new("a"), ShadowedText)).id();
        app.update();

        app.world_mut().resource_mut::<UiTextShadow>().offset = Vec2::new(5.0, 0.0);
        app.update();

        assert_eq!(
            shadow_of(&app, text),
            Some((Vec2::new(5.0, 0.0), SHADOW.color))
        );
    }

    #[test]
    fn removing_the_resource_removes_the_shadow() {
        let mut app = app();
        app.insert_resource(SHADOW);
        let text = app.world_mut().spawn((Text::new("a"), ShadowedText)).id();
        app.update();

        app.world_mut().remove_resource::<UiTextShadow>();
        app.update();

        assert_eq!(shadow_of(&app, text), None);
    }

    #[test]
    fn the_system_is_registered_once_whoever_asks() {
        let mut app = App::new();
        register_ui_text_shadow(&mut app);
        register_ui_text_shadow(&mut app);
        app.insert_resource(SHADOW);
        let text = app.world_mut().spawn((Text::new("a"), ShadowedText)).id();

        app.update();

        assert!(shadow_of(&app, text).is_some());
    }
}
