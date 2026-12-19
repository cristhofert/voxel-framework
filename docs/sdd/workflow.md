# SDD Workflow — `voxel-framework`

> Spec-Driven Development, applied to this repo. Read this once before contributing a substantial change. For trivial work, see [`conventions.md`](./conventions.md) — most fixes don't need this flow.

## TL;DR

```
substantial change?
  ├── no  → write the code, open a PR, done.
  └── yes → create openspec/changes/<name>/ and write, in this order:
            ├── proposal.md       (intent, scope, tradeoffs)
            ├── specs/<capability>/spec.md   (delta: Given/When/Then + RFC 2119)
            ├── design.md         (architecture, decisions)
            ├── tasks.md          (numbered checklist)
            ├── implement         (mark tasks [x] as they are done)
            ├── verify-report.md  (what was run, what was looked at, what was not checked)
            └── after the release: archive
```

There is no tool that generates these files. A person or an AI agent writes them by hand, following this document. The files in `openspec/` are the only record: they are versioned in git and reviewed in the same PR as the code.

## Phase reference

`<c>` is the change folder, `openspec/changes/<change-name>/`.

| Phase | Reads | Writes |
|---|---|---|
| explore (optional) | the code | `<c>/exploration.md` |
| propose | exploration, if there is one | `<c>/proposal.md` |
| spec | proposal | `<c>/specs/<capability>/spec.md` |
| design | proposal | `<c>/design.md` |
| tasks | spec + design | `<c>/tasks.md` |
| apply | tasks + spec + design | the code; marks `[x]` in `tasks.md` |
| verify | spec + tasks | `<c>/verify-report.md` |
| archive | all of the above | see [Archiving](#archiving) |

`openspec/config.yaml` holds the project context and the rules for each artifact (for example: a proposal states the impact on consumers; a design documents system order changes).

### Delta specs

A change does not edit `openspec/specs/` directly. It writes a **delta**: a `spec.md` per affected capability that holds only the requirements the change adds or modifies.

```markdown
# UI — delta for `<change-name>`

Adds requirements for <what> to the `ui` capability.
Existing requirements are unchanged.

### Requirement: <name>
<What the code MUST / SHOULD / MAY do.>

#### Scenario: <name>
- GIVEN <state>
- WHEN <action>
- THEN <result that MUST hold>
```

If the delta changes or removes an existing requirement, say so in its first paragraph and name the requirement.

### Verify

1. Run `cargo check` and `cargo test` (never `cargo build`).
2. Compare the result with each scenario of the delta. A scenario should be covered by a test; name the test in the report.
3. If the change draws something, look at it: see "Verifying visual changes yourself" in [`CONTRIBUTING.md`](../../CONTRIBUTING.md).
4. Write `verify-report.md`: the commands and their results, what was looked at, and **what was not checked**. Do not mark the verification task `[x]` without a report.

## The pull request

The whole change folder goes in the same PR as the code, with `README.md`, the changelog fragment (`changelog.d/<issue>.md`, see [`changelog.d/README.md`](../../changelog.d/README.md); `CHANGELOG.md` itself is not edited) and the rustdoc already updated. Public documents are not left for the archive step: the change is released from that PR.

Tick "Substantial change" in the PR template and name the folder.

## Archiving

A change is archived after the release that contains it is published. Several changes can be archived in one doc-only PR.

1. Move `openspec/changes/<name>/` to `openspec/changes/archive/YYYY-MM-DD-<name>/` (the date of the archive).
2. For each delta, append its requirements to `openspec/specs/<capability>/spec.md`. Create the file if the capability is new (title, `## Purpose`, `## Requirements`). Apply modified or removed requirements in place. Stop and ask before a destructive delta (a large removal or a breaking signature change).
3. Update the line `Source of truth: this file. Last updated by archive of ...` and, if the capability now covers more, its `## Purpose`.
4. Add `archive-report.md` to the archived folder: the request or issue, the release, which spec files received how many requirements, and anything that was never verified.
5. Check that `README.md` and `CHANGELOG.md` describe the change. If the change introduces or alters an invariant, check `docs/multiplayer-readiness.md` and any other audited doc.

`CLAUDE.md`, `AGENTS.md` and `CONTRIBUTING.md` are **agent-facing**: `AGENTS.md` changes when a consumer of the crate needs to know something new; the other two only when the conventions or build commands change.

## Picking up a change in progress

Read `openspec/changes/<change-name>/`. `tasks.md` shows what is done; the files that exist show the phase. Check the actual state of the code and the branch before trusting an old `tasks.md`.

## Why this exists

`voxel-framework` is a **library** — every public surface change ripples downstream to the games that use it. We've already had drift between `README.md`, `CLAUDE.md`, and the code (e.g., 3-LOD vs 2-LOD wording, stale plugin usage examples). The SDD flow exists to prevent that drift: the behavior is written down before the code, the PR carries both, and the accepted spec stays in `openspec/specs/`.

## Reference

- What counts as "substantial" for this repo: [`conventions.md`](./conventions.md)
- Project context and artifact rules: `openspec/config.yaml`
- Changes in progress and folder layout: [`openspec/changes/README.md`](../../openspec/changes/README.md)
- Accepted specs: [`openspec/specs/README.md`](../../openspec/specs/README.md)
- Releasing: [`../releasing.md`](../releasing.md)
