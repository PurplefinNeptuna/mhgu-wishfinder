# Equipment types

The equipment type is the game's number for a kind of equipment, the same number the equipment box
stores. Keys hold it, and the functions take it as `category`.

| Type | Equipment |
| --- | --- |
| 1 | Head armor |
| 2 | Chest armor |
| 3 | Arm armor |
| 4 | Waist armor |
| 5 | Leg armor |
| 6 | Talisman; the Decorations list uses it too |
| 7 to 21 | Weapons: the weapon table's number + 7, so W00 is 7 and W14 is 21 |
| 12 | Unused |
| 25 to 31 | Weapons other mods add. 31 is the highest type the equipment box holds |
| 20 | Also the kinsect level-up key's category |

The weapon types, in the Smithy's own order:

| Weapon | Type |
| --- | --- |
| Great Sword | 7 |
| Long Sword | 14 |
| Sword and Shield | 8 |
| Dual Blades | 18 |
| Hammer | 9 |
| Hunting Horn | 19 |
| Lance | 10 |
| Gunlance | 16 |
| Switch Axe | 15 |
| Charge Blade | 21 |
| Insect Glaive | 20 |
| Light Bowgun | 13 |
| Heavy Bowgun | 11 |
| Bow | 17 |

Another mod picks the types of the weapons it adds. umhguex uses two:

| Weapon | Type |
| --- | --- |
| Accel Axe | 25 |
| Tonfas | 26 |

In play, long sword crafts have reported 14, an Insect Glaive upgrade 20 and a decoration 6.

[`weapon_step`](../functions/weapon-step.md),
[`weapon_parent_full`](../functions/weapon-parent-full.md),
[`weapon_parent`](../functions/weapon-parent.md) and
[`weapon_owned`](../functions/weapon-owned.md) take any weapon type in the table, and refuse the
others. WishFinder r181 and older refuse 25 to 31 too.
