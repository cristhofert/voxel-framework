# Proposal: one atomic writer for every saved file

## Intent

Item I5 of the 2026-12-14 audit (`AUDIT.md`): the framework has two atomic
writers. `src/atomic_write.rs` writes chunk files, `player_data.json`,
`settings.json`, `world.json` and automation reports with default
permissions. The inventory (`src/items/persistence.rs`) has its own writer on
`tempfile`, with private permissions on Unix and an owner-only ACL on Windows
(about 350 lines of `unsafe` `windows-sys` calls). `CONTRACT.md` §8 records
the difference without a reason. Two implementations of one guarantee drift
apart, and the privacy choice covers one file of the world and not the rest.

## Decision (by the repository owner)

- **Permissions: default.** No world file is private. A new file gets the
  permissions the platform gives any new file (the umask on Unix, the
  inherited ACL on Windows), as most game saves do. An existing file keeps
  its permissions.
- **Edge cases: the inventory's rules, for every file.** The single writer
  follows a symlink at the target and replaces the file it points to, keeping
  the link; it rejects a dangling link, a target that is not a regular file,
  a read-only target and, on Unix, a target with more than one hard link.

## Scope

| Area | Change |
|---|---|
| `src/atomic_write.rs` | Gains the target checks and the symlink resolution of the inventory writer (the manual, lexical resolution on Windows, kept for the `RUNNER~1` short-name case). |
| `src/items/persistence.rs` | Saves through `atomic_write`; still creates missing parent directories. The `tempfile` writer, the `windows_private` module and the failure-injection adapter are removed. Loading still resolves a final symlink the same way, now through `atomic_write`. |
| `Cargo.toml` | `items` no longer enables `tempfile` or `windows-sys`; both leave the dependency list (`tempfile` stays a dev-dependency for tests). |
| CI | The Windows job also runs the `atomic_write` tests (its name stays: `docs/releasing.md` cites it). |
| Docs | `CONTRACT.md` §8, README "Inventory persistence", `docs/releasing.md`, CHANGELOG. |

Out of scope: power-cut durability, ownership/ACL/xattr preservation and
hostile parent-directory races (not promised before, not promised now).

## Consumer impact

No API change: every function keeps its signature and every file its format.
Behavior changes a game could notice:

- A new inventory file is no longer private (0600 / owner-only ACL); it gets
  default permissions, like the rest of the world.
- Saving a chunk, `player_data.json`, `settings.json`, `world.json` or an
  automation report over a read-only file, a hard-linked file (Unix) or a
  dangling symlink now fails and logs the error instead of replacing it; a
  symlinked save file is now updated through the link instead of being
  replaced by a regular file.
- A game with `items` compiles two crates fewer (`tempfile` and its
  dependencies; `windows-sys` on Windows).

## Alternatives considered

- **Every file private.** Rejected by the owner: world saves hold no secret,
  every chunk write would pay the Windows ACL setup, and `tempfile` /
  `windows-sys` would become unconditional dependencies.
- **Keep atomic_write's rules** (replace a symlink, no checks). Rejected: the
  inventory would lose checks it has today.

## Rollback

Revert the pull request; no file format changes, so saves written by either
version load in the other.
