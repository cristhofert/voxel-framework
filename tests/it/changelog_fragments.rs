//! Changelog fragments (issue #253): every pull request adds a file to
//! `changelog.d/`, and `scripts/collect-changelog.sh` turns them into the
//! dated section of `CHANGELOG.md` at release time.
//!
//! Each test copies the scripts into a temporary directory with a small
//! `CHANGELOG.md` and sample fragments, runs them there and checks the files
//! they leave. The repository itself is never touched.

#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CHANGELOG: &str = "\
# Changelog

Intro.

## [Unreleased]

## [0.1.0] - 2026-01-01

### Added

- First release.
";

struct Repo {
    dir: tempfile::TempDir,
}

impl Repo {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("scripts")).unwrap();
        fs::create_dir_all(root.join("changelog.d")).unwrap();
        let source = Path::new(env!("CARGO_MANIFEST_DIR"));
        for script in ["collect-changelog.sh", "release-preflight.sh"] {
            fs::copy(
                source.join("scripts").join(script),
                root.join("scripts").join(script),
            )
            .unwrap();
        }
        fs::write(root.join("changelog.d/README.md"), "How to write one.\n").unwrap();
        fs::write(root.join("CHANGELOG.md"), CHANGELOG).unwrap();
        Self { dir }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.dir.path().join(relative)
    }

    fn fragment(&self, name: &str, text: &str) {
        fs::write(self.path("changelog.d").join(name), text).unwrap();
    }

    fn changelog(&self) -> String {
        fs::read_to_string(self.path("CHANGELOG.md")).unwrap()
    }

    fn fragments_left(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.path("changelog.d"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn collect(&self, args: &[&str]) -> Output {
        Command::new("bash")
            .arg(self.path("scripts/collect-changelog.sh"))
            .args(args)
            .current_dir(self.dir.path())
            .output()
            .unwrap()
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The lines of the section that starts at the heading of `version`, up to
/// the next `## ` heading.
fn section<'a>(changelog: &'a str, version: &str) -> Vec<&'a str> {
    let start = format!("## [{version}] - ");
    let mut lines = changelog
        .lines()
        .skip_while(|line| !line.starts_with(&start));
    let heading = lines.next().expect("no section for the version");
    let mut section = vec![heading];
    section.extend(lines.take_while(|line| !line.starts_with("## ")));
    while section.last() == Some(&"") {
        section.pop();
    }
    section
}

fn is_iso_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
}

#[test]
fn collect_builds_a_dated_section_in_heading_order() {
    let repo = Repo::new();
    // File names out of order and headings out of order inside the files.
    repo.fragment(
        "260.md",
        "### Fixed\n\n- Fix from 260.\n\n### Added\n\n- Added by 260.\n",
    );
    repo.fragment(
        "253.md",
        "### Documentation\n\n- Docs from 253.\n\n### Added\n\n- Added by 253,\n  on two lines.\n",
    );
    repo.fragment("254.md", "### Migration\n\n- Move from 254.\n");

    let output = repo.collect(&["0.2.0"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let changelog = repo.changelog();
    let section = section(&changelog, "0.2.0");
    let date = section[0].strip_prefix("## [0.2.0] - ").unwrap();
    assert!(is_iso_date(date), "heading without a date: {}", section[0]);
    assert_eq!(
        section[1..],
        [
            "",
            "### Added",
            "",
            "- Added by 253,",
            "  on two lines.",
            "- Added by 260.",
            "",
            "### Fixed",
            "",
            "- Fix from 260.",
            "",
            "### Migration",
            "",
            "- Move from 254.",
            "",
            "### Documentation",
            "",
            "- Docs from 253.",
        ]
    );
}

#[test]
fn collect_leaves_unreleased_empty_and_only_the_readme() {
    let repo = Repo::new();
    repo.fragment("253.md", "### Changed\n\n- A change.\n");

    let output = repo.collect(&["0.2.0"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let changelog = repo.changelog();
    let unreleased: Vec<&str> = changelog
        .lines()
        .skip_while(|line| *line != "## [Unreleased]")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .collect();
    assert!(
        unreleased.iter().all(|line| line.trim().is_empty()),
        "text under [Unreleased]: {unreleased:?}"
    );
    // The new section comes right after [Unreleased], before the old release.
    let headings: Vec<&str> = changelog
        .lines()
        .filter(|line| line.starts_with("## "))
        .collect();
    assert_eq!(headings[0], "## [Unreleased]");
    assert!(headings[1].starts_with("## [0.2.0] - "));
    assert_eq!(headings[2], "## [0.1.0] - 2026-01-01");
    assert!(changelog.contains("Intro.\n"));
    assert!(changelog.contains("- First release.\n"));
    assert_eq!(repo.fragments_left(), ["README.md"]);
}

#[test]
fn collect_refuses_without_fragments() {
    let repo = Repo::new();

    let output = repo.collect(&["0.2.0"]);

    assert!(!output.status.success());
    assert_eq!(repo.changelog(), CHANGELOG);
}

#[test]
fn collect_refuses_an_unknown_heading_and_changes_nothing() {
    let repo = Repo::new();
    repo.fragment("253.md", "### Added\n\n- Fine.\n");
    repo.fragment("254.md", "### Security\n\n- Not a heading we use.\n");

    let output = repo.collect(&["0.2.0"]);

    assert!(!output.status.success());
    let message = stderr(&output);
    assert!(message.contains("254.md"), "{message}");
    assert!(message.contains("Security"), "{message}");
    assert_eq!(repo.changelog(), CHANGELOG);
    assert_eq!(repo.fragments_left(), ["253.md", "254.md", "README.md"]);
}

#[test]
fn check_passes_when_nothing_is_left_over() {
    let repo = Repo::new();

    let output = repo.collect(&["--check"]);

    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn check_names_a_leftover_fragment() {
    let repo = Repo::new();
    repo.fragment("253.md", "### Added\n\n- Forgotten.\n");

    let output = repo.collect(&["--check"]);

    assert!(!output.status.success());
    assert!(stderr(&output).contains("253.md"), "{}", stderr(&output));
}

#[test]
fn check_names_text_under_unreleased() {
    let repo = Repo::new();
    let changelog = CHANGELOG.replace(
        "## [Unreleased]\n",
        "## [Unreleased]\n\n- Written by hand.\n",
    );
    fs::write(repo.path("CHANGELOG.md"), changelog).unwrap();

    let output = repo.collect(&["--check"]);

    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("- Written by hand."),
        "{}",
        stderr(&output)
    );
}

#[test]
fn release_preflight_fails_on_a_leftover_fragment() {
    let repo = Repo::new();
    repo.fragment("253.md", "### Added\n\n- Forgotten.\n");
    let git = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(repo.dir.path())
        .status()
        .unwrap();
    assert!(git.success());

    let output = Command::new("bash")
        .arg(repo.path("scripts/release-preflight.sh"))
        .arg("0.2.0")
        .env("RELEASE_PREFLIGHT_ALLOW_DIRTY", "1")
        .current_dir(repo.dir.path())
        .output()
        .unwrap();

    assert!(!output.status.success());
    assert!(stderr(&output).contains("253.md"), "{}", stderr(&output));
}
