# Versions

| WishFinder | API version | What it has |
| --- | --- | --- |
| r189 and later | 9 | Adds `weapon_parent_full`; the weapon functions and `smithy_node` take weapon types other mods add |
| r146 to r181 | 8 | `weapon_step` answers the forge at every level the Forge list makes |
| r72 to r135 | 8 | Everything else in this book, handed over as a table; `weapon_step` answers the forge only at level 1 |
| r69 and older | 7 | The same functions, exported by name only; nothing calls `wishfinder_on_register` |

A later version only adds entries at the end of the table. So a plugin built for version 8 keeps
working with later WishFinder releases. It must call only the entries this book names.

`wishfinder.h` and `wishfinder.rs` ask for version 9. To work with r181 and older too, accept version
8 and call `weapon_parent_full` only when `version` is 9 or more.

The layout of [`WishFinderEntry`](../records/entry.md) has not changed since version 1.
