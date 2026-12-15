# Working on voxel-framework

This file is for agents and contributors changing the crate itself. To build a
game *with* the crate, read [`AGENTS.md`](./AGENTS.md) instead. This file is not
shipped in the published package.

## Read before you act

Only this file and `AGENTS.md` are loaded at the start of an agent session.
The rules below live in other files; open the file before doing the thing.

| Before you... | Read |
|---|---|
| open a pull request | [`.github/PULL_REQUEST_TEMPLATE.md`](.github/PULL_REQUEST_TEMPLATE.md): keep its sections and tick the SDD box |
| start a substantial change | [`docs/sdd/workflow.md`](docs/sdd/workflow.md), [`docs/sdd/conventions.md`](docs/sdd/conventions.md) and the per-artifact rules in `openspec/config.yaml` |
| prepare or publish a release | [`docs/releasing.md`](docs/releasing.md) |
| decide whether a change belongs in the framework, or whether it is breaking | [`CONTRACT.md`](CONTRACT.md); a pull request that moves the code toward one of its rules updates that rule's status |
| change something that is drawn | "Verifying visual changes yourself" below and [`docs/automation.md`](docs/automation.md) |

A rule for contributors belongs in this file or in one of the files of this
table. A rule written anywhere else is not read, so it is not followed.

## Commands

```sh
# Check for compile errors (use this instead of build)
cargo check
cargo check --example basic_world --features asteroid

# Run tests (no display required — tests use pure logic)
cargo test
cargo test <test_name>         # run a single test

# Run the bundled example (requires a display)
cargo run --example basic_world --features asteroid
```

**Never run `cargo build` after changes** — `cargo check` is sufficient and much faster.

`scripts/ci-local.sh` runs the checks of the GitHub "Rust CI" workflow on your
machine: without arguments, the determinism guard
(`scripts/check-determinism.sh`), format, clippy, check and tests; with `--full`, the whole
matrix, including each example with exactly its `required-features`
(`scripts/check-examples.sh`) and the MSRV lane when Rust 1.89.0 is installed.
Clippy runs with `-D warnings`: `type_complexity` and `too_many_arguments` are
allowed for the whole crate in `Cargo.toml` (`[lints.clippy]`), every other
warning fails CI. The Lint job pins Rust 1.99.1 so that a new release does not
fail it on its own; a local stable newer than that may report lints CI does
not. Raise the pinned version in its own pull request, with the fixes it asks
for.

The "Dependency audit" workflow (`.github/workflows/audit.yml`) runs
`cargo audit --deny yanked` on a freshly resolved lockfile every Monday and
when `Cargo.toml` changes. A failure there means a dependency got a security
advisory or was yanked, not that your change broke something: bump or pin the
dependency in its own pull request; when no fixed version can be reached
(an upstream crate pins the old one), add `--ignore <id>` to the workflow
with the reason next to it. Locally: `cargo install cargo-audit`, then
`cargo generate-lockfile && cargo audit --deny yanked`.

## Architecture

`voxel-framework` is a reusable **Bevy 0.18** library crate. Games depend on it and compose its plugins. It is **not** a game — there is no `main.rs`.

The 0.15 line has **Rust MSRV 1.89**: Bevy 0.18.1 and `bevy_ecs` declare
1.89.0. Verify with `cargo +1.89.0 check --locked --lib` and
`cargo +1.89.0 check --locked --lib --no-default-features`, not latest stable.
The dedicated Linux CI lane resolves its own lockfile because `Cargo.lock` is
ignored; a local locked check proves only that local dependency resolution.

### Plugin composition

The public architecture is a **flat Bevy plugin catalog**, not a hierarchy of
hidden super-plugins. Every plugin has one primary category:

| Category | Purpose |
|---|---|
| Engine | Foundation for streamable/renderable voxel worlds |
| World Data | Chunk generation, persistence, sources, manifests |
| Gameplay | Reusable rules/interactions: mining, placement, player, items, drops, crafting, mobs |
| Default Implementation | Replaceable UI/audio/visual defaults |
| Convenience | Compatibility bundles, input adapters, examples/prototyping helpers |

`src/plugin_category.rs` defines marker traits for those categories. They are
documentation/API classification markers; Bevy still composes everything
through the normal `Plugin` trait.

`VoxelCorePlugin` and `VoxelPlugin` are **Convenience** bundles kept for
compatibility and quick starts:

- `VoxelCorePlugin` composes Engine plugins plus the lightweight Gameplay
  primitives `MiningPlugin` and `PlacementPlugin`.
- `VoxelPlugin` composes `VoxelCorePlugin` plus selected defaults:
  `FragmentPlugin`, `SkyboxPlugin`, `SfxPlugin`, `HotbarPlugin` when `items` is
  enabled, and `UiPlugin`.

New domain behavior should not start in Convenience. Put it in Engine, World
Data, Gameplay, or Default Implementation first; use Convenience only to
compose/adapt existing pieces.

Games pick explicit plugins or use a convenience bundle:

```rust
// Historical core runtime convenience bundle
.add_plugins(VoxelCorePlugin::<DefaultVoxel>::new())
.add_plugins(GeneratorPlugin::<MyVoxel>::new())

// Quick-start convenience bundle for examples/prototypes
.add_plugins(VoxelPlugin::<DefaultVoxel>::new())
```

`GeneratorPlugin<V>` and `PersistencePlugin<V>` are always opt-in — they require the user to provide a `GeneratorResource<V>`.

### Generic voxel type `V: VoxelType`

The core data structures (`Chunk<V>`, `GeneratorPlugin<V>`, `MeshPlugin<V>`, etc.) are generic over any type implementing `VoxelType` (trait in `src/voxel.rs`). `DefaultVoxel` is the built-in neutral block palette (Air, Grass, Dirt, Stone, Sand, Wood, Leaves, …, Brick). The asteroid palette `AsteroidVoxel` and its generator are behind the `asteroid` feature.

### Module map

| Path | Purpose |
|---|---|
| `src/voxel.rs` | `VoxelType` trait, `DefaultVoxel`, `VoxelPalette` |
| `src/chunk/` | `Chunk<V>` (16³ flat-array), `ChunkCoord`, coordinate utilities, binary chunk files |
| `src/noise/` | Seed-based value noise, FBM, `hash3` — no external noise crates |
| `src/generator/` | `ChunkGenerator<V>` trait, `GeneratorPlugin`, `MultiGeneratorPlugin` (regions), `TerrainGenerator`; `asteroid.rs` behind the `asteroid` feature |
| `src/mesh/` | Greedy meshing (`generate_chunk_mesh`), `MeshPlugin`, LOD (`lod.rs`), neighbor-aware meshing |
| `src/world/` | Streaming (`loading.rs`), `ChunkManager`, `ViewerPosition`, `WorldConfig`, `WorldStorage`, `VoxelEdits`, world manifest, raycast, collision, occlusion, persistence, `WorldClock`, `InputBindings` and `InteractionCamera` |
| `src/interaction/` | Mining and placement rules (`MiningPlugin`, `PlacementPlugin`, `tick_mining`, `try_place_voxel`) and the mining overlay |
| `src/render/` | `RenderPlugin`, shared `StandardMaterial`, `ChunkMaterial`, terrain materials |
| `src/player/` | First-person player, grounded by default with free flight opt-in (`PlayerPlugin`, `spawn_player`, camera response, player data) |
| `src/content/` | Author-defined registries: `BlockRegistry`, `ItemRegistry`, `BlockDropRegistry` |
| `src/stats/` | `StatRegistry`, `StatSet`, `StatChanged` |
| `src/effects/` | `EffectRegistry`, `ActiveEffectSet` |
| `src/items/` | `Inventory`, `PlayerInventory`, `ContainerComponent`, `HotbarState`, `DroppedItem`, drops, death drops, inventory persistence (feature `items`) |
| `src/crafting/` | `CraftingRegistry`, `CraftingPlugin`, `CraftingUiPlugin` (feature `crafting`) |
| `src/mobs/` | `MobRegistry`, `MobPlugin`, `MobSpawnerPlugin` (feature `mobs`) |
| `src/ui/` | Crosshair, loading screen, hotbar, pickup notifications, pause and settings menus, retained HUD (`VoxelHudPlugin`), visor mode, fonts, text shadow |
| `src/pause.rs` | `PauseState`, `PausePlugin` |
| `src/settings.rs`, `src/settings/` | `SettingsPlugin`, the world's `settings.json`, game-registered settings |
| `src/lighting/` | `SceneLightingPlugin`, `DayCyclePlugin`, `HeadlampPlugin`, `PlacedLightsPlugin` |
| `src/skybox/` | `SkyboxPlugin` with `SkyboxMode` (starfield, plain colour, static layers) |
| `src/particles/` | `AmbientParticlesPlugin` |
| `src/audio/` | `SfxPlugin`, `SfxEvent`, `SfxRequest`, `PitchedSfxRequest`, `SfxFilter`, `DefaultAudioPlugin` |
| `src/fragments/` | `FragmentPlugin` for voxel fragment particles |
| `src/automation/` | `AutomationPlugin`, scripted steps, screenshots, remote endpoint (feature `automation`); `AutomationId` is always available |
| `src/headless.rs` | `HeadlessPlugins`, the stand-in for `DefaultPlugins` in tests |
| `src/plugin_category.rs` | Plugin category marker traits |
| `src/atomic_write.rs`, `src/profile.rs` | Internal: one-step file replacement, profiling spans |
| `src/prelude.rs` | The game-facing API: plugins, main resources, components, messages, traits |

### Key design decisions

- **Chunks are 16×16×16** (`CHUNK_SIZE = 16`), stored as a flat `Vec<V>` with index `x*256 + y*16 + z`.
- **Greedy meshing** merges coplanar faces of the same voxel type. LOD reduces detail by sampling at a larger step size. There are **2 LOD levels** (`src/mesh/lod.rs`): LOD 0 (step 1) for distance < 200 units, LOD 1 (step 2) for distance ≥ 200 units (`LOD0_MAX_DISTANCE = 200.0`).
- **World streaming** uses `ViewerPosition` (must be updated every frame by the game) to load/unload chunks via `ChunkLoadRequest` / `ChunkUnloadRequest` events.
- **Generators run on background threads** — `ChunkGenerator::generate` must not access the Bevy `World`.
- **Mining/Placement are pure functions** — `tick_mining`, `stop_mining`, `try_place_voxel`, `tick_placement` are called from the game's own systems; the plugins only initialize resources and message types.
- **TOML config** is loaded from `world.toml` in the working directory at startup. Missing file falls back to defaults.
- **`examples/` and `assets/` are tracked** — example sources and their demo assets live in the repo so `cargo run --example basic_world --features asteroid` works after a clean clone. The `assets/` entry in `.gitignore` only prevents new additions; existing files remain tracked.

### Bevy features used

The library depends on bevy with `default-features = false` and only enables: `bevy_asset`, `bevy_render`, `bevy_pbr`, `bevy_core_pipeline`, `multi_threaded`, `bevy_ui`, `bevy_text`, `bevy_sprite`, `bevy_state`, `bevy_audio`, `vorbis`. Games add `bevy_winit` and platform features themselves.

### Example features

Examples gate on features through `required-features` in `Cargo.toml`: for example `visual_check` requires `items,asteroid`, `basic_world` requires `items,crafting,asteroid` and `survival_terrain` requires `items,crafting,mobs`. `scripts/check-examples.sh` checks each example with exactly those features, as CI does.

## Verifying visual changes yourself

A change to anything drawn (menus, HUD, meshing, lighting) should be looked at,
not only tested. You can do that without asking a person to watch the screen:
the `automation` feature runs an example from a script and saves screenshots.

```sh
cargo run --example basic_world --features asteroid,automation -- \
    --automation examples/automation/pause_menu.json
```

1. Write or reuse a script under `examples/automation/`. To look at an
   optional presentation feature that no other example turns on (particles,
   static sky, lighting, crosshair styles, mining overlay, hotbar style, fonts,
   camera response), use `visual_check` and its flags with the
   `visual_check_*.json` scripts. Open the screen you
   changed with `key` / `ui_activate`, wait for it with `wait_until`, then
   `screenshot` and `ui_list`. Step reference: [`docs/automation.md`](docs/automation.md).
2. Run it. The process exits by itself; a non-zero status means a step failed.
3. Read `automation/report.json` first. If `ok` is false, the failing step and
   its error are there.
4. Open the PNGs in `automation/` and describe what is actually drawn. Check
   the thing you changed and also what sits next to it: alignment, wrapping,
   overlap, text that does not fit.
5. Use `automation/<name>.json` from `ui_list` to assert positions and sizes
   when a picture is not precise enough.

For an interactive session, start the example with `--automation-remote 15702`
and send `voxel.run` / `voxel.ui_list` requests to `127.0.0.1:15702`.

Limits to keep in mind: screenshots need a display and a GPU, so this runs on a
developer machine and not in CI; and a screenshot shows one frame, so motion
and timing still need other evidence. Say in the verify report what you looked
at and what you could not check. The `automation/` directory is git-ignored.

## Worktrees

Work happens in git worktrees, one per piece of work. The main checkout is
only the place they are created from.

1. **One worktree per piece of work.** An issue, a release, an SDD archive:
   each gets its own worktree and branch, under `.claude/worktrees/<name>`
   (git-ignored). Name both after the work, for example
   `.claude/worktrees/issue-105` on `claude/issue-105-settings-values`.
2. **The main checkout stays on `dev` and clean.** Do not edit, commit or
   switch branches there. Update it with `git pull --ff-only`.
3. **Do not remove a worktree or delete its branch on your own**, local or
   remote, not even after its pull request is merged. The owner of the
   repository asks for the cleanup. When asked, list the worktrees with the
   state of their pull requests first.
4. **Use the waiting time.** While one pull request waits for CI or for the
   release preflight (about 20 minutes each), start the next piece of work in
   another worktree. Two things do not run in parallel: `cargo` (one run at a
   time on the machine) and steps that depend on each other, such as two
   pull requests that edit `[Unreleased]` in `CHANGELOG.md`.
5. **Keep a baseline for "before".** For a visual change, take the "before"
   screenshot from a worktree on `origin/dev` (`.claude/worktrees/baseline`,
   detached; refresh it with `git switch --detach origin/dev`) and the
   "after" from the worktree of the change, with the same automation script.
   Put both in the verify report or the pull request.
6. **A publication uses its own clean worktree** at the exact commit the
   release preflight validated: [`docs/releasing.md`](docs/releasing.md)
   asks for a clean checkout of that commit, and the main checkout may have
   moved on.

Worktrees may share one build directory (`CARGO_TARGET_DIR`) to avoid
compiling Bevy once per worktree. Two worktrees at the same crate version
then reuse each other's test binary: before trusting a result, touch the
sources (`find src tests examples -name '*.rs' -exec touch {} +`) and check
that the number of tests run is the one you expect.

## Spec-Driven Development (SDD)

This repo uses **SDD** for substantial changes. The artifacts are files in `openspec/`, written by hand: no command generates them. See [`docs/sdd/workflow.md`](docs/sdd/workflow.md) for the full workflow and [`docs/sdd/conventions.md`](docs/sdd/conventions.md) for what counts as substantial.

**Quick reference**:
- Substantial change → create `openspec/changes/<change-name>/` and write proposal → delta spec → design → tasks, then implement, write `verify-report.md`, and archive after the release.
- Trivial change (typo, internal refactor, doc tweak that tracks an accepted spec) → straight to PR, no SDD.
- The change folder, `README.md` and `CHANGELOG.md` go in the same PR as the code, so docs don't drift from the spec.
- On archive, the delta specs are appended to `openspec/specs/<capability>/spec.md` and the folder moves to `openspec/changes/archive/`.

When uncertain, default to substantial and start by exploring (an optional `exploration.md`) — exploration is cheap.

## Incoming requests

At the start of a session, list open requests:

```sh
gh issue list --label game-request --state open
```

Evaluate each one. Implement it as a generic feature, never game-specific. When done, close it with a comment describing the new public API. If it cannot be done as a generic feature, comment why and label it wontfix.
