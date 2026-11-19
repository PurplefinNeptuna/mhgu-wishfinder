# Keys

A key names one item on the list. For the player's list it should be the key the Smithy reports
when the player makes the item, so the item leaves the list by itself. Build one with
`wishfinder_key` from the header:

<!-- check: copy -->
```c
static inline uint32_t wishfinder_key(uint8_t kind, uint8_t category, uint16_t number, uint8_t level) {
    return (uint32_t)(kind & 3) << 30 | (uint32_t)(level & 0x3f) << 24 | (uint32_t)category << 16 | number;
}
```

| Bits | Part |
| --- | --- |
| 30 to 31 | kind |
| 24 to 29 | level, counted from 0 |
| 16 to 23 | category, the equipment type |
| 0 to 15 | number |

Usually you don't build keys yourself: [`weapon_step`](../functions/weapon-step.md),
[`armor_piece`](../functions/armor-piece.md) and [`smithy_entry`](../functions/smithy-entry.md) fill
entries with the Smithy's own keys.

## What the Smithy reports

WishFinder builds a key from the Smithy's own fields when a craft finishes: the screen's category at
`uUIBlackSmith` +0x5c and the row's number and level.

| Screen | kind | category | number | level |
| --- | --- | --- | --- | --- |
| Forge Weapons | 0 | weapon type | weapon number | the row's level, counted from 0 |
| Forge Armor | 0 | armor type | armor number | the row's level, counted from 0 |
| Decorations | 2 | 6 | the decoration's item ID | 0, or 1 for the second recipe of a decoration that has two |
| Upgrade Equipment | 1 | the piece's type | weapon or armor number | the level after the upgrade, counted from 0 |
| Kinsect level up | 3 | 20 | the kinsect's ID (its `insectData` index; 20 is Bullshroud) | the kinsect's level after it, counted from 0 |

A weapon step from `weapon_step` uses the Forge Weapons row for a step the create table prices and
the Upgrade Equipment row for a process step, always with its own `level - 1`.

Weapon and armor numbers are the game's own, as in `arc/facility/blacksmith.arc`
(`weaponProcessW*`, `armorCreateA*`) and the equipment box. WishFinder does not
check the row level of an armor craft yet.

A key that matches nothing the Smithy reports still lists and still counts toward quests. It just
won't leave the list when the item is made.

## Keys for your own entries

With [`sync`](../functions/sync.md), any key that is unique within your own entries works.

## Where the game takes these numbers

For MHGU 1.4.0, addresses relative to the game's main module:

- The Forge list sets the category at `0x6f2c90`. For weapons it comes from the byte table at
  `0x1650022`, by submenu entry (7, 14, 8, 18, 9, 19, 10, 16, 15, 21, 20, 13, 11, 17); for the other
  entries it is the submenu index + 1. `0x6fcabc` then looks the row up by type and number.
- Upgrade Equipment copies the selected box item's type at `0x6f7e2c`.
- The five armor classes' type getters return 1 to 5, and their name methods read text
  `10 * number + 0..4`, head first (`armorSeriesData`).
