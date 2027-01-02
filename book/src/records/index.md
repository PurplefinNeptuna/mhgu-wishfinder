# Records

The three records the API passes, each 4-byte aligned.

| C++ | Rust | Size | Holds |
| --- | --- | --- | --- |
| [`WishFinderEntry`](entry.md) | `Entry` | 64 bytes | One item: its key, up to four materials and its name. |
| [`WishFinderSmithyNode`](smithy-node.md) | `SmithyNode` | 16 bytes | The Smithy row the player is on. |
| [`WishFinderWeapon`](weapon.md) | `Weapon` | 8 bytes | One weapon at one level. |

The table itself, [`WishFinderApi`](api.md), is listed with the functions.
