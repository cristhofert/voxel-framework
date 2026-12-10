# Archive — 2026-12-09

Issue #163, released in 0.14.0 (PR #164). The delta modified the requirement
"Configured unload distance is kept" of `openspec/specs/ui/spec.md` in place:
its text now compares in whole chunks and keeps both distances on a match,
its scenario "Same render distance" is unchanged, and 2 scenarios were added
("Load distance that is not whole chunks", "Different render distance"). No
requirement was removed. `README.md` and `CHANGELOG.md` already described the
change when it was released; this archive changes no code and no public
document.

Never verified, from `verify-report.md`:

- No window was opened: the settings screen shows `9 chunks` for both 144 and
  150 units. The restart is covered by an end-to-end test through
  `SettingsPlugin`.
- Clippy, the MSRV lane and `--all-features` were left to CI locally; they
  passed in the CI of PR #164 and of the release.
