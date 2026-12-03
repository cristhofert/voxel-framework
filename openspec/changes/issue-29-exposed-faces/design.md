# Design

## Faces, not voxels

The record is per face: one byte per voxel with one bit per face direction.
A mined pit then shows fresh walls and floor while the top of the same voxels
stays weathered. It lives on the voxel whose face it is, in that voxel's
chunk. The array is allocated on the first recorded face, so untouched chunks
pay one pointer.

## Recorded by the edit functions, not by `Chunk::set`

Generators fill chunks with `Chunk::set`, so recording there would mark the
whole generated world. The record is written by `record_voxel_edit`, which
the world edit functions call after changing a voxel:

- removal (drawn → not drawn): each drawn neighbor gets the face that looked
  at the removed voxel;
- fill (→ drawn): the neighbors' faces towards it leave the record, since
  they are covered again;
- the edited voxel's own bits are cleared, since they described the voxel
  that was there.

"Drawn" is the mesher's rule (`color()[3] > 0`). The faces of a placed voxel
are not marked: the request is about surfaces uncovered by mining.

## Chunk borders

A removal at a chunk border marks a voxel in the neighbor chunk. That chunk
becomes dirty, so it is saved like any edited chunk even though its voxels
did not change, and it gets a `ChunkModified` so its mesh shows the fresh
face. A neighbor chunk that is not loaded is skipped; marking it would need
loading it.

## Vertex attribute and merging

`ATTRIBUTE_FACE_EXPOSED` is a `Float32` (`0.0` or `1.0`), constant over a
face. A float needs no flat interpolation and can be used directly as a blend
factor. Every terrain mesh has it, so the vertex layout does not depend on
whether a chunk was edited. The bit joins the merge key next to the chamfer
edge bits: an exposed face never merges with an original one, so mined areas
produce a few more quads. Chamfer geometry carries the flag of its face.

Built-in materials list the attributes they use, so they ignore this one.

## File format

The chunk file has no header: 4 096 voxel bytes, 4 096 state bytes, and
readers ignore anything after. The record is appended as the marker `XFAC`
plus 4 096 bytes, and only when the chunk has exposed faces, so:

- files of chunks without exposed faces are byte-identical to before;
- older files load with an empty record;
- a truncated section or an unknown marker loads as an empty record, like a
  truncated state section;
- a 0.13 reader ignores the section.

One byte per voxel instead of packed bits: 1 KB more per edited chunk, and
the section reads and writes like the two before it.

## Known limits

- Neighbors in unloaded chunks are not marked.
- The record never expires by itself.
- At LOD 1 a coarse cell reports the flag of its first voxel.
- Edits through `Chunk::set` are not recorded unless the game calls
  `record_voxel_edit`.
