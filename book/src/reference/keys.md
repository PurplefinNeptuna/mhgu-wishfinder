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

## Kind 0 or kind 1

The kind is the Smithy screen the player makes the item on. That screen's finish is what takes the
item off the player's list, so a key with the wrong kind stays listed after the player makes it.

| Kind | The player makes it on | WishFinder's panel shows |
| --- | --- | --- |
| 0 | Forge Weapons or Forge Armor, from materials alone | `Craft: Bone Bludgeon lv1` |
| 1 | Upgrade Equipment, from a weapon or armor piece the player owns | `Upgrade: Bone Bludgeon lv1` |

Most weapon levels have one answer. Level 1 of a weapon you can forge is kind 0, and an upgrade from
the level below is kind 1. Some levels can be made both ways, and then the player's choice decides
the kind. Bone Bludgeon 1 is one of them. It is hammer type 9, weapon number 38, row level 0:

| The player picks | Key | Materials |
| --- | --- | --- |
| Forge it | `0x00090026` = `wishfinder_key(0, 9, 38, 0)` | Iron Ore (318) x3, Jumbo Bone (424) x3 |
| Upgrade Bone Hammer 2 into it | `0x40090026` = `wishfinder_key(1, 9, 38, 0)` | Iron Ore (318) x2, Mystery Bone (410) x2, Jumbo Bone (424) x1 |

The level in a key counts from 0, so the player's level 3 is row level 2. Bone Bludgeon 3, upgraded
from level 2, is `wishfinder_key(1, 9, 38, 2)` = `0x42090026`.

This builds both entries with nothing but the header. A screen of yours that offers forge and
upgrade adds the one the player picked:

<!-- check: uses g_api -->
```c
/* Bone Bludgeon 1 (hammer type 9, weapon 38, row level 0), made either way. */
bool list_bone_bludgeon(bool player_picked_upgrade) {
    WishFinderEntry forge = {
        wishfinder_key(0, 9, 38, 0), {318, 424, 0, 0}, {3, 3, 0, 0}, "Bone Bludgeon"};
    WishFinderEntry upgrade = {
        wishfinder_key(1, 9, 38, 0), {318, 410, 424, 0}, {2, 2, 1, 0}, "Bone Bludgeon"};
    return g_api->add(player_picked_upgrade ? &upgrade : &forge);
}

/* Reading a key back: the kind is the top two bits. */
bool is_upgrade(uint32_t key) { return key >> 30 == 1; }
```

For a level like this, [`weapon_step`](../functions/weapon-step.md) always fills the forge, kind 0.
No call returns the upgrade's materials when the level can also be forged, so the upgrade entry
takes them from your own screen's recipe, as above. The player's choice covers only the node they
picked. The steps on the way to it come from `weapon_step` as it answers them.

For weapons, the two kinds of one level interact:

- A forge clears only the kind 0 key at that level.
- An upgrade clears the kind 1 key and the kind 0 key at that level.
- The player's list holds a weapon level once. If one kind is listed already, `add` with the other
  kind changes nothing, and [`target`](../functions/target.md) replaces the listed one.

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
