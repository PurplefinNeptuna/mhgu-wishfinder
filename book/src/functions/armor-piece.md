# armor_piece

<!-- check: copy -->
```cpp
bool (*armor_piece)(uint32_t category, uint16_t number, WishFinderEntry *out);   // api->armor_piece
```

<!-- check: copy -->
```rust
pub fn armor_piece(api: &Api, category: u32, number: u16) -> Option<Entry>   // wishfinder.rs
```

Fills `out` with the craft of any armor piece: its key, its four materials and its name. WishFinder
reads it from its own copy of the game's armor tables.

Used in: [Adding what the player picked](../manual/adding.md), [Armor sets](../manual/armor-sets.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `category` | `uint32_t` | `u32` | The armor type: 1 head, 2 chest, 3 arms, 4 waist, 5 legs. |
| `number` | `uint16_t` | `u16` | The armor set's number. Not 0. |
| `out` | `WishFinderEntry *` | (returned) | The record to fill. See [WishFinderEntry](../records/entry.md). |

## Returns

`true` after filling `out`. In Rust, `Some(entry)`. `false` (`None`), with `out` untouched, when:

- `out` is not aligned to 4 bytes, or can't be written;
- `category` is not 1 to 5, or `number` is 0;
- the set has no piece of that type, or WishFinder's table isn't loaded yet.

## When to call

At any time, from any thread. It answers on the spot.

## Notes

The key is kind 0 at row level 0, the key the forge reports when the player makes the piece. For
Leather Headgear that is `0x00010001`.

All pieces of a set share one number across the five armor types. A blademaster set and its gunner
twin can share one recipe, and then both numbers give the same materials.

## Example

<!-- check: uses g_api PLAYER -->
```cpp
{{#include ../../../examples/cpp/example.cpp:armor_set}}
```

```rust
{{#include ../../../examples/rust/example.rs:armor_set}}
```
