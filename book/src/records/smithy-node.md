# WishFinderSmithyNode

```cpp
typedef struct {
    uint32_t state;
    uint16_t category;
    uint16_t number;
    uint8_t reserved[2];
    uint16_t frame;
    uint8_t reserved_tail[4];
} WishFinderSmithyNode;
```

<!-- check: copy -->
```rust
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SmithyNode {
    pub state: u32,
    pub category: u16,
    pub number: u16,
    pub reserved: [u8; 2],
    pub frame: u16,
    pub reserved_tail: [u8; 4],
}
```

The Smithy row the player is on, filled by [`smithy_node`](../functions/smithy-node.md). It is 16
bytes, aligned to 4.

| Field | C++ | Rust | Description |
| --- | --- | --- | --- |
| `state` | `uint32_t` | `u32` | The Smithy window's whole state word (`uUIBlackSmith` +4). Its low bytes are `03 00` on the weapon and armor list. |
| `category` | `uint16_t` | `u16` | The list's equipment type (`uUIBlackSmith` +0x5c): a weapon type, 7 or higher, or an armor type 1 to 5. See [Equipment types](../reference/equipment-types.md). |
| `number` | `uint16_t` | `u16` | The number on the cursor's row. 0 for an empty row. |
| `reserved` | `uint8_t[2]` | `[u8; 2]` | Always 0. The game keeps no level on this list. |
| `frame` | `uint16_t` | `u16` | Counts every time WishFinder fills the node. Two reads with the same `frame` saw the same fill. |
| `reserved_tail` | `uint8_t[4]` | `[u8; 4]` | Always 0. |
