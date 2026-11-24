# Records

The two records the API passes, each 4-byte aligned.

| C++ | Rust | Size | Holds |
| --- | --- | --- | --- |
| [`WishFinderEntry`](entry.md) | `Entry` | 64 bytes | One item: its key, up to four materials and its name. |
| [`WishFinderSmithyNode`](smithy-node.md) | `SmithyNode` | 16 bytes | The Smithy row the player is on. |

The table itself, [`WishFinderApi`](api.md), is listed with the functions.
