# Drop lifetime in a window — 2026-12-08

Request #117. The lifetime of a drop set by `DropLifetime` (0.13.8, request
#101) had been checked only through the `lifetime` field and the expiry of
`magnet_system` in tests. This report watches it in the `minetest` example.

## What was found first

`minetest` did not draw drops at all: it adds `DropsPlugin` but not
`DropVisualPlugin`, so every drop, including those of a broken voxel, existed
in the world without anything on screen. A first run with a 10-second
lifetime logged both drops and their expiry, and its three screenshots were
identical. The example now adds `DropVisualPlugin::<DefaultItem>::new()`; that
is the only change of this pull request outside this report.

## How it was run

`minetest` with `--world droptest117` (a new world each run, deleted
afterwards; no `examples/droptest117.toml` exists, so the world uses
`WorldConfig::default()` with the example's terrain generator) and a
temporary module that is in no commit, reproduced at the end of this file. It:

- inserts `DropLifetime::new(secs)` when `PROBE_DROP_LIFETIME` is set, and
  nothing when it is not;
- three seconds after `WorldLoadingState::ready`, calls `spawn_dropped_item`
  twice, 6 units in front of the camera (outside the magnet radius of 4):
  coal ore that is then set at rest so it stays in view, and iron ore 2 units
  to its right, left as the framework makes it;
- logs each drop's `lifetime` when it appears and the time at which it is
  removed, measured with `Time` (the clock `magnet_system` uses);
- saves screenshots at fixed times after the spawn, then exits.

The window was not focused, so the player stayed where it spawned and the
camera did not move between screenshots.

## Results

| `DropLifetime` | `lifetime` when spawned | Removed after | Screenshots |
|---|---|---|---|
| `new(10.0)` | 10 | 10.000 s | t+1 and t+7: coal ore drawn; t+12: gone |
| none | 60 | 60.000 s | t+1 and t+57: drawn; t+62: gone |
| `new(90.0)` | 90 | 90.000 s | t+1, t+62 and t+87: drawn; t+92: gone |

Both drops of a run were removed in the same frame. With `new(90.0)` the coal
ore is still drawn at t+62, after the default 60 seconds, and is gone at t+92.

The screenshots were looked at, and compared by pixel difference in a
280×80 box around the crosshair against the last screenshot of each run: 821
changed pixels at t+1 (both cubes), 210 at every later screenshot while the
coal ore was alive (one cube), 0 after the expiry. Nothing else in the box
changed.

## Seen on the way

- **The lifetime counts game time, not wall time.** The machine was loaded
  by other builds during the runs: the 90-second drop was removed when the
  app's real clock read 406.9 s and its game clock 101.8 s.
  `Time` in `Update` is Bevy's virtual clock, which advances at most 0.25 s
  per frame by default, so at very low frame rates a drop stays longer than
  its `secs` in wall time. This is how every timer on `Time` behaves; the
  rustdoc of `DropLifetime` says "seconds" without saying which clock.
- **An ordinary drop that is not collected keeps moving.** The iron ore rose
  at the spawn velocity (2 units/s), entered the magnet radius of the player,
  was pulled past it without coming within the 0.5-unit pickup distance, and
  left the radius downward: at t+85 it was at y = -71.5, under the terrain,
  still moving. It expired on time. Outside the radius a drop keeps its
  velocity and no gravity applies, as the rustdoc of `DroppedItem::velocity`
  says; a game that leaves drops lying around adds its own gravity.

## Not checked

- Death drops (`DeathDropsPlugin`) and drops of a broken voxel were not
  watched; both get their lifetime from the same `apply_drop_lifetime`
  command as `spawn_dropped_item`, which the tests of 0.13.8 cover.
- `DropLifetime::forever()` and a zero or negative `secs` (request #120).
- Wall-clock duration was not measured from the spawn; only game time.

## Temporary probe

Appended to `examples/minetest.rs`, with
`.add_plugins(drop_probe::DropProbePlugin)` before `.run()`:

```rust
mod drop_probe {
    use bevy::prelude::*;
    use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};
    use voxel_framework::items::{DefaultItem, DropLifetime, DroppedItem, spawn_dropped_item};
    use voxel_framework::prelude::*;

    pub struct DropProbePlugin;

    #[derive(Resource, Default)]
    struct Probe {
        ready_at: Option<f32>,
        spawned_at: Option<f32>,
        shots: Vec<f32>,
        next_log: f32,
        exit_at: f32,
    }

    impl Plugin for DropProbePlugin {
        fn build(&self, app: &mut App) {
            let lifetime = std::env::var("PROBE_DROP_LIFETIME")
                .ok()
                .map(|v| v.parse::<f32>().expect("PROBE_DROP_LIFETIME is a number"));
            let expected = lifetime.unwrap_or(60.0);
            if let Some(secs) = lifetime {
                app.insert_resource(DropLifetime::new(secs));
            }
            let mut shots = vec![1.0, expected - 3.0, expected + 2.0];
            if expected > 60.0 {
                shots.push(62.0);
            }
            shots.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!("PROBE config: DropLifetime={lifetime:?} expected={expected} shots={shots:?}");
            app.insert_resource(Probe {
                shots,
                exit_at: expected + 4.0,
                ..default()
            })
            .add_systems(Update, (probe_spawn, probe_watch).chain());
        }
    }

    fn probe_spawn(
        mut commands: Commands,
        time: Res<Time>,
        loading: Res<WorldLoadingState>,
        camera: Query<&GlobalTransform, With<Camera3d>>,
        mut probe: ResMut<Probe>,
    ) {
        let now = time.elapsed_secs();
        if probe.spawned_at.is_some() || !loading.ready {
            return;
        }
        let ready_at = *probe.ready_at.get_or_insert(now);
        if now - ready_at < 3.0 {
            return;
        }
        let Ok(cam) = camera.single() else { return };
        let base = cam.translation() + cam.forward() * 6.0;
        // A: an ordinary drop held at rest so it stays in view.
        let a = spawn_dropped_item(&mut commands, DefaultItem::CoalOre, 1, base);
        commands.entity(a).queue(|mut e: EntityWorldMut| {
            if let Some(mut d) = e.get_mut::<DroppedItem<DefaultItem>>() {
                d.velocity = Vec3::ZERO;
            }
        });
        // B: an ordinary drop left as the framework makes it.
        let b = spawn_dropped_item(&mut commands, DefaultItem::IronOre, 1, base + cam.right() * 2.0);
        println!("PROBE spawn t={now:.3} A(at rest)={a:?} B(ordinary)={b:?} at {base:?}");
        probe.spawned_at = Some(now);
        probe.next_log = 0.0;
    }

    fn probe_watch(
        mut commands: Commands,
        time: Res<Time>,
        real: Res<Time<Real>>,
        drops: Query<(Entity, &DroppedItem<DefaultItem>, &Transform)>,
        added: Query<(Entity, &DroppedItem<DefaultItem>), Added<DroppedItem<DefaultItem>>>,
        mut removed: RemovedComponents<DroppedItem<DefaultItem>>,
        mut probe: ResMut<Probe>,
        mut exit: MessageWriter<AppExit>,
    ) {
        let Some(t0) = probe.spawned_at else { return };
        let since = time.elapsed_secs() - t0;
        for (e, d) in &added {
            println!("PROBE added {e:?} lifetime={} velocity={:?}", d.lifetime, d.velocity);
        }
        for e in removed.read() {
            println!(
                "PROBE removed {e:?} after {since:.3}s (virtual), real elapsed {:.3}",
                real.elapsed_secs()
            );
        }
        if since >= probe.next_log {
            for (e, d, t) in &drops {
                println!(
                    "PROBE t+{since:.2} {e:?} {:?} lifetime_left={:.2} y={:.2}",
                    d.item, d.lifetime, t.translation.y
                );
            }
            if drops.is_empty() {
                println!("PROBE t+{since:.2} no drops");
            }
            probe.next_log += 5.0;
        }
        while probe.shots.first().is_some_and(|s| since >= *s) {
            let s = probe.shots.remove(0);
            let path = format!("automation/drop-lifetime-t{:03}.png", s.round() as i32);
            println!("PROBE screenshot {path} at t+{since:.2} drops={}", drops.iter().count());
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        }
        if since >= probe.exit_at {
            println!("PROBE exit at t+{since:.2}");
            exit.write(AppExit::Success);
        }
    }
}
```

Run as `PROBE_DROP_LIFETIME=10 cargo run --example minetest -- --world droptest117`
(and with `90`, and with the variable unset). Screenshots go to
`automation/`, which is git-ignored.
