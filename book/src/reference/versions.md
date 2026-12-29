# Versions

| WishFinder | API version | What it has |
| --- | --- | --- |
| r146 and later | 8 | `weapon_step` answers the forge at every level the Forge list makes |
| r72 to r135 | 8 | Everything in this book, handed over as a table; `weapon_step` answers the forge only at level 1 |
| r69 and older | 7 | The same functions, exported by name only; nothing calls `wishfinder_on_register` |

A later version only adds entries at the end of the table. So a plugin built for version 8 keeps
working with later WishFinder releases. It must call only the entries this book names.

The layout of [`WishFinderEntry`](../records/entry.md) has not changed since version 1.
