//! The camera that mining, placement and the crosshair target look through.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// Marks the camera used for interaction raycasts.
///
/// [`mining_input_system`](crate::interaction::mining_input_system),
/// [`placement_input_system`](crate::interaction::placement_input_system) (feature
/// `items`) and
/// [`crosshair_target_system`](crate::ui::crosshair_target_system)
/// cast their ray from the position and forward direction of the one entity
/// with this component, whatever other cameras exist (a minimap, a portrait,
/// a render-to-texture view). With no such entity, or with more than one,
/// they do nothing.
///
/// [`spawn_player`](crate::player::spawn_player) puts it on the player
/// camera. A game that spawns its own camera adds it there:
///
/// ```rust
/// use bevy::prelude::*;
/// use voxel_framework::world::InteractionCamera;
///
/// fn setup(mut commands: Commands) {
///     commands.spawn((Camera3d::default(), InteractionCamera, Transform::default()));
/// }
/// # let mut app = App::new();
/// # app.add_systems(Startup, setup);
/// ```
///
/// The marker does not need a [`Camera3d`]: any entity whose transform is the
/// eye works.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InteractionCamera;

/// System parameter that gives the ray of the [`InteractionCamera`].
///
/// When at least one [`Camera3d`] exists and no entity has
/// [`InteractionCamera`] (or more than one entity has it),
/// [`ray`](Self::ray) logs one warning (`tracing::warn!`) per system that uses it, since that is almost always a camera the game forgot to mark.
#[derive(SystemParam)]
pub struct InteractionRay<'w, 's> {
    marked: Query<'w, 's, &'static GlobalTransform, With<InteractionCamera>>,
    cameras: Query<'w, 's, (), With<Camera3d>>,
    warned: Local<'s, bool>,
}

impl InteractionRay<'_, '_> {
    /// The origin and the forward direction (unit length) of the interaction
    /// camera, or `None` unless exactly one entity has [`InteractionCamera`].
    pub fn ray(&mut self) -> Option<(Vec3, Vec3)> {
        match self.marked.single() {
            Ok(transform) => Some((transform.translation(), transform.forward().as_vec3())),
            Err(_) => {
                let count = self.marked.iter().count();
                if !*self.warned && (count > 1 || !self.cameras.is_empty()) {
                    *self.warned = true;
                    if count > 1 {
                        tracing::warn!(
                            "{count} entities have InteractionCamera; mining, placement and the \
                             crosshair target need exactly one"
                        );
                    } else {
                        tracing::warn!(
                            "a Camera3d exists but no entity has InteractionCamera; mining, \
                             placement and the crosshair target need it on the camera they \
                             look through"
                        );
                    }
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Resource, Default)]
    struct Seen(Option<(Vec3, Vec3)>);

    fn record(mut ray: InteractionRay, mut seen: ResMut<Seen>) {
        seen.0 = ray.ray();
    }

    fn app() -> App {
        let mut app = App::new();
        app.init_resource::<Seen>();
        app.add_systems(Update, record);
        app
    }

    #[test]
    fn uses_the_marked_camera_among_several() {
        let mut app = app();
        app.world_mut().spawn((
            Camera3d::default(),
            GlobalTransform::from(Transform::from_xyz(5.0, 0.0, 0.0)),
        ));
        app.world_mut().spawn((
            Camera3d::default(),
            InteractionCamera,
            GlobalTransform::from(Transform::from_xyz(1.0, 2.0, 3.0)),
        ));
        app.update();
        let (origin, dir) = app.world().resource::<Seen>().0.unwrap();
        assert_eq!(origin, Vec3::new(1.0, 2.0, 3.0));
        assert!(dir.distance(Vec3::NEG_Z) < 1e-5);
    }

    #[test]
    fn none_without_a_marked_camera_or_with_two() {
        let mut app = app();
        app.world_mut()
            .spawn((Camera3d::default(), GlobalTransform::default()));
        app.update();
        assert!(app.world().resource::<Seen>().0.is_none());

        app.world_mut()
            .spawn((InteractionCamera, GlobalTransform::default()));
        app.world_mut()
            .spawn((InteractionCamera, GlobalTransform::default()));
        app.update();
        assert!(app.world().resource::<Seen>().0.is_none());
    }
}
