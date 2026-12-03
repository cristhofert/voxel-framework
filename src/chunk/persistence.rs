//! Binary chunk I/O — save and load chunks to/from raw binary files.
//!
//! ## File format
//!
//! ```text
//! [CHUNK_VOLUME bytes]  — voxel palette bytes (VoxelType::to_byte)
//! [CHUNK_VOLUME bytes]  — state bytes (optional, present when file >= 2 * CHUNK_VOLUME)
//! ```
//!
//! Voxels are stored in flat array order: `x * CHUNK_SIZE² + y * CHUNK_SIZE + z`.
//! State bytes follow in the same order.  Files from older versions (exactly
//! `CHUNK_VOLUME` bytes) are loaded without error — state bytes default to `0`.
//!
//! File name convention: `chunk_X_Y_Z.bin` where X, Y, Z are the [`IVec3`] chunk
//! coordinates.

use std::fs;
use std::io;
use std::path::Path;

use bevy::math::IVec3;

use super::storage::Chunk;
use super::{CHUNK_SIZE, CHUNK_VOLUME};
use crate::voxel::VoxelType;

/// Saves a chunk to a binary file.
///
/// Writes `2 * CHUNK_VOLUME` bytes: first the voxel palette bytes (one per
/// voxel via [`VoxelType::to_byte`]), then the state bytes in the same flat
/// array order.
///
/// A chunk with exposed faces ([`Chunk::has_exposed_faces`]) gets one more
/// section after those: the marker `XFAC` and `CHUNK_VOLUME` bytes, one per
/// voxel, from [`Chunk::exposed_faces`]. Chunks without exposed faces are
/// written exactly as before, and a reader that does not know the section
/// ignores it.
///
/// # Errors
///
/// Returns an [`io::Error`] if the file cannot be written (e.g., invalid path,
/// permission denied, disk full).
pub fn save_chunk<V: VoxelType>(chunk: &Chunk<V>, path: impl AsRef<Path>) -> io::Result<()> {
    let mut bytes = Vec::with_capacity(CHUNK_VOLUME * 2);
    for x in 0..CHUNK_SIZE {
        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                bytes.push(chunk.get(x, y, z).to_byte());
            }
        }
    }
    for x in 0..CHUNK_SIZE {
        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                bytes.push(chunk.get_state(x, y, z));
            }
        }
    }
    if chunk.has_exposed_faces() {
        bytes.extend_from_slice(&EXPOSED_FACES_MARKER);
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    bytes.push(chunk.exposed_faces(x, y, z));
                }
            }
        }
    }
    fs::write(path, &bytes)
}

/// Marks the optional section of a chunk file that holds the exposed-face
/// record: these four bytes, then one byte per voxel.
const EXPOSED_FACES_MARKER: [u8; 4] = *b"XFAC";

/// Loads a chunk from a binary file.
///
/// Reads the voxel palette bytes and (if present) the state bytes.  Files that
/// contain only [`CHUNK_VOLUME`] bytes (old format) are loaded with all states
/// defaulting to `0`.
///
/// # Errors
///
/// Returns an [`io::Error`] if:
/// - The file cannot be read.
/// - The file is smaller than [`CHUNK_VOLUME`] bytes.
pub fn load_chunk<V: VoxelType>(path: impl AsRef<Path>) -> io::Result<Chunk<V>> {
    let bytes = fs::read(path)?;
    if bytes.len() < CHUNK_VOLUME {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            format!(
                "chunk file too small: expected at least {} bytes, got {}",
                CHUNK_VOLUME,
                bytes.len()
            ),
        ));
    }

    let mut chunk = Chunk::<V>::new();
    let mut i = 0;
    for x in 0..CHUNK_SIZE {
        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                chunk.set(x, y, z, V::from_byte(bytes[i]));
                i += 1;
            }
        }
    }

    // Load state bytes if the file contains them (new format).
    if bytes.len() >= CHUNK_VOLUME * 2 {
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    chunk.set_state(x, y, z, bytes[i]);
                    i += 1;
                }
            }
        }
    }

    // Load the exposed-face record if the file has the whole section. A
    // missing, truncated or unrecognized section means no exposed faces.
    let section = &bytes[i.min(bytes.len())..];
    if bytes.len() >= CHUNK_VOLUME * 2
        && section.len() >= EXPOSED_FACES_MARKER.len() + CHUNK_VOLUME
        && section[..EXPOSED_FACES_MARKER.len()] == EXPOSED_FACES_MARKER
    {
        let mut i = EXPOSED_FACES_MARKER.len();
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    chunk.set_exposed_faces(x, y, z, section[i]);
                    i += 1;
                }
            }
        }
    }

    Ok(chunk)
}

/// Generates a filename for a chunk at the given coordinate.
///
/// The returned string has the format `chunk_{x}_{y}_{z}.bin`, where `x`, `y`,
/// and `z` are the integer components of the coordinate vector.
///
/// # Examples
///
/// ```
/// use bevy::math::IVec3;
/// use voxel_framework::chunk::persistence::chunk_filename;
///
/// assert_eq!(chunk_filename(IVec3::new(1, -2, 3)), "chunk_1_-2_3.bin");
/// ```
pub fn chunk_filename(coord: IVec3) -> String {
    format!("chunk_{}_{}_{}.bin", coord.x, coord.y, coord.z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::DefaultVoxel;

    /// Each test gets its own directory, removed on drop, so parallel or
    /// concurrent runs never share files.
    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().expect("create temp dir")
    }

    #[test]
    fn round_trip_save_load() {
        let dir = temp_dir();
        let path = dir.path().join("test_round_trip_chunk.bin");

        // Build a chunk with a variety of voxel types.
        let mut chunk = Chunk::<DefaultVoxel>::new();
        chunk.set(0, 0, 0, DefaultVoxel::Rock);
        chunk.set(1, 2, 3, DefaultVoxel::IronOre);
        chunk.set(15, 15, 15, DefaultVoxel::SiliconCrystal);
        chunk.set(8, 4, 12, DefaultVoxel::RareMineral);
        chunk.set(7, 7, 7, DefaultVoxel::Rock);

        // Save and reload.
        save_chunk(&chunk, &path).expect("save_chunk failed");
        let loaded = load_chunk::<DefaultVoxel>(&path).expect("load_chunk failed");

        // Verify every voxel matches.
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    assert_eq!(
                        chunk.get(x, y, z),
                        loaded.get(x, y, z),
                        "mismatch at ({x}, {y}, {z})"
                    );
                }
            }
        }
    }

    #[test]
    fn empty_chunk_round_trip() {
        let dir = temp_dir();
        let path = dir.path().join("test_empty_chunk.bin");

        let chunk = Chunk::<DefaultVoxel>::new();

        save_chunk(&chunk, &path).expect("save_chunk failed");
        let loaded = load_chunk::<DefaultVoxel>(&path).expect("load_chunk failed");

        // Every voxel should be Air.
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    assert_eq!(loaded.get(x, y, z), DefaultVoxel::Air);
                }
            }
        }
        assert!(loaded.is_empty());
    }

    #[test]
    fn chunk_filename_formatting() {
        assert_eq!(chunk_filename(IVec3::new(1, 2, 3)), "chunk_1_2_3.bin");
        assert_eq!(chunk_filename(IVec3::new(-5, 0, 10)), "chunk_-5_0_10.bin");
        assert_eq!(chunk_filename(IVec3::new(0, 0, 0)), "chunk_0_0_0.bin");
        assert_eq!(
            chunk_filename(IVec3::new(-100, -200, -300)),
            "chunk_-100_-200_-300.bin"
        );
    }

    #[test]
    fn load_too_small_file_returns_error() {
        let dir = temp_dir();
        let path = dir.path().join("test_small_chunk.bin");
        // Write fewer bytes than CHUNK_VOLUME.
        fs::write(&path, &[0u8; 100]).expect("write failed");

        let result = load_chunk::<DefaultVoxel>(&path);
        assert!(result.is_err());

        let err = result.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn load_nonexistent_file_returns_error() {
        let dir = temp_dir();
        let path = dir.path().join("test_nonexistent_chunk_xyz.bin");
        let result = load_chunk::<DefaultVoxel>(&path);
        assert!(result.is_err());
    }

    #[test]
    fn legacy_voxel_only_file_loads_with_zero_state() {
        let dir = temp_dir();
        let path = dir.path().join("legacy.bin");
        let mut bytes = vec![DefaultVoxel::Air.to_byte(); CHUNK_VOLUME];
        bytes[Chunk::<DefaultVoxel>::get_index(1, 2, 3)] = DefaultVoxel::Rock.to_byte();
        fs::write(&path, &bytes).unwrap();

        let loaded = load_chunk::<DefaultVoxel>(&path).expect("legacy file should load");
        assert_eq!(loaded.get(1, 2, 3), DefaultVoxel::Rock);
        assert_eq!(loaded.get_state(1, 2, 3), 0);
    }

    #[test]
    fn state_bytes_round_trip() {
        let dir = temp_dir();
        let path = dir.path().join("state.bin");
        let mut chunk = Chunk::<DefaultVoxel>::new();
        chunk.set(15, 0, 15, DefaultVoxel::IronOre);
        chunk.set_state(15, 0, 15, 200);

        save_chunk(&chunk, &path).unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().len(),
            (CHUNK_VOLUME * 2) as u64
        );
        let loaded = load_chunk::<DefaultVoxel>(&path).unwrap();
        assert_eq!(loaded.get_state(15, 0, 15), 200);
    }

    #[test]
    fn unknown_voxel_byte_loads_as_air() {
        let dir = temp_dir();
        let path = dir.path().join("unknown.bin");
        let mut bytes = vec![0u8; CHUNK_VOLUME];
        bytes[0] = 250;
        fs::write(&path, &bytes).unwrap();

        let loaded = load_chunk::<DefaultVoxel>(&path).unwrap();
        assert_eq!(loaded.get(0, 0, 0), DefaultVoxel::Air);
    }

    #[test]
    fn truncated_state_section_is_ignored() {
        // A write cut short after the voxel section keeps the voxels and
        // falls back to zero state instead of reading a partial state block.
        let dir = temp_dir();
        let path = dir.path().join("truncated.bin");
        let mut bytes = vec![DefaultVoxel::Rock.to_byte(); CHUNK_VOLUME];
        bytes.extend(std::iter::repeat_n(9u8, CHUNK_VOLUME / 2));
        fs::write(&path, &bytes).unwrap();

        let loaded = load_chunk::<DefaultVoxel>(&path).unwrap();
        assert!(loaded.is_fully_solid());
        assert_eq!(loaded.get_state(0, 0, 0), 0);
    }

    #[test]
    fn exposed_faces_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("exposed.bin");
        let mut chunk = Chunk::<DefaultVoxel>::new();
        chunk.set(1, 2, 3, DefaultVoxel::Rock);
        chunk.set_exposed_faces(1, 2, 3, 0b10_0101);
        chunk.set_exposed_faces(15, 15, 15, 0b1);

        save_chunk(&chunk, &path).unwrap();
        let loaded: Chunk<DefaultVoxel> = load_chunk(&path).unwrap();

        assert_eq!(loaded.exposed_faces(1, 2, 3), 0b10_0101);
        assert_eq!(loaded.exposed_faces(15, 15, 15), 0b1);
        assert_eq!(loaded.exposed_faces(0, 0, 0), 0);
        assert_eq!(loaded.get(1, 2, 3), DefaultVoxel::Rock);
        assert_eq!(
            std::fs::metadata(&path).unwrap().len() as usize,
            CHUNK_VOLUME * 3 + 4
        );
    }

    #[test]
    fn chunk_without_exposed_faces_is_written_without_the_section() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plain.bin");
        let mut chunk = Chunk::<DefaultVoxel>::new();
        chunk.set(1, 2, 3, DefaultVoxel::Rock);
        // A record that was set and cleared again leaves nothing to write.
        chunk.set_exposed_faces(1, 2, 3, 0b1);
        chunk.set_exposed_faces(1, 2, 3, 0);

        save_chunk(&chunk, &path).unwrap();

        assert_eq!(
            std::fs::metadata(&path).unwrap().len() as usize,
            CHUNK_VOLUME * 2
        );
        let loaded: Chunk<DefaultVoxel> = load_chunk(&path).unwrap();
        assert!(!loaded.has_exposed_faces());
    }

    #[test]
    fn truncated_or_unknown_exposed_section_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("exposed.bin");
        let mut chunk = Chunk::<DefaultVoxel>::new();
        chunk.set(1, 2, 3, DefaultVoxel::Rock);
        chunk.set_state(1, 2, 3, 5);
        chunk.set_exposed_faces(1, 2, 3, 0b11);
        save_chunk(&chunk, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();

        // Cut in the middle of the section.
        std::fs::write(&path, &bytes[..bytes.len() - 100]).unwrap();
        let loaded: Chunk<DefaultVoxel> = load_chunk(&path).unwrap();
        assert!(!loaded.has_exposed_faces());
        assert_eq!(loaded.get(1, 2, 3), DefaultVoxel::Rock);
        assert_eq!(loaded.get_state(1, 2, 3), 5);

        // A section with another marker.
        let mut other = bytes.clone();
        other[CHUNK_VOLUME * 2] = b'?';
        std::fs::write(&path, &other).unwrap();
        let loaded: Chunk<DefaultVoxel> = load_chunk(&path).unwrap();
        assert!(!loaded.has_exposed_faces());
        assert_eq!(loaded.get_state(1, 2, 3), 5);
    }
}
