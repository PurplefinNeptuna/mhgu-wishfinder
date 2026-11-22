# Weapon lines and chain targets

A weapon the player wants is often several steps away: the levels above the one they own, and,
when they own none of it, the weapon it is derived from. WishFinder lists such a line as separate
entries and ties them to the last one, the chain target. A line takes the shortest route: it starts
at the highest level still needed that the Forge list makes directly, so Super Nova 7 is Super Nova
5 (forged), 6 and 7, and Bone Bludgeon 3 is Bone Bludgeon 1 (forged), 2 and 3.

## Listing a line

1. Find the steps with [`weapon_step`](../functions/weapon-step.md), between the level
   [`weapon_owned`](../functions/weapon-owned.md) reports and the one the player wants. Start at
   the highest of them that comes back with key kind 0, a forge; the levels below it aren't needed.
2. When there is no such forge, the player owns none of the weapon and its level 1 is derived from
   another weapon, [`weapon_parent`](../functions/weapon-parent.md) names that weapon and level.
   Repeat for it.
3. Add every step but the last with [`add`](../functions/add.md), oldest first, so the list reads
   in the order the player makes them.
4. Add the last step with [`target`](../functions/target.md).

The [C++ plugin](../examples-code/cpp.md) does this in `toggle_weapon_line`.

## What a chain target does

The chain is every step on the way to the target by the shortest route, worked out from
WishFinder's weapon table. A target with key kind 0 at a level the Forge list makes is forged
directly and has no chain. Any other weapon target is an upgrade, and its chain is the same weapon
from the level below it down to the nearest level the Forge list makes. With no such level on the
way, the chain goes down to level 1 and then into the weapon its level 1 is derived from, from the
derive's level down by the same rule, as far back as the derives go (six parents at most).

So the kind you give the target decides a level that can be made both ways. Bone Bludgeon 1 as a
kind 1 target chains Bone Hammer 1 and 2; as a kind 0 target it chains nothing. Only weapon steps
(key kinds 0 and 1 with a weapon type) have a chain. Only the target's kind is read, so a step saved
with an older key still counts.

While the target is listed, the player cannot remove a step of its chain. WishFinder's panel shows
no Remove button for it, the right stick in the Smithy plays the deny tone, and `remove` leaves it.
Removing the target, by any of those means, also removes every step of its chain that no other
target still needs. A target inside another target's chain is protected like any other step.

Making an item in the Smithy still clears it from the list, step or target.

The marks are saved in `wishfinder.ini` as `target = KEY` lines. An older WishFinder skips them.
