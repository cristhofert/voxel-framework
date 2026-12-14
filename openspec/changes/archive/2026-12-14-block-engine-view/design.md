# Design

`BlockDefinition` drops its `engine` field; `engine()` computes
`BlockEngineProperties::from_voxel(self.voxel)` and `snapshot()` uses
`engine()`. Computing on each call is cheap (six trait calls) and needs no
invalidation if the voxel type's answers depend on nothing else.

`BlockEngineProperties` keeps its public fields and `Serialize` /
`Deserialize`: it is the snapshot's value type, and a copy a caller edits
changes nothing in the engine. Only the constructors that existed to feed the
setter (`new`, `empty`) go; `from_voxel` stays.

Not a newtype or private fields: that would break snapshot consumers that
read the fields, for no gain once nothing can write the definition's value.
