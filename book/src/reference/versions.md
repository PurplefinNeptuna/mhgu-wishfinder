# Versions

| WishFinder | API version | What it has |
| --- | --- | --- |
| r142 and later | 8 | `weapon_step` answers the forge at every level the Forge list makes |
| r70 to r141 | 8 | Everything in this book, handed over as a table; `weapon_step` answers the forge only at level 1 |
| r18 to r69 | 7 | The same functions, exported by name only; nothing calls `wishfinder_on_register` |
| r7 to r17 | 1 to 6 | Fewer functions, exported by name only |

A later version only adds entries at the end of the table. So a plugin built for version 8 keeps
working with later WishFinder releases. It must call only the entries this book names.

The layout of [`WishFinderEntry`](../records/entry.md) has not changed since version 1.
