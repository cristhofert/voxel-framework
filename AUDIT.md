# voxel-framework audit

Date: 2026-12-14. Commit audited: `be30c0d` (`dev`, clean tree), crate version
0.15.0 (published the same day). Method: reading the sources, docs, CI and
`openspec/`; clippy (both CI lanes plus `pedantic`/`nursery`), rustdoc with
`-D warnings` and `-W missing_docs`, the test suites and a timed `cargo check`,
run one at a time on this machine (results in §8 and §9). Nothing was run in a
window. This audit follows the one of 2026-12-11 (never merged; its branch
was deleted on 2026-12-15); §0 says what became of its findings.

## Summary

0.15.0 closed every critical and important finding of the previous audit:
the 9 + 1 inventory is enforced with private fields, the input adapters
break one voxel and place the held item, the space-game defaults are gone or
behind the `asteroid` feature, the registries are the game data the engine
reads, persistence is atomic and versioned, the prelude is trimmed, and CI
runs clippy, rustfmt and every example with its own features. `CONTRACT.md`
exists and its rules are marked Holds almost everywhere.

The code is in good shape: both clippy lanes and rustdoc pass with
`-D warnings`, 1,240 tests pass with all features and 883 without default
features (one timing probe is ignored on purpose), there are 18 panicking
calls outside tests and no `TODO` or `dead_code` allowance.
No finding of this audit is critical. What is left is mostly **drift
around the code**: contributor and agent documents describe the 0.14 layout,
107 Rust snippets in the docs are never compiled, `CONTRACT.md` has two
stale statuses, and the plugin-direction rule is Pending without an issue.
Two design points carry over from the last audit: the remaining module
cycles, and one 72k-line crate with mandatory audio and UI.

There are no open issues or pull requests.

---

## 0. Findings of 2026-12-11

| Finding | State on 2026-12-14 |
|---|---|
| C1 inventory contract not in code | Fixed (#176, #183): `PlayerInventory` 9 + 1, private fields, `HotbarLayoutPlugin` for other sizes |
| C2 game rules in the input adapters | Fixed (#173, #174, #175, #195): one voxel, held item, pause and input ownership |
| C3 space-mining defaults | Fixed (#177, #178): neutral `DefaultVoxel`, grounded player, plain sky, `asteroid` feature |
| I1 two data models | Fixed (#179): registries for game data, traits for the engine; `PlayerHealth` and `StatusEffect` removed |
| I2 hidden dependencies and cycles | Partly (#180): the `ui` cycles and the day-cycle dependency are gone; 20 cycle edges remain, see I3 below |
| I3 input gaps | Fixed (#181): `InputAction`, `InputBindings`, `InteractionCamera` |
| I4 persistence safety | Fixed (#182); one inconsistency remains, see I5 below |
| I5 public surface | Fixed (#183, #208): game-facing prelude (251 lines), `VoxelEdits` |
| I6 CI | Fixed (#184) |
| I7 decorative configuration | Fixed (#185) |
| Minor: stale crate docs | Partly: `src/player/mod.rs` and `src/items/inventory.rs` fixed; `src/lib.rs:80` and `:96` still wrong |
| Minor: overlapping lighting plugins | Fixed: `DayCyclePlugin` is in `lighting/` |
| Minor: two "effects" names | Fixed: `player::effects` removed |
| Minor: categories only markers | Unchanged (by design; `CONTRACT.md` §10 states it) |
| Minor: u8 voxel ids | Written down in `CONTRACT.md` §2 (Holds) |
| Minor: embedded fonts | Unchanged: 1.8 MB of Noto fonts in `src/ui/` |
| Minor: examples without `[[example]]` | Unchanged: `player_focus` and `ui_styling` |

---

## Findings by severity

### Critical

None.

### Important

#### I1. Contributor and agent documents describe 0.14

The public guide (README, AGENTS.md, rustdoc) was kept in step by each pull
request, but the documents around it were not:

- `CONTRIBUTING.md:116` says `DefaultVoxel` is "Air, Rock, IronOre,
  SiliconCrystal, RareMineral" (that is `AsteroidVoxel`);
  `CONTRIBUTING.md:129` calls the player a "6DOF jetpack player"; the module
  map (`CONTRIBUTING.md:121-136`) lacks 13 of the 28 modules: `automation`,
  `content`, `crafting`, `effects`, `headless`, `interaction`, `lighting`,
  `mobs`, `particles`, `pause`, `settings`, `stats`, and still puts mining and
  placement in `src/world/` (`:127`). This is the file every contributing
  agent reads first.
- `CONTRACT.md:93-95` says stopping input when the window does not own it is
  **Pending (#195)**; #225 shipped it in 0.15.0 and #195 is closed.
- `CONTRACT.md:160` marks the dependency rule **Pending** without an issue
  number, against its own legend (`:11`, "Pending (#n)").
- `llms.txt:3` advertises "an optional 6DOF player"; the default is grounded.
- `src/lib.rs:80` ("Emits ChunkRequested events") and `src/lib.rs:96` ("a
  MeshBundle"), both reported on 2026-12-11.
- `openspec/specs/input/spec.md` (written by the 0.15.0 archive) says the
  capability lives in `src/input/`; the code is `src/world/bindings.rs` and
  `src/world/interaction_camera.rs`.
- `docs/multiplayer-readiness.md` was last audited at 0.13.10; 0.15 added
  `pause`, `interaction`, `world/voxel_edits.rs`, `world/storage.rs`,
  `world/clock.rs` and `headless`, and changed who writes voxels.

Fix: one doc-only pull request for the first six items; re-audit
`multiplayer-readiness.md` against the new modules in a second one.

#### I2. 107 Rust snippets in the docs are never compiled

`README.md` has 90 ` ```rust ` blocks, `docs/hud.md` 7, `AGENTS.md`,
`docs/hotbar.md`, `docs/automation.md` and `docs/drops.md` 10 more. None is
a doctest. A search of the README snippets for type names that no longer
exist found none today, but #148 (2026-12-09) already fixed a
`PlayerMovementConfig` example that did not compile, and 0.15 renamed or
removed dozens of names. Fix: compile them, for example a
`#[cfg(doctest)] #[doc = include_str!("../README.md")] struct ReadmeDoctests;`
per document (snippets that need a window marked `no_run`, fragments marked
`ignore` with a reason), so CI fails when an example drifts.

#### I3. Module cycles remain and the rule has no issue

`tests/module_cycles.rs` tolerates 20 edges that lie on cycles between
top-level modules: `world` ↔ `generator`, `world` ↔ `mesh`, `mesh` ↔
`render`, `mesh` → `generator`, `items` ↔ `audio`, `items` ↔ `interaction`,
`items` ↔ `content`, `items` → `player`, `interaction` → `player` /
`content`, `player` → `audio` / `stats`, `stats` → `content`, `audio` →
`interaction`. Several cross the categories of `CONTRACT.md` §10 the wrong
way: Engine `world` and `mesh` name World Data `generator`; Gameplay `items`
names the Default Implementation `audio` (`DropsPlugin` writes `SfxRequest`,
`SfxPlugin` reads `HotbarSelectionChanged`). The test stops new cycles, which
is good, but nothing tracks removing the old ones.

Fix: open an issue for §10 (#234, opened 2026-12-15) and work it down by pairs, cheapest first: move
the message types `audio` and `items` exchange into the lower module (or a
small `events` module), so `items` no longer names `audio`; then the
`world`/`generator`/`mesh` triangle, which needs the chunk lifecycle types in
`chunk` or `world` only.

#### I4. One 72k-line crate with mandatory audio and UI

- `cargo check --all-features --lib` spends **148 s** on this crate alone
  (dependencies already built; 6 jobs, 8 GB), and any edit recompiles all of
  it. The crate grew from 65k to 72k lines since the last audit. Largest
  files: `src/ui/hud.rs` 5,617 lines, `src/player/mod.rs` 5,014,
  `src/ui/pause_menu.rs` 3,369.
- Every game gets `bevy_audio` + `vorbis`, `bevy_ui` and `bevy_text`, even a
  headless tool or a game with its own UI and sound.

Fix, in order of cost: put audio and the default UI behind `audio` and `ui`
features enabled by default; split the three largest files by concern
(`hud` into definition / renderer / visor glue, `player` into movement /
roll / health); later, a workspace (`voxel-core`, `voxel-gameplay`,
`voxel-ui`) would make the §10 rule a compiler error and cut rebuilds.

#### I5. Two atomic writers with different file permissions

`src/atomic_write.rs` (165 lines) writes chunks, `player_data.json`,
`settings.json`, `world.json` and automation reports with default
permissions. The inventory (`src/items/persistence.rs:205-560`) has its own
writer on `tempfile` with private permissions on Unix and an explicit ACL on
Windows (`windows-sys`). `CONTRACT.md:139` records the difference but not a
reason. Two implementations of the same guarantee drift apart, and the
privacy choice is applied to one file of the world and not to the rest.

Fix: decide whether world files are private; then keep one writer
(`atomic_write`) with that permission policy, and drop the `tempfile` /
`windows-sys` dependencies from `items` if the inventory moves to it.

### Minor

- **NaN panics in collision.** `src/world/collision.rs:224` and `:339` use
  `partial_cmp(..).unwrap()` on penetration depths; a NaN position (a game
  writing `Player::velocity` from a division by zero) panics instead of
  being skipped. Use `total_cmp` as `src/player/mod.rs:1015` does.
- **Input types live in `world`.** `InputAction` and `InputBindings` are in
  `src/world/bindings.rs`, the Engine module, next to streaming; the
  capability is documented as `input`. A top-level `input` module would match
  the docs and the spec.
- **Code for unreleased builds.** `src/world/manifest.rs:25` and the test at
  `:270` accept an `asteroids` field "written by an earlier 0.15 development
  build"; no published version wrote it.
- **Deprecated alias.** `DefaultTerrainVoxel` (`src/voxel.rs:601`) can go in
  0.16.
- **Undocumented public items.** `-W missing_docs` reports 28, 11 of them in
  `src/content/mod.rs`. Adding `#![warn(missing_docs)]` would keep the count
  at zero once fixed.
- **Pedantic clippy.** 1,751 warnings with `pedantic` + `nursery`, mostly
  style. Two groups are worth adopting: `must_use_candidate` /
  `return_self_not_must_use` (372) on builders such as
  `StatDefinition::bounds`, where dropping the result is always a bug, and
  `missing_errors_doc` (44) on public functions returning `Result`.
- **Automation endpoint has no authentication.** It listens on
  `127.0.0.1` only (`src/automation/runtime.rs:435`) and only when the game
  enables it, but any local process can then drive the game. Say so in
  `docs/automation.md`.
- **Thinly tested hot paths.** `src/mesh/greedy.rs` has 7 tests for 1,415
  lines and `src/generator/terrain.rs` 4 for 419; meshing is also covered
  indirectly, but a property test (random chunks: no face between two solid
  voxels, every exposed face drawn once) would guard the core algorithm.
- **Embedded fonts and unregistered examples**, unchanged from the last
  audit (see §0).

---

## Section-by-section answers

### 1. Current state

0.15.0 is published (crates.io, tag `v0.15.0`, GitHub Release). `dev` is
at `be30c0d`; the 25 SDD changes of 0.15 are archived and
`openspec/changes/` holds no change in flight.

### 2. Game leakage

None in production code. The words of a particular genre (oxygen, ingot,
pickaxe, asteroid, starfield) appear in tests, doc examples, the opt-in
`asteroid` feature and the `Starfield` sky mode, which is opt-in. The demo
`DefaultItem` set (blocks, ores, ingots, three pickaxes) matches the
block-world contract of `CONTRACT.md` §1.

### 3. Public API

The prelude is 251 lines (`tests/prelude_surface.rs` guards it). 526 `pub`
struct fields remain, mostly configuration and themes, where public fields
are the API. `Player` keeps 38 public fields, including `velocity` and
`on_ground`; writing them is how a game applies knockback, so that is
acceptable, but it is the one gameplay component whose invariants a game can
break. `Chunk`, `Inventory`, `PlayerInventory` and `HotbarState` have
private fields.

### 4. Contract enforcement

`CONTRACT.md` matches the code except the two statuses in I1 (#195 done,
§10 without an issue). Spot checks: configuration is read only from
`world.toml` and the `WorldStorage` directory (§11, Holds: the only file
reads outside tests are those files and the automation script the game
passes); automation is inert unless enabled (Holds).

### 5. Plugin structure

Flat catalog with category markers. The bundles add only plugins; generic
plugins name no concrete type. The remaining cycles are I3.

### 6. Duplicated and dead code

No `dead_code` allowance, `TODO`, `FIXME` or `todo!()`. One deprecated alias.
Duplication: the two atomic writers (I5). 18 panicking calls outside tests:
the `MultiGeneratorPlugin` mutex and one-shot take, mesh-side
`unreachable!()` on matched indices, `Chunk::face` on an invalid index, the
material handles in `src/mesh/systems.rs:505-509` (set when the plugin
builds), and the two NaN-prone ones in collision (Minor).

### 7. Tests and examples

| Suite | All features | No default features |
|---|---|---|
| library | 1,207 | 853 |
| `headless` | 5 | 5 |
| `integration_tests` | 21 (+1 ignored timing probe) | 18 (+1) |
| `module_cycles` | 4 | 4 |
| `prelude_surface` | 3 | 3 |

All pass (doctests not re-run here; CI runs them). 13 examples, all checked
in CI with their own features.

### 8. Compiler and clippy warnings

| Command | Result |
|---|---|
| `cargo clippy --all-features --all-targets -- -D warnings` | OK (104 s) |
| `cargo clippy --no-default-features --all-targets -- -D warnings` | OK (63 s) |
| `cargo clippy --all-features --lib -- -W clippy::pedantic -W clippy::nursery` | 1,751 warnings, see Minor |
| `RUSTDOCFLAGS=-D warnings cargo doc --no-deps --all-features` | OK |
| `cargo rustdoc --all-features --lib -- -W missing_docs` | 28 warnings |

### 9. Compile time

See I4. `profile.dev` keeps `opt-level = 1` for the crate and `3` for
dependencies; the dev-dependency Bevy has no default features (#186).

### 10. Docs vs. code

The README, AGENTS.md and rustdoc were updated with each change and agree
with the code on every name checked. The drift is in CONTRIBUTING.md,
CONTRACT.md statuses, llms.txt, `src/lib.rs`, one archived spec and the
multiplayer audit (I1), and nothing compiles the snippets (I2).

### 11. Open GitHub issues

None.

---

## Proposed next steps (in order)

1. **Doc-only pull request for I1** (CONTRIBUTING module map and palette,
   CONTRACT statuses, llms.txt, `src/lib.rs` pipeline, `input` spec path).
   Small, and it fixes what agents read first.
2. **Compile the doc snippets (I2)**, so the next rename fails CI instead of
   a reader.
3. **Open the §10 issue and remove the `items` ↔ `audio` cycle (I3)**.
4. **Decide the permission policy and merge the writers (I5)**, together
   with the collision NaN fix.
5. **`audio` and `ui` features, then split `hud.rs` / `player/mod.rs`
   (I4)**: breaking for games that turn off default features, so plan it for
   0.16.

No issue has been created; each step above can become one when the owner
approves it.
