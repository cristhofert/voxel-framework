//! Replacing a saved file in one step.
//!
//! [`atomic_write`] writes the new bytes to a temporary file next to the
//! target, syncs it and renames it over the target, so a crash or a failed
//! write never leaves a half-written save: the previous file stays until the
//! new one is complete.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Replaces the file at `path` with `bytes`.
///
/// The bytes go to a temporary file in the same directory
/// (`.{name}.{pid}.{n}.tmp`), which is synced and then renamed over `path`.
/// The directory must exist. When `path` is an existing regular file its
/// permissions are kept. A symlink at `path` is replaced by a regular file.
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
    let temp = temporary_path(path)?;
    let result = write_and_replace(path, &temp, bytes, before_rename);
    if result.is_err() {
        // The rename did not happen (or failed): the temporary file is ours.
        let _ = fs::remove_file(&temp);
    }
    result
}

fn write_and_replace(
    path: &Path,
    temp: &Path,
    bytes: &[u8],
    before_rename: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(temp)?;
    file.write_all(bytes)?;
    if let Ok(metadata) = fs::metadata(path)
        && metadata.is_file()
    {
        file.set_permissions(metadata.permissions())?;
    }
    file.sync_all()?;
    drop(file);
    before_rename()?;
    fs::rename(temp, path)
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
    Ok(path.with_file_name(temp_name))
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
}
