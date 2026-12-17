# Inventory persistence — delta for `single-atomic-writer`

Modifies the requirement "Save replacement (P1)": the inventory saves through
the framework's one atomic writer (persistence spec, "Saved files are
replaced atomically"); new files are no longer private and the Windows ACL
and its `windows-sys` dependency are removed.

### Requirement: Save replacement (P1)
Signatures/schema MUST remain unchanged. Invalid source or serialized-DTO totals that overflow after item-byte decoding MUST yield InvalidInput before filesystem changes; runtime equality and the JSON schema remain unchanged. Missing parent directories MUST be created. The file MUST then be written by the framework's one atomic writer, with its rules (persistence spec, "Saved files are replaced atomically"): old bytes preserved on pre-replace failure, temps cleaned, whole JSON exposed atomically, never delete-old-first/direct-write fallback; existing Permissions/link survive symlink-following replacement; dangling/nonregular/readonly targets and Unix nlink>1 rejected (read-only as PermissionDenied, nonregular and multiply hard-linked as InvalidInput); new files get default permissions. Loading MUST follow a final symlink with the same resolution as saving. `items` MUST NOT add a dependency for this. Power-cut durability and ownership/ACL/xattrs SHALL NOT be guaranteed.
