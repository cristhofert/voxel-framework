#!/usr/bin/env bash
# PreToolUse hook for batch sessions (loaded only through
# .claude/batch-settings.json). Blocks what the permission prefixes cannot
# see: forbidden git/gh/cargo forms anywhere in a compound command, and a
# rebase once the branch is on GitHub. Exit 2 = blocked, the reason goes back
# to the session on stderr. See "Working on an issue" in CONTRIBUTING.md.

input=$(cat)
read_field() { python3 -c 'import json,sys; d=json.load(sys.stdin); print(d.get("tool_input",{}).get("command","") if sys.argv[1]=="cmd" else d.get("cwd",""))' "$1" <<<"$input"; }
cmd=$(read_field cmd)
cwd=$(read_field cwd)
[ -n "$cmd" ] || exit 0

block() { echo "batch-guard: blocked: $1. This is not allowed in a batch session; if the issue needs it, it is a Stop condition (comment on the issue and end)." >&2; exit 2; }
has() { grep -Eq -- "$1" <<<"$cmd"; }

# One git/gh invocation never spans ; & | so [^;&|]* keeps a match inside one.
git_part='(^|[;&|(]\s*)git\b[^;&|]*'
has "${git_part}\bpush\b[^;&|]*(\s--force|\s-f\b|\s\+[^ ]|\s--delete\b|\s-d\b|\s:[^ ])" && block "force push or remote branch deletion"
has "${git_part}\bpush\b[^;&|]*(\s|:)(dev|main)(\s|$|[;&|])" && block "push to dev or main"
has "(^|[;&|(]\s*)gh\s+pr\s+merge\b" && block "merging a pull request"
has "${git_part}\bmerge(\s|$)" && block "git merge"
has "${git_part}\b(checkout|switch)\s+(-\S+\s+)*(dev|main|origin/dev|origin/main)(\s|$|[;&|])" && block "checking out dev or main"
has "\bworktree\s+remove\b" && block "removing a worktree"
has "${git_part}\bbranch\s+[^;&|]*(-d|-D|--delete)\b" && block "deleting a branch"
has "(^|[;&|(]\s*)(\S+=\S+\s+)*cargo(\s|$)" && block "bare cargo (use scripts/dev/t.sh, verify.sh)"

# Scripts a batch session may run, and Claude Code's own directory, are
# never written from Bash either: editing them would let a session run
# anything through an allowed command. Reading and running them is fine.
protected='(\.claude/|scripts/dev/|scripts/ci-local\.sh|scripts/check-[A-Za-z0-9_.-]*\.sh)'
has "(>|\btee\b|\bcp\b|\bmv\b|\brm\b|\bln\b|\binstall\b|\btruncate\b|\bsed\s+-i|\bgit\s+(mv|rm|checkout|restore|apply)\b)[^;&|]*${protected}" \
  && block "writing a protected file (.claude/, scripts/dev/, scripts/ci-local.sh, scripts/check-*.sh)"

# A rebase is allowed only before the branch's first push.
if has "${git_part}\brebase\b" && ! has "\brebase\s+--abort\b"; then
  branch=$(git -C "${cwd:-.}" branch --show-current 2>/dev/null)
  if [ -n "$branch" ] && git -C "${cwd:-.}" ls-remote --exit-code --heads origin "$branch" >/dev/null 2>&1; then
    block "rebasing $branch, which is already on GitHub"
  fi
fi
exit 0
