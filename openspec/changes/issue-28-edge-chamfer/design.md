# Design

## Which edges

An edge between two faces of a voxel is chamfered when the voxel is solid and
opaque and nothing is drawn in front of either face (the two neighbors are
air). The rule reads the same from both faces, so the two faces always agree
on whether their shared edge is cut. Water-like voxels (not solid, or with
alpha below one) are never chamfered and never count as empty.

## Each face draws its half

The mesher works one face direction and one slice at a time. To keep that,
each face draws only its own half of a chamfer:

- the face itself, ending `width` short of each convex side;
- a strip from that cut edge to the middle of the chamfer;
- where two convex sides meet, a quad that is one third of the triangle
  joining the three chamfers of a voxel corner;
- where a chamfer ends against another voxel that does not continue it, half
  of the triangular cap that closes the cut.

The neighboring face draws the other halves by the same rules. The halves of
a strip are coplanar, so a chamfer is flat, with normal halfway between the
two faces (corner pieces: between the three).

## Greedy merging

Each mask cell carries four edge bits. A convex edge has nothing drawn beside
it, so the cell beside it is never in the mask: chamfered edges can only lie
on the outline of a merged quad. A quad may span cells with different bits as
long as each of its four sides is convex along its whole length or not at
all. With chamfers off all bits are zero and merging is exactly as before.
Flat surfaces keep merging; only their outline gains geometry.

## Caps and chunk borders

Edge bits need only voxels one step away on one axis, which the six face
neighbors provide (an unloaded neighbor reads as air, as for face culling).
Deciding whether a chamfer continues past the end of a quad needs a voxel
two steps away, which can fall in a chunk that only shares an edge or corner.
The mesher has no data for those, so it draws the cap. A cap is always safe:
it is either needed or hidden inside solid terrain.

## LOD

Only step 1 is chamfered. A LOD 1 cell stands for eight voxels and is seen
from 200 units away, where a cut of a fraction of a voxel is not visible.

## Verification approach

The tests check that chamfered meshes are closed surfaces: every triangle
faces along its vertex normal and the area vectors of all triangles add up to
zero, which a missing cap or a flipped triangle breaks. This holds with
T-junctions, which greedy meshes always have, unlike an edge-pairing test.

## Known limits

- T-junctions between strips of faces that merged differently, as elsewhere
  in the greedy mesh.
- Hidden caps at chunk edges and corners cost a few triangles.
- Baked ambient occlusion on a chamfer is the value of the face corner next
  to it, not sampled for the facet.
- Collision still uses full cubes, so a chamfered edge has a small gap
  between what is drawn and what is solid.
