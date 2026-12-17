//! Replacing a saved file in one step.
//!
//! [`atomic_write`] writes the new bytes to a temporary file next to the
//! target, syncs it and renames it over the target, so a crash or a failed
//! write never leaves a half-written save: the previous file stays until the
//! new one is complete. Every file the framework saves goes through it:
//! chunk files, `player_data.json`, `settings.json`, `world.json`,
//! automation reports and the inventory files.

use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Replaces the file at `path` with `bytes`.
///
/// The bytes go to a temporary file in the target's directory
/// (`.{name}.{pid}.{n}.tmp`), which is synced and then renamed over the
/// target. The directory must exist.
///
/// - A symlink at `path` is followed: the file it points to is replaced and
///   the link is kept.
/// - An existing target keeps its permissions. A new file gets the default
///   permissions of the platform, like any file the process creates.
/// - A dangling link, a target that is not a regular file
///   ([`io::ErrorKind::InvalidInput`]), a read-only target
///   ([`io::ErrorKind::PermissionDenied`]) and, on Unix, a target with more
///   than one hard link ([`io::ErrorKind::InvalidInput`]) are rejected before
///   anything is written.
///
/// Concurrent writers leave one whole file, the last one renamed. Power-cut
/// durability, ownership, ACLs and extended attributes are not guaranteed.
///
/// # Errors
///
/// Returns the error of the step that failed. The previous file is then
/// unchanged and the temporary file is removed.
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    atomic_write_with(path, bytes, || Ok(()))
}

/// [`atomic_write`] with a hook run after the temporary file is synced and
/// before the rename; tests make it fail to simulate an interrupted write.
fn atomic_write_with(
    path: &Path,
    bytes: &[u8],
    before_rename: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let (target, permissions) = prepare_target(path)?;
    let temp = temporary_path(&target)?;
    let result = write_and_replace(&target, &temp, permissions, bytes, before_rename);
    if result.is_err() {
        // The rename did not happen (or failed): the temporary file is ours.
        let _ = fs::remove_file(&temp);
    }
    result
}

fn write_and_replace(
    target: &Path,
    temp: &Path,
    permissions: Option<Permissions>,
    bytes: &[u8],
    before_rename: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(temp)?;
    file.write_all(bytes)?;
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    file.sync_all()?;
    drop(file);
    before_rename()?;
    fs::rename(temp, target)
}

/// The file to replace, and its permissions when it exists.
///
/// A final symlink is resolved to the file it points to; a dangling link
/// fails. The checks run before any temporary file exists.
fn prepare_target(path: &Path) -> io::Result<(PathBuf, Option<Permissions>)> {
    // symlink_metadata tells an absent target from a dangling link.
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok((path.to_path_buf(), None));
        }
        Err(error) => return Err(error),
    };
    let target = if metadata.file_type().is_symlink() {
        resolved_link_target(path)?
    } else {
        path.to_path_buf()
    };
    let metadata = fs::metadata(&target)?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("'{}' is not a regular file", target.display()),
        ));
    }
    let permissions = metadata.permissions();
    if permissions.readonly() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("'{}' is read-only", target.display()),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.nlink() > 1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("'{}' has more than one hard link", target.display()),
            ));
        }
    }
    // The rename needs access to the directory only; also honor the file's
    // own write access. The probe never truncates and is closed at once.
    drop(OpenOptions::new().write(true).open(&target)?);
    Ok((target, Some(permissions)))
}

/// The path `path` names, with a final symlink resolved to the file it
/// points to. Paths that are not a symlink, or do not exist, are returned
/// unchanged. Loaders that read a saved file use it to read through the same
/// resolution the writer uses.
// Only the inventory loaders read through it today.
#[cfg_attr(not(feature = "items"), allow(dead_code))]
pub(crate) fn read_target(path: &Path) -> io::Result<PathBuf> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => resolved_link_target(path),
        Ok(_) => Ok(path.to_path_buf()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path.to_path_buf()),
        Err(error) => Err(error),
    }
}

fn parent_directory(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

/// Resolves a final-path symlink to the file it targets.
///
/// `fs::canonicalize` is deliberately avoided on Windows. On the Windows CI
/// runner `%TEMP%` mixes the 8.3 short name (`RUNNER~1`) with long-name
/// components, and canonicalizing a path that also crosses a relative
/// symlink target is the one place `GetFinalPathNameByHandleW` fails with
/// `ERROR_INVALID_NAME` (123). The target is instead resolved manually: the
/// link text is read verbatim, joined onto the link's directory when
/// relative, and then cleaned purely lexically (`.` dropped, `..` collapsed
/// against the component stack). Lexical normalization is exact here because
/// every component before a `..` is a real directory: the link's parent was
/// already reached by `symlink_metadata`.
#[cfg(windows)]
fn resolved_link_target(path: &Path) -> io::Result<PathBuf> {
    let raw = fs::read_link(path)?;
    let joined = if raw.is_absolute() {
        raw
    } else {
        parent_directory(path).join(raw)
    };
    Ok(lexically_normalize_windows(&joined))
}

/// Lexically normalizes a Windows path: drops `.` components, resolves `..`
/// against the component stack, and never pops past the prefix or root. Drive
/// and UNC prefixes are preserved with their original case.
#[cfg(windows)]
fn lexically_normalize_windows(path: &Path) -> PathBuf {
    use std::ffi::OsString;
    use std::path::Component;

    let mut prefix = PathBuf::new();
    let mut absolute = false;
    let mut stack: Vec<OsString> = Vec::new();
    // Leading/remaining `..` of a relative path (e.g. `a/../../b` → `../b`).
    let mut parents = 0usize;
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => {
                absolute = true;
                prefix.push(component.as_os_str());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if stack.pop().is_some() {
                    // Consumed one real component; the `..` is resolved.
                } else if absolute {
                    // Above the root: meaningless for absolute paths, drop it.
                } else {
                    parents += 1;
                }
            }
            Component::Normal(part) => stack.push(part.to_os_string()),
        }
    }
    let mut normalized = prefix;
    for _ in 0..parents {
        normalized.push("..");
    }
    for part in &stack {
        normalized.push(part);
    }
    normalized
}

/// Resolves a final-path symlink to the file it targets.
#[cfg(not(windows))]
fn resolved_link_target(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path)
}

/// `.{name}.{pid}.{n}.tmp` next to `path`. The counter keeps two threads of
/// one process that save the same file apart; the process id keeps two
/// processes apart.
fn temporary_path(path: &Path) -> io::Result<PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("'{}' does not name a file", path.display()),
        )
    })?;
    let mut temp_name = std::ffi::OsString::from(".");
    temp_name.push(name);
    temp_name.push(format!(
        ".{}.{}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    Ok(parent_directory(path).join(temp_name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn writes_a_new_file_and_leaves_no_temporary() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("save.bin");

        atomic_write(&path, b"new").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert_eq!(entries(dir.path()), ["save.bin"]);
    }

    #[test]
    fn replaces_an_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("save.bin");
        fs::write(&path, b"old content that is longer").unwrap();

        atomic_write(&path, b"new").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert_eq!(entries(dir.path()), ["save.bin"]);
    }

    #[test]
    fn interrupted_write_keeps_the_previous_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("save.bin");
        fs::write(&path, b"old").unwrap();
        let mut temporary_seen = false;

        let result = atomic_write_with(&path, b"new", || {
            // The new bytes are complete in a temporary file next to the
            // target, and the target is untouched.
            temporary_seen = entries(dir.path()).len() == 2;
            assert_eq!(fs::read(&path).unwrap(), b"old");
            Err(io::Error::other("interrupted"))
        });

        assert!(result.is_err());
        assert!(temporary_seen, "the bytes go to a temporary file first");
        assert_eq!(fs::read(&path).unwrap(), b"old");
        assert_eq!(entries(dir.path()), ["save.bin"]);
    }

    #[test]
    fn a_missing_directory_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing").join("save.bin");

        assert!(atomic_write(&path, b"new").is_err());
        assert_eq!(entries(dir.path()), Vec::<String>::new());
    }

    #[cfg(unix)]
    #[test]
    fn keeps_the_permissions_of_the_previous_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("save.bin");
        fs::write(&path, b"old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();

        atomic_write(&path, b"new").unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn a_new_file_gets_default_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let reference = dir.path().join("reference.bin");
        fs::write(&reference, b"any").unwrap();
        let path = dir.path().join("save.bin");

        atomic_write(&path, b"new").unwrap();

        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), mode(&reference));
    }

    #[test]
    fn read_only_and_directory_targets_are_rejected_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("save.bin");
        fs::write(&path, b"old").unwrap();
        let original = fs::metadata(&path).unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&path, readonly).unwrap();

        let result = atomic_write(&path, b"new");
        let bytes = fs::read(&path).unwrap();
        // Restore before asserting so the temp dir can be removed on Windows.
        fs::set_permissions(&path, original).unwrap();

        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(bytes, b"old");
        let sub = dir.path().join("sub");
        fs::create_dir(&sub).unwrap();
        assert_eq!(
            atomic_write(&sub, b"new").unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(entries(dir.path()), ["save.bin", "sub"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_hard_linked_target_is_rejected_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("save.bin");
        let alias = dir.path().join("alias.bin");
        fs::write(&path, b"old").unwrap();
        fs::hard_link(&path, &alias).unwrap();

        for target in [&path, &alias] {
            let error = atomic_write(target, b"new").unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        }
        assert_eq!(fs::read(&path).unwrap(), b"old");
        assert_eq!(entries(dir.path()), ["alias.bin", "save.bin"]);
    }

    /// Creates a file symlink, or returns `false` when the platform does not
    /// let this process (Windows without Developer Mode).
    fn symlink_file(target: &Path, link: &Path) -> bool {
        #[cfg(unix)]
        let result = std::os::unix::fs::symlink(target, link);
        #[cfg(windows)]
        let result = std::os::windows::fs::symlink_file(target, link);
        #[cfg(not(any(unix, windows)))]
        let result: io::Result<()> = Err(io::Error::from(io::ErrorKind::Unsupported));
        match result {
            Ok(()) => true,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::PermissionDenied | io::ErrorKind::Unsupported
                ) =>
            {
                eprintln!("skipping: symlinks are not available here: {error}");
                false
            }
            Err(error) => panic!("symlink creation failed: {error}"),
        }
    }

    #[test]
    fn a_symlinked_target_is_replaced_through_the_link() {
        let dir = tempfile::tempdir().unwrap();
        let targets = dir.path().join("targets");
        let links = dir.path().join("links");
        fs::create_dir(&targets).unwrap();
        fs::create_dir(&links).unwrap();
        let target = targets.join("save.bin");
        let link = links.join("save.bin");
        fs::write(&target, b"old").unwrap();
        let relative = Path::new("../targets/save.bin");
        if !symlink_file(relative, &link) {
            return;
        }

        let mut temporary_in_targets = false;
        let result = atomic_write_with(&link, b"new", || {
            temporary_in_targets = entries(&targets).len() == 2;
            Err(io::Error::other("interrupted"))
        });
        assert!(result.is_err());
        assert!(
            temporary_in_targets,
            "the temporary file is next to the target"
        );
        assert_eq!(fs::read(&target).unwrap(), b"old");
        assert_eq!(entries(&targets), ["save.bin"]);

        atomic_write(&link, b"new").unwrap();

        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_link(&link).unwrap(), relative);
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(fs::read(read_target(&link).unwrap()).unwrap(), b"new");
        assert_eq!(entries(&targets), ["save.bin"]);
        assert_eq!(entries(&links), ["save.bin"]);
    }

    #[test]
    fn a_dangling_link_is_rejected_and_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("save.bin");
        if !symlink_file(Path::new("missing.bin"), &link) {
            return;
        }

        assert!(atomic_write(&link, b"new").is_err());

        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(!dir.path().join("missing.bin").exists());
        assert_eq!(entries(dir.path()), ["save.bin"]);
    }

    #[test]
    fn concurrent_writers_leave_one_whole_file() {
        use std::sync::{Arc, Barrier};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("save.bin");
        atomic_write(&path, &[0; 4096]).unwrap();
        let barrier = Arc::new(Barrier::new(8));
        let writers: Vec<_> = (1..=8u8)
            .map(|byte| {
                let path = path.clone();
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    barrier.wait();
                    atomic_write(&path, &[byte; 4096]).unwrap();
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }

        let bytes = fs::read(&path).unwrap();
        assert_eq!(bytes.len(), 4096);
        assert!((1..=8).contains(&bytes[0]));
        assert!(bytes.iter().all(|&b| b == bytes[0]), "one whole snapshot");
        assert_eq!(entries(dir.path()), ["save.bin"]);
    }

    #[cfg(windows)]
    #[test]
    fn lexically_normalize_windows_collapses_dots_and_parents() {
        let cases = [
            // The CI shape: 8.3 short name + long dirs + relative `..` link target.
            (
                r"C:\Users\RUNNER~1\AppData\Local\Temp\.tmpX\links\..\targets\inv.json",
                r"C:\Users\RUNNER~1\AppData\Local\Temp\.tmpX\targets\inv.json",
            ),
            (
                r"C:\Users\app\.\links\inv.json",
                r"C:\Users\app\links\inv.json",
            ),
            (r"C:\a\b\..\..\c", r"C:\c"),
            (r"C:\a\..\..\..", r"C:\"),
            // Root-relative and plain relative paths stay clean.
            (r"\a\b\..\c", r"\a\c"),
            (r"a\b\..\..\..\c", r"..\c"),
            (r"..\a", r"..\a"),
            // Verbatim prefixes pass through untouched.
            (r"\\?\C:\a\..\b", r"\\?\C:\b"),
        ];
        for (input, expected) in cases {
            assert_eq!(
                lexically_normalize_windows(Path::new(input)),
                Path::new(expected),
                "normalizing {input}"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn lexically_normalize_windows_preserves_drive_and_unc_prefix_case() {
        let drive = lexically_normalize_windows(Path::new(r"c:\Temp\a\..\b.json"));
        assert_eq!(drive, Path::new(r"c:\Temp\b.json"));
        let unc = lexically_normalize_windows(Path::new(r"\\SERVER\Share\a\..\b.json"));
        assert_eq!(unc, Path::new(r"\\SERVER\Share\b.json"));
    }
}
