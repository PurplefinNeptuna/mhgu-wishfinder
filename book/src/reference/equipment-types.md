# Equipment types

The category in a key, and in every function that takes one, is the game's equipment type: the same
number the equipment box stores.

| Type | Equipment |
| --- | --- |
| 1 | Head armor |
| 2 | Chest armor |
| 3 | Arm armor |
| 4 | Waist armor |
| 5 | Leg armor |
| 6 | Talisman; the Decorations list uses it too |
| 7 to 21 | Weapons: the weapon table number + 7 (W00 is 7, W14 is 21) |
| 12 | Unused |
| 20 | Also the kinsect level-up key's category |

In play, long sword crafts have reported 14, an Insect Glaive upgrade 20 and a decoration 6.

The functions that take a weapon type ([`weapon_step`](../functions/weapon-step.md),
[`weapon_parent`](../functions/weapon-parent.md), [`weapon_owned`](../functions/weapon-owned.md))
refuse anything outside 7 to 21 and refuse 12.
