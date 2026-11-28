# Verify report

Run locally on 2026-11-28, step by step with `CARGO_BUILD_JOBS=1`.

| Check | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --lib` | 530 passed, 0 failed |
| `cargo test --test integration_tests` | 21 passed, 1 ignored (the probe) |
| `cargo test --doc -- mesh world::loading` | 9 passed |
| `cargo doc --no-deps --lib` | pass, no warnings |
| `cargo check --examples` | pass |
| `cargo check --lib --no-default-features` | pass |

Not run locally, left to CI: `--all-features`, the full doctest suite,
`cargo test --examples`, and the MSRV 1.89 lane.

The budget tests were written first and seen to fail (7 failures) against the
previous system. The readiness tests and the tests added after review were
written together with their code and were not observed failing.

Measurement (ignored `load_pacing_probe` test, headless, dev profile, 4,224
chunks, final code):

| World | Budget | Longest frame | Settled after |
|---|---|---|---|
| solid terrain | unlimited | 821 ms | 2.4 s |
| solid terrain | 64 (default) | 54 ms | 3.5 s |
| solid terrain | 32 | 33 ms | 4.6 s |
| asteroids | unlimited | 39 ms | 1.4 s |
| asteroids | 64 (default) | 44 ms | 1.4 s |

These are single runs on one machine; frame times vary by a few milliseconds
between runs.

A read-only independent review found no lost or stuck work and no requeue
loop. Confirmed and fixed: a broken intra-doc link that would have failed the
docs lane; `WorldReady` could fire one frame before neighbour remeshes entered
the queue; with no chunk material the queue never drained and `WorldReady`
would never fire; two README sentences overstated the behavior; the unlimited
test passed with the default budget. Tests were added for chunks without
geometry, unloaded coords, the flush-time queueing, the stalled queue and the
ordering between meshing and readiness. The probe was moved into
`tests/integration_tests.rs` so it does not add a test binary.

Not verified: anything in a real window. The probe has no renderer, so the
cost of uploading each mesh to the GPU is not measured, and whether the
loading bar now advances smoothly has not been observed.

Known limits: meshing still runs on the main thread; the default budget is
tuned on one machine in the dev profile; border edits can remesh their two
chunks on different frames under a small budget or a backlog.
