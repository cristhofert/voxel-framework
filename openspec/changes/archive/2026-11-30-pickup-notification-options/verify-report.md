# Verify report

Run locally on 2026-11-30, step by step with `CARGO_BUILD_JOBS=1`.

| Check | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 573 passed, 0 failed |
| `cargo test --test integration_tests` | 21 passed, 1 ignored |
| `cargo test --doc -- ui` | 19 passed |
| `cargo doc --no-deps --lib` | pass, no warnings |
| `cargo check --examples` | pass |
| `cargo check --lib --no-default-features` | pass |

Not run locally, left to CI: `--all-features`, the full doctest suite,
`cargo test --examples`, and the MSRV 1.89 lane.

The code and its 14 tests were written without compiling, then compiled and
passed unchanged. The count matches: 559 lib tests before, 573 after. The
tests were not observed failing against the previous code.

Spec coverage: each scenario in `specs/ui/spec.md` has a test in the
`pickup_notification_tests` module of `src/ui/mod.rs`. Not covered by tests:
timer expiry and the recursive despawn of a decorated notification's children,
`PickupNotificationConfig::visible = false` combined with the new filters, the
at-capacity path with decorated or requested notifications, anchors other than
the four tested, and a custom item type.

Not verified: anything rendered. Placement and decoration are asserted on the
spawned `Node`s, not seen in a window.

Known limits (pre-existing, left unchanged to keep the defaults identical):
when the list is already at `max_notifications`, the oldest notification is
despawned but the new one is not spawned that frame; while `visible` is
`false` the pickup readers are not drained, so recent pickups can still notify
when it is turned back on.
