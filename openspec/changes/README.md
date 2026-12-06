# `openspec/changes/` — Active SDD Changes

Each subdirectory here is a **change in flight**: an SDD artifact bundle for one substantial modification to `voxel-framework`. After the release that contains the change is published, the folder is archived (moved to `archive/YYYY-MM-DD-<change-name>/`) and its delta specs are merged into `../specs/`.

When this directory holds only `archive/` and this file, no change is in flight.

## When to create a change

Create a change when the work is **substantial** under `docs/sdd/conventions.md`. Bug fixes, typos, internal refactors, and doc-only updates do **not** need a change — go straight to a PR.

## How to create one

Create the folder and write the files by hand, in the order of the layout below. No command generates them. Each step is described in [`docs/sdd/workflow.md`](../../docs/sdd/workflow.md); an archived change of similar size is a good model to copy.

## Layout per change

```
openspec/changes/<kebab-name>/
├── exploration.md          # optional: notes from looking at the problem first
├── proposal.md             # intent, scope, tradeoffs, rollback
├── specs/<capability>/spec.md   # delta specs (Given/When/Then + RFC 2119)
├── design.md               # architecture, decisions
├── tasks.md                # numbered checklist, marked [x] while implementing
├── verify-report.md        # what was run and looked at, and what was not checked
└── archive-report.md       # added when the change is archived
```

Some older archived changes also hold a `state.yaml`. It came from a tool that is no longer used; new changes do not need one.

Naming: `kebab-case`, descriptive, no version numbers. Examples: `add-block-state-metadata`, `region-generator-disambiguation`.

## Reference

- Workflow: [`../../docs/sdd/workflow.md`](../../docs/sdd/workflow.md)
- What counts as substantial: [`../../docs/sdd/conventions.md`](../../docs/sdd/conventions.md)
- Project context: `openspec/config.yaml`
- Archived changes: [`archive/`](archive/)
