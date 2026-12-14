# Exposed Faces Specification

## Purpose

Define the record of voxel faces exposed by edits (`src/world/`), which a game reads to treat cut faces differently from the original surface.

Source of truth: this file. Last updated by archive of `voxel-edit-path` on 2026-12-14.

## Requirements

### Requirement: Generated chunks have no exposed faces
A new chunk, and a chunk filled with `Chunk::set`, MUST report no exposed
faces. The record MUST be updated by the `voxel-edits` entry point and by
loading a saved chunk; `Chunk::set` MUST NOT update it.

#### Scenario: Generated floor
- GIVEN a chunk filled by a generator
- WHEN its record is read
- THEN `has_exposed_faces()` MUST be false

### Requirement: Removal exposes the neighbors' faces
When an edit function removes a drawn voxel, each drawn neighbor MUST get the face that looked at the removed voxel recorded, and no other face MUST change. Voxels that draw nothing MUST record nothing. Earlier records MUST be kept.

#### Scenario: Dig one voxel from a flat floor
- GIVEN a flat floor
- WHEN a surface voxel is removed
- THEN the voxel below MUST have its +Y face recorded and the voxels beside it their face towards the hole

#### Scenario: Dig deeper
- GIVEN a hole one voxel deep
- WHEN the voxel below is removed
- THEN the faces recorded by the first removal MUST still be recorded

### Requirement: Filling covers faces again
When an edit function writes a drawn voxel, the neighbors' faces towards it MUST leave the record, and the written voxel MUST have no exposed faces. Replacing a drawn voxel with another, or placing one on untouched terrain, MUST record nothing.

#### Scenario: Fill the hole
- GIVEN a hole with recorded faces around it
- WHEN a voxel is placed in the hole
- THEN the chunk MUST report no exposed faces

### Requirement: Chunk borders
A removal at a chunk border MUST record the face in the loaded neighbor chunk, mark that chunk dirty and write a `ChunkModified` for it. A neighbor chunk that is not loaded MUST be skipped without error.

#### Scenario: Border voxel
- GIVEN two loaded chunks side by side
- WHEN the first voxel of one is removed
- THEN the last voxel of the other MUST have the facing face recorded and that chunk MUST be dirty and remeshed

### Requirement: Vertex attribute
Every terrain mesh MUST have `ATTRIBUTE_FACE_EXPOSED` with one `Float32` per vertex: `1.0` on the vertices of a recorded face, including its chamfer geometry, and `0.0` elsewhere. A recorded face MUST NOT merge with a face that is not recorded.

#### Scenario: One recorded face
- GIVEN a lone voxel with its +X face recorded
- WHEN the chunk is meshed
- THEN only the vertices with normal +X MUST carry `1.0`

#### Scenario: No merge
- GIVEN a row of four voxels with the top of one recorded
- WHEN the chunk is meshed
- THEN the top MUST be three quads

### Requirement: Saved with the chunk
`save_chunk` MUST append the record as the marker `XFAC` and one byte per voxel only when the chunk has exposed faces; otherwise the file MUST be exactly `2 * CHUNK_VOLUME` bytes. `load_chunk` MUST restore the record, and MUST load a file without the section, with a truncated section or with another marker as a chunk without exposed faces and with its voxels and states intact.

#### Scenario: Round trip
- GIVEN a chunk with recorded faces
- WHEN it is saved and loaded
- THEN the record MUST be equal

#### Scenario: Older file
- GIVEN a file with only voxel and state bytes
- WHEN it is loaded
- THEN the chunk MUST report no exposed faces
