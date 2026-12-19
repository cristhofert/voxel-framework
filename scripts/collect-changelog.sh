#!/usr/bin/env bash
# Collects the changelog fragments of changelog.d/ into CHANGELOG.md.
#
#   scripts/collect-changelog.sh X.Y.Z   insert "## [X.Y.Z] - <today>" under
#                                        [Unreleased] and delete the fragments
#   scripts/collect-changelog.sh --check fail if a fragment is left or
#                                        [Unreleased] holds text
#
# The format of a fragment is described in changelog.d/README.md.

set -Eeuo pipefail

usage() {
    printf 'Usage: %s <version> | --check\n' "${0##*/}" >&2
}

if [[ $# -ne 1 ]]; then
    usage
    exit 2
fi

mode=collect
version=$1
if [[ $1 == --check ]]; then
    mode=check
    version=
elif [[ ! $1 =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?(\+[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?$ ]]; then
    printf 'error: version must be an unprefixed semantic version (for example, 0.8.0)\n' >&2
    usage
    exit 2
fi

repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)

python3 - "$mode" "$version" "$repo_root" <<'PY'
from datetime import date
from pathlib import Path
import re
import sys

mode, version, root = sys.argv[1], sys.argv[2], Path(sys.argv[3])
HEADINGS = ["Added", "Changed", "Removed", "Fixed", "Migration", "Documentation"]
changelog_path = root / "CHANGELOG.md"
fragment_dir = root / "changelog.d"


def fail(message):
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


lines = changelog_path.read_text(encoding="utf-8").splitlines()
try:
    unreleased = lines.index("## [Unreleased]")
except ValueError:
    fail("CHANGELOG.md has no '## [Unreleased]' heading")
next_section = next(
    (i for i in range(unreleased + 1, len(lines)) if lines[i].startswith("## ")),
    len(lines),
)
fragments = sorted(
    (path for path in fragment_dir.iterdir() if path.name != "README.md"),
    key=lambda path: path.name,
) if fragment_dir.is_dir() else []

if mode == "check":
    problems = [f"changelog.d/{path.name} was not collected" for path in fragments]
    problems += [
        f"CHANGELOG.md:{i + 1}: text under [Unreleased]: {lines[i]}"
        for i in range(unreleased + 1, next_section)
        if lines[i].strip()
    ]
    if problems:
        for problem in problems:
            print(f"error: {problem}", file=sys.stderr)
        print(
            "Run scripts/collect-changelog.sh X.Y.Z and keep [Unreleased] empty.",
            file=sys.stderr,
        )
        raise SystemExit(1)
    raise SystemExit(0)

if not fragments:
    fail("changelog.d/ has no fragment to collect")

entries = {heading: [] for heading in HEADINGS}
for path in fragments:
    if not path.is_file():
        fail(f"changelog.d/{path.name} is not a file")
    heading = None
    body = []

    def close():
        while body and not body[-1].strip():
            body.pop()
        if heading is not None and body:
            entries[heading].append(body.copy())
        body.clear()

    for number, line in enumerate(
        path.read_text(encoding="utf-8").splitlines(), start=1
    ):
        if re.match(r"#{1,6}\s", line):
            name = line[4:].strip() if line.startswith("### ") else None
            if name not in HEADINGS:
                fail(
                    f"changelog.d/{path.name}:{number}: unknown heading {line!r}; "
                    f"use '### ' with one of: {', '.join(HEADINGS)}"
                )
            close()
            heading = name
        elif heading is None:
            if line.strip():
                fail(
                    f"changelog.d/{path.name}:{number}: text before the first heading"
                )
        elif body or line.strip():
            body.append(line)
    close()

section = [f"## [{version}] - {date.today().isoformat()}", ""]
for heading in HEADINGS:
    if entries[heading]:
        section += [f"### {heading}", ""]
        for body in entries[heading]:
            section += body
        section.append("")

# The section goes right before the previous release, so any text left under
# [Unreleased] stays there for --check to report.
before = lines[:next_section]
while before and not before[-1].strip():
    before.pop()
if next_section == len(lines):
    section.pop()
updated = before + [""] + section + lines[next_section:]
changelog_path.write_text("\n".join(updated) + "\n", encoding="utf-8")
for path in fragments:
    path.unlink()
print(f"Collected {len(fragments)} fragment(s) into '## [{version}]' of CHANGELOG.md.")
PY
