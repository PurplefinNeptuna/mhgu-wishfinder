# smithy_entry

<!-- check: copy -->
```cpp
bool (*smithy_entry)(WishFinderEntry *out);   // api->smithy_entry, wishfinder_smithy_entry
```

<!-- check: copy -->
```rust
pub fn smithy_entry(api: &Api) -> Option<Entry>   // wishfinder.rs
```

Fills `out` with the armor piece on the Smithy row the player is on. It reads the game's own row:
the key the forge reports for the piece, its four materials and its name.

Used in: [A list button](../manual/list-button.md), [Armor sets](../manual/armor-sets.md), [Following the Smithy cursor](../manual/smithy-cursor.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `out` | `WishFinderEntry *` | (returned) | The record to fill. See [WishFinderEntry](../records/entry.md). |

## Returns

`true` after filling `out`. In Rust, `Some(entry)`. `false` (`None`), with `out` untouched, when:

- `out` is not aligned to 4 bytes, or can't be written;
- the row is a weapon row;
- another mod has rewritten the row, so its number isn't the Smithy window's own;
- [`smithy_node`](smithy-node.md) would answer `false`.

## When to call

When the player presses your button on an armor row, from any thread. It answers on the spot.

## Notes

The key is kind 0, the armor type, the armor number and the row's level byte. A mod that steers the
game's armor list onto a piece, as KatSmithy's armor page does, can list that piece this way.

For a piece the cursor isn't on, use [`armor_piece`](armor-piece.md).

## Example

It returns a `Toggle` and plays the Smithy's tone through `finish`, both from the examples:

<!-- check: uses g_api PLAYER -->
```cpp
{{#include ../../../examples/cpp/example.cpp:toggle}}
```

```rust
{{#include ../../../examples/rust/example.rs:toggle}}
```

```cpp
{{#include ../../../examples/cpp/example.cpp:armor_piece}}
```

```rust
{{#include ../../../examples/rust/example.rs:armor_piece}}
```
