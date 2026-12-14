# Design — `world-config-sections`

## WorldConfig

`lighting`, `skybox`, `LightingConfig`, `SkyboxConfigToml` and
`build_skybox_config` are deleted. `WorldConfig` has no
`deny_unknown_fields`, so serde already ignores `[lighting]` and `[skybox]`
in an old file; a test pins that, as `an_old_example_key_is_ignored` does
for `example`. `config.rs` no longer imports the skybox module.

`AsteroidConfigToml` gains `Serialize` and `PartialEq` so the manifest can
store it and tests can compare it. Its TOML shape does not change.

## WorldManifest

```rust
pub struct WorldManifest {
    pub schema_version: u32,          // 2
    pub world_name: String,
    pub seed: u64,
    pub spawn_position: [f32; 3],
    pub load_distance: f32,
    pub unload_distance: f32,
    #[serde(default)]
    pub asteroids: AsteroidConfigToml,
}
```

- `WorldManifest::from_config(&WorldConfig)` builds it;
  `WorldManifest::into_config(self) -> WorldConfig` turns it back.
  `from_world_dir` uses `into_config`, so the restored fields and the
  written fields cannot drift apart.
- Version-1 files read because serde ignores unknown fields and
  `asteroids` has a default. The reader does not reject other versions:
  the contract is the field list, and a later version that removes a field
  raises `schema_version` and documents it.
- `VoxelPaletteEntry`, `ItemEntry`, `RecipeEntry`, `DropEntry` and the
  palette/registry code are deleted.

## WorldManifestPlugin

Becomes a unit struct `WorldManifestPlugin` (World Data). Its system still
runs in `PostStartup`, reading `Res<WorldConfig>` and `Res<WorldDataDir>`:
that keeps it after `WorldConfigPlugin`'s `load_world_config` and after
`SettingsPlugin`'s `Startup` load, which may change the distances. No
schedule order changes.

There are no type parameters left, so the `PhantomData` and the
`voxel_type_name` argument go away. `voxel_type` was a free-form label
nobody read.

## Feature gates

`world::manifest`, its prelude export and `WorldConfig::from_world_dir` lose
`#[cfg(feature = "crafting")]`: nothing in them needs items or recipes any
more. The examples keep their `required-features` for their other uses.

## Docs

CONTRACT.md section 8 gets a rule: `world.json` holds the world's identity
(the field list) and is read back by `from_world_dir`; game data
(palette, items, drops, recipes) is not saved there. **Holds.**
README "World Configuration" drops the two sections and documents
`world.json`. `docs/architecture.md` loses the type parameters.
