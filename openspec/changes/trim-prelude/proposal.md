# A smaller prelude

Issue #183, from the audit of 2026-12-11 (finding I5). `src/prelude.rs`
re-exports almost every public name of the crate, including helpers that only
their own module uses (`sky_diamond_mesh`, `pick_weighted_index`,
`chunk_aabb`, `light_rotation`, ...) and systems that a plugin registers by
itself (`health_system`, `crosshair_target_system`, ...). `use
voxel_framework::prelude::*` therefore pulls hundreds of names into a game's
namespace, and every internal helper becomes part of what a game relies on
through the glob. `profile_span!` is `#[macro_export]`, so it shows at the
crate root of the documentation although it is an internal profiling aid.

Scope:

- The prelude keeps plugins, the main resources, components, messages,
  system sets and traits, the constants a game uses, and the free functions
  that are the documented game-facing API (mining and placement, raycast and
  voxel access, stats, effects, HUD values, crafting, spawning, chunk
  coordinates, the player systems documented for manual registration).
- It drops implementation helpers, systems that only their plugin registers,
  low-level algorithms (noise, mesh generation, chunk files, collision
  primitives, occlusion), and internal resources and constants. The full list
  is in `design.md` and in `CHANGELOG.md`.
- Every removed name stays `pub` at its module path
  (`voxel_framework::skybox::sky_brightness`, ...). Nothing is made
  `pub(crate)` in this change.
- `profile_span!` gets `#[doc(hidden)]`.
- Out of scope: `Chunk::states` and the single voxel edit path (#208 owns
  them; `record_voxel_edit` stays in the prelude until then); inventory and
  hotbar fields (#176); turning `pub mod`s or the glob re-exports of
  `items` into private modules.

Affected modules: `src/prelude.rs`, `src/profile.rs`; examples, tests,
README and rustdoc that used removed names through the prelude.

Consumer impact:

- **Breaking (0.15):** code that reaches a removed name through
  `voxel_framework::prelude::*` no longer compiles. The fix is one `use`
  line with the module path, listed per name in the changelog. No behavior
  changes.
- `profile_span!` still works as before; it is only hidden from the
  documentation.

Rollback: re-add the names to `src/prelude.rs`. No persistence format or
trait is touched.
