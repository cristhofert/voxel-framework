# Persistence — delta for `single-atomic-writer`

Modifies the requirement "Saved files are replaced atomically": the
inventory files join the list, the target rules of the inventory apply to
every saved file, and new files get default permissions. The scenarios
"Interrupted write keeps the previous file" and "A leftover temporary file is
ignored" are kept; three scenarios are added.

### Requirement: Saved files are replaced atomically

Every file the framework saves (chunk files, `player_data.json`,
`settings.json`, `world.json`, automation reports and the inventory files of
`save_inventory` / `save_player_inventory`) MUST be written by one writer: to
a temporary file in the target's directory, synced, and then renamed over the
target. A failure before the rename MUST leave the previous file unchanged
and MUST remove the temporary file. A temporary file left behind by an
interrupted process MUST NOT change what is loaded.

When the target is a symlink, the writer MUST replace the file the link
points to and MUST keep the link. A dangling link, a target that is not a
regular file, a read-only target and, on Unix, a target with more than one
hard link MUST be rejected with an error, leaving every file unchanged. An
existing target MUST keep its permissions; a new file MUST get the default
permissions of the platform (no file of the world is made private).

#### Scenario: Interrupted write keeps the previous file

- GIVEN a saved file with content A
- WHEN a new save of content B fails after the temporary file was written
  and before the rename
- THEN the file MUST still hold A
- AND no temporary file MUST remain in the directory

#### Scenario: A leftover temporary file is ignored

- GIVEN a saved chunk file and, next to it, a temporary file left by a crash
- WHEN the chunk is loaded and then saved again
- THEN the load MUST return the saved chunk
- AND the new save MUST succeed and replace the chunk file

#### Scenario: A symlinked save is updated through the link

- GIVEN a link `save.json` pointing to `../targets/save.json`
- WHEN a new content is saved at `save.json`
- THEN `save.json` MUST still be the same link
- AND `../targets/save.json` MUST hold the new content
- AND the temporary file MUST have been created in `targets/`

#### Scenario: A target that cannot be replaced safely is rejected

- GIVEN a read-only file, a directory, a dangling link or (Unix) a file with
  two hard links at the target path
- WHEN a save is written there
- THEN the save MUST fail
- AND no file MUST change and no temporary file MUST remain

#### Scenario: A new file is not private

- GIVEN no file at the target path
- WHEN a save is written there
- THEN the new file MUST have the permissions of a file created with
  `std::fs::write` in the same directory
