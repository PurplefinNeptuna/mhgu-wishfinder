# WishFinderEntry

```cpp
typedef struct {
    uint32_t key;
    uint16_t items[4];
    uint8_t counts[4];
    char name[48];
} WishFinderEntry;
```

<!-- check: copy -->
```rust
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub key: u32,
    pub items: [u16; 4],
    pub counts: [u8; 4],
    pub name: [u8; 48],
}
```

One item on the list: its key, up to four materials and the name WishFinder's panel shows. It is
64 bytes, aligned to 4. Its layout hasn't changed since API version 1.

| Field | C++ | Rust | Description |
| --- | --- | --- | --- |
| `key` | `uint32_t` | `u32` | What the item is. See [Keys](../reference/keys.md). |
| `items` | `uint16_t[4]` | `[u16; 4]` | Game item IDs of up to four materials, 0 for an empty slot. |
| `counts` | `uint8_t[4]` | `[u8; 4]` | How many of each material. |
| `name` | `char[48]` | `[u8; 48]` | The name, UTF-8, ending in a 0 byte or cut at 47 bytes. |

WishFinder empties a material slot when it takes the entry if the item ID is 0, the ID is above the
game's last item, or the count is 0.

Some upgrades and armor crafts also cost points of a material type, such as Ore. The record has no
field for it: WishFinder finds the type from the key and lists it. A step with four empty slots can
still cost points.

`weapon_step`, `armor_piece` and `smithy_entry` write all 64 bytes, so you needn't clear the record
first. In Rust, `Entry::new(key, &[(item, count)], name)` builds one, and `Entry::EMPTY` is a blank
one.
