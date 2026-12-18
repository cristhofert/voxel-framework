---
name: batch
description: Launches a batch of planned voxel-framework issues, one Claude session per issue in its own worktree and Herdr workspace, running /pair without a navigator. Ends with a summary; merges nothing.
disable-model-invocation: true
---

# Batch

Phase 2 only: the issues were planned with `/story` in the main session. Every rule the sessions follow is in "Working on an issue" and "Worktrees" in `CONTRIBUTING.md`; do not restate them in briefs.

## 1. Prepare

1. Run `scripts/dev/sweep.sh`. If it refuses because cargo is running, stop and tell me whose run it is.
2. Take the open issues labelled `planned`, or the ones I name. Read each issue's plan comment (the one with `## Files`). No such comment: skip the issue and list it in the summary.
3. Group by files. Two issues overlap when their Files lists share a path; only `CHANGELOG.md` does not count (`README.md` and `docs/*.md` do: their Rust blocks regenerate `tests/doc_snippets.rs`). Each group of overlapping issues is a queue: only its first issue runs in this batch, the rest wait for the next one, after my merges.
4. Show me the plan of the batch (runs now, queued, skipped) before launching anything.

## 2. Launch

Protected files (`.claude/`, `scripts/dev/`, `scripts/ci-local.sh`, `scripts/check-*.sh`) are never written by a batch session. If an issue's Files list names any, tell me before launching: the session does the rest and leaves them pending in its pull request, and I do that part from the main session on the same branch. Add "Leave <files>: the main session does them." to its brief.

At most 3 sessions at once (one builds, the shared target serializes the rest); start the next issue when one ends. For issue `<n>`:

```sh
herdr worktree create --workspace "$HERDR_WORKSPACE_ID" --branch claude/issue-<n>-<slug> \
  --base origin/dev --path <main checkout>/.claude/worktrees/issue-<n> --label "#<n> <short label>" --no-focus
herdr agent start i<n> --kind claude --pane <root pane> --timeout 60000 -- \
  --model claude-opus-5-5 --settings .claude/batch-settings.json --permission-mode dontAsk
herdr agent prompt i<n> "/pair no-navigator mode. Issue #<n>: the plan is its /story comment. Follow 'Working on an issue' in CONTRIBUTING.md." --wait --timeout 15000
herdr agent get i<n>    # must show working; if not, prompt again before moving on
```

Start, prompt and check as separate calls: chained in one command, `agent start` sometimes leaves no agent, and a prompt sent without `--wait` may stay unsent.

## 3. Follow and report

A session ends at "pull request open, CI green" or at a Stop, which it explains in an issue comment. Watch `herdr agent get`, `gh pr list --head claude/issue-<n>-<slug>` and `gh pr checks`. Never merge, never touch a session's worktree. At the end:

```
In pull request, CI green: #<issue> → <PR link>
Stopped: #<issue> → <reason> (<comment link>)
Skipped, no plan: #<issue>
Queued for the next batch: #<issue> (shares <file> with #<issue>)
```

Merges are mine, one by one; after each one, rule 3 of "Worktrees" applies.
