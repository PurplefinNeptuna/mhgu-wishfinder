# FAQ

Short answers to the questions mod authors ask most, each with a link to the full story.

1. [My item stays on the list after the player makes it](#my-item-stays-on-the-list-after-the-player-makes-it)
2. [Forge or upgrade: which kind do I use?](#forge-or-upgrade-which-kind-do-i-use)
3. [`add` returned true, but `search` says it isn't listed](#add-returned-true-but-search-says-it-isnt-listed)
4. [`add` returned false](#add-returned-false)
5. [`remove` did nothing](#remove-did-nothing)
6. [`wishfinder_on_register` is never called](#wishfinder_on_register-is-never-called)
7. [`smithy_node` returns false](#smithy_node-returns-false)
8. [My synced items are gone after a restart](#my-synced-items-are-gone-after-a-restart)
9. [Can I call WishFinder from a hook or another thread?](#can-i-call-wishfinder-from-a-hook-or-another-thread)

## My item stays on the list after the player makes it

Its key doesn't match the one the Smithy reports. Check the kind first: 0 for the Forge screens,
1 for Upgrade Equipment. Then check the level: a key counts levels from 0, so level 1 is 0. Entries
from `weapon_step`, `armor_piece` and `smithy_entry` already carry the Smithy's key. See
[Forge or upgrade](adding.md#forge-or-upgrade).

## Forge or upgrade: which kind do I use?

The kind of the screen the player will make the item on. Most weapon levels are made only one way,
and `weapon_step` keys them right. For a level made both ways, `weapon_step` gives the forge. If
the player picked the upgrade, use the examples' `add_weapon_upgrade`. See [Forge or
upgrade](adding.md#forge-or-upgrade).

## `add` returned true, but `search` says it isn't listed

`add` only queues the item. The list changes at WishFinder's next update, so call `search` on a
later one. See [Calls that queue and calls that answer](wishlist.md#calls-that-queue-and-calls-that-answer).

## `add` returned false

WishFinder didn't take the item. Either the player's list is full, or the queue is. The list holds
64 items, adds queued this update included. The queue holds 64 changes for the next update. Try
again on a later update. A pointer that isn't aligned to 4 bytes is refused too. See [When it doesn't
work](adding.md#when-it-doesnt-work).

## `remove` did nothing

Either the key isn't on the player's list, or a chain target still needs it. `protected_` tells you
the second case. Remove the target instead, and its steps go with it. See [Items a chain target
keeps](list-button.md#items-a-chain-target-keeps).

## `wishfinder_on_register` is never called

Your plugin doesn't export it, or WishFinder is missing, switched off or older than r70. WishFinder
calls it on its first update. So if your second `forge_onUpdate` comes without a table, it won't
come. See [Getting started](getting-started.md).

## `smithy_node` returns false

The Smithy may be closed, or the player is on Decorations or the upgrade list. It also answers false
when the list hasn't changed in more than two of WishFinder's updates. See [Reading the row](smithy-cursor.md#reading-the-row).

## My synced items are gone after a restart

WishFinder doesn't save synced items. Send your list again after every start; the examples' `keep`
does this when you call it every update. See [Your mod's own list](own-list.md).

## Can I call WishFinder from a hook or another thread?

Yes. No call locks, waits or reads files. See [Calls that queue and calls that
answer](wishlist.md#calls-that-queue-and-calls-that-answer).
