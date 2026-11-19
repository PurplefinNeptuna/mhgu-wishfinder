# Weapon lines and chain targets

A weapon the player wants is often several steps away: the levels above the one they own, and,
when they own none of it, the weapon it is derived from. WishFinder lists such a line as separate
entries and ties them to the last one, the chain target.

## Listing a line

1. Find the steps with [`weapon_step`](../functions/weapon-step.md), starting above the level
   [`weapon_owned`](../functions/weapon-owned.md) reports.
2. When the player owns none of the weapon and its level 1 is derived from another weapon,
   [`weapon_parent`](../functions/weapon-parent.md) names that weapon and level. Repeat for it.
3. Add every step but the last with [`add`](../functions/add.md), oldest first, so the list reads
   in the order the player makes them.
4. Add the last step with [`target`](../functions/target.md).

The [C++ plugin](../examples-code/cpp.md) does this in `toggle_weapon_line`.

## What a chain target does

The chain is every step on the way to the target, worked out from WishFinder's weapon table: the
same weapon number at lower levels and, where its level 1 is a derive, the parent weapon up to the
level the derive starts from, as far back as the derives go (six parents at most). Only weapon
steps (key kinds 0 and 1 with a weapon type) have a chain. The kinds are not compared, so a step
saved with an older key still counts.

While the target is listed, the player cannot remove a step of its chain. WishFinder's panel shows
no Remove button for it, the right stick in the Smithy plays the deny tone, and `remove` leaves it.
Removing the target, by any of those means, also removes every step of its chain that no other
target still needs. A target inside another target's chain is protected like any other step.

Making an item in the Smithy still clears it from the list, step or target.

The marks are saved in `wishfinder.ini` as `target = KEY` lines. An older WishFinder skips them.
