# WishFinderWeapon

```cpp
typedef struct {
    uint16_t category;
    uint16_t number;
    uint8_t level;
    uint8_t reserved[3];
} WishFinderWeapon;
```

<!-- check: copy -->
```rust
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weapon {
    pub category: u16,
    pub number: u16,
    pub level: u8,
    pub reserved: [u8; 3],
}
```

One weapon at one level, filled by [`weapon_parent_full`](../functions/weapon-parent-full.md). It is 8
bytes, aligned to 4.

| Field | C++ | Rust | Description |
| --- | --- | --- | --- |
| `category` | `uint16_t` | `u16` | The weapon's [equipment type](../reference/equipment-types.md). |
| `number` | `uint16_t` | `u16` | The weapon number. |
| `level` | `uint8_t` | `u8` | The level, counted from 1. |
| `reserved` | `uint8_t[3]` | `[u8; 3]` | Always 0. |
