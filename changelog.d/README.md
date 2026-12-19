# Changelog fragments

A pull request does not edit `CHANGELOG.md`. It adds its entry to this
directory, as one file of its own, so two pull requests never conflict on the
changelog.

- One Markdown file per pull request, named after its issue: `253.md`
  (or after the pull request number when there is no issue).
- Entries go under `### ` headings, using only these, in this order:
  `Added`, `Changed`, `Removed`, `Fixed`, `Migration`, `Documentation`.
  Leave out the headings you do not need. Nothing goes before the first
  heading.
- Write the entries as in `CHANGELOG.md`: bullets, wrapped lines indented.

```markdown
### Added

- `ExamplePlugin` does something new (issue #253).

### Fixed

- Something that was broken.
```

At release, `scripts/collect-changelog.sh X.Y.Z` puts every fragment under a
dated `## [X.Y.Z]` section of `CHANGELOG.md`, in the heading order above (files
in name order inside each heading), and deletes them. `--check`, which the
release preflight runs, fails while a fragment is left here or text sits under
`[Unreleased]`. The "Upgrading from X.Y.Z" notes are written by hand in the
release pull request, not in fragments. See `docs/releasing.md`.

This README is the only file that stays here between releases. The directory
is not part of the published package.
