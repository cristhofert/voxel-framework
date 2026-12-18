# CLAUDE.md

Use the AGENTS.md, and CONTRIBUTING.md for the workflow of this repository.

The local build helpers (`t.sh` for the development cycle, `verify.sh`
before a push, `publish.sh` for a release, `sweep.sh` to trim the shared
`target/`) are in `scripts/dev/`; see "Local helper scripts" in
CONTRIBUTING.md. Run cargo only through them, never bare `cargo`.

`sweep.sh` needs cargo-sweep (`cargo install --locked cargo-sweep`). Run
`scripts/dev/sweep.sh` when no cargo is running (it refuses otherwise); it
removes what uninstalled toolchains built, then the oldest artifacts until
the target is under 18GB (`SWEEP_MAXSIZE`). `--dry-run` only reports.

@AGENTS.md
@CONTRIBUTING.md
