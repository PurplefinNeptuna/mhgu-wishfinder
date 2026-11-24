# Keys

A key names one item on the list and the Smithy screen that makes it. On the player's list, use the
key that screen reports. Then the item leaves the list when the player makes it.
`weapon_step`, `armor_piece` and `smithy_entry` fill entries with those keys already.

## Layout

| Bits | Part |
| --- | --- |
| 30 to 31 | kind |
| 24 to 29 | level, counted from 0 |
| 16 to 23 | equipment type |
| 0 to 15 | number |

Build a key with `wishfinder_key` (C++) or `key` (Rust):

<!-- check: copy -->
```cpp
static inline uint32_t wishfinder_key(uint8_t kind, uint8_t category, uint16_t number, uint8_t level) {
    return (uint32_t)(kind & 3) << 30 | (uint32_t)(level & 0x3f) << 24 | (uint32_t)category << 16 | number;
}
```

<!-- check: copy -->
```rust
pub const fn key(kind: u8, category: u8, number: u16, level: u8) -> u32 {
    (kind as u32 & 3) << 30 | (level as u32 & 0x3f) << 24 | (category as u32) << 16 | number as u32
}
```

Read the kind back with `wishfinder_key_kind` (C++) or `key_kind` (Rust), and compare it with the
named kinds:

<!-- check: copy -->
```cpp
enum {
    WISHFINDER_KIND_FORGE = 0,
    WISHFINDER_KIND_UPGRADE = 1,
    WISHFINDER_KIND_DECORATION = 2,
    WISHFINDER_KIND_KINSECT = 3,
};

static inline uint8_t wishfinder_key_kind(uint32_t key) {
    return (uint8_t)(key >> 30);
}
```

<!-- check: copy -->
```rust
pub const KIND_FORGE: u8 = 0;
pub const KIND_UPGRADE: u8 = 1;
pub const KIND_DECORATION: u8 = 2;
pub const KIND_KINSECT: u8 = 3;

pub const fn key_kind(key: u32) -> u8 {
    (key >> 30) as u8
}
```

## What each screen reports

When the player finishes an item, WishFinder builds a key from the Smithy's own fields. It takes the
screen's equipment type and the row's number and level.

| Screen | Kind | Equipment type | Number | Level |
| --- | --- | --- | --- | --- |
| Forge Weapons | 0 | weapon type | weapon number | the row's level, from 0 |
| Forge Armor | 0 | armor type | armor number | the row's level, from 0 |
| Decorations | 2 | 6 | the decoration's item ID | 0, or 1 for a decoration's second recipe |
| Upgrade Equipment | 1 | the piece's type | weapon or armor number | the level after the upgrade, from 0 |
| Kinsect level-up | 3 | 20 | the kinsect's ID, its `insectData` index (20 is Bullshroud) | the kinsect's level after it, from 0 |

A step from `weapon_step` uses the Forge Weapons row when the Forge list makes that level, and the
Upgrade Equipment row otherwise. Its level is always `level - 1`.

Weapon and armor numbers are the game's own, as in `arc/facility/blacksmith.arc`
(`weaponProcessW*`, `armorCreateA*`) and the equipment box. WishFinder doesn't check the row level
of an armor craft yet.

## What each finish clears

For weapons, the two kinds of one level work together:

- A forge clears only the kind 0 key at that level.
- An upgrade clears the kind 1 key and the kind 0 key at that level.
- The player's list holds a weapon level once. If one kind is listed already, `add` with the other
  kind changes nothing, and `target` replaces the listed one.

Bone Bludgeon 1 is made both ways: `0x00090026` forged, `0x40090026` upgraded from Bone Hammer 2.
[Forge or upgrade](../manual/adding.md#forge-or-upgrade) shows which one to list.

A key that matches nothing the Smithy reports still lists and still counts toward quests. It just
stays on the list when the item is made.

## Keys for your own entries

With [`sync`](../functions/sync.md), any key works, as long as it is unique within your own
entries.

## Where the game takes these numbers

For MHGU 1.4.0, addresses relative to the game's main module:

- The Forge list sets the equipment type at `0x6f2c90`. For weapons, it comes from the byte table
  at `0x1650022`, by submenu entry: 7, 14, 8, 18, 9, 19, 10, 16, 15, 21, 20, 13, 11, 17. For the
  other entries, it is the submenu index + 1. `0x6fcabc` then looks the row up by type and number.
- Upgrade Equipment copies the selected box item's type at `0x6f7e2c`.
- The five armor classes' type getters return 1 to 5. Their name methods read text
  `10 * number + 0..4`, head first (`armorSeriesData`).
