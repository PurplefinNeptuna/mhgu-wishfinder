# The wishlist

WishFinder keeps a list of what the player wants to make, one for each of the game's three save
slots. Quest icons and material totals count every item on the loaded slot's list. This chapter covers what an item is and who can change it.

1. [An entry](#an-entry)
2. [The key](#the-key)
3. [The player's list and yours](#the-players-list-and-yours)
4. [Calls that queue and calls that answer](#calls-that-queue-and-calls-that-answer)
5. [Limits](#limits)

## An entry

Each item on the list is one `WishFinderEntry` (`Entry` in Rust). It holds:

- a key, which says what the item is;
- up to four materials, as game item IDs and counts;
- the name WishFinder's panel shows.

Three functions fill entries for you. `weapon_step` fills a weapon level, `armor_piece` an armor
piece, and `smithy_entry` the piece under the Smithy's cursor. You can also build one by hand:

```cpp
// Bone Bludgeon 1, forged: Iron Ore (318) x3 and Jumbo Bone (424) x3.
WishFinderEntry bone_bludgeon_forge() {
    uint32_t key = wishfinder_key(WISHFINDER_KIND_FORGE, 9, 38, 0);
    return WishFinderEntry{key, {318, 424, 0, 0}, {3, 3, 0, 0}, "Bone Bludgeon"};
}
```

```rust
// Bone Bludgeon 1, forged: Iron Ore (318) x3 and Jumbo Bone (424) x3.
fn bone_bludgeon_forge() -> Entry {
    Entry::new(key(KIND_FORGE, 9, 38, 0), &[(318, 3), (424, 3)], "Bone Bludgeon")
}
```

A material with item ID 0 or count 0 is an empty slot. A name is cut at 47 bytes.

## The key

The key names the item and the Smithy screen that makes it. When the player makes the item on that
screen, WishFinder takes the matching key off the player's list. It packs four numbers:

| Part | Bits | For Bone Bludgeon 1, forged |
| --- | --- | --- |
| kind: 0 forge, 1 upgrade, 2 decoration, 3 kinsect level-up | 30 to 31 | 0 |
| level, counted from 0 | 24 to 29 | 0 |
| equipment type | 16 to 23 | 9 (hammer) |
| number | 0 to 15 | 38 |

`wishfinder_key(kind, type, number, level)` in C++ and `key(...)` in Rust build it.
`wishfinder_key_kind(key)` and `key_kind(key)` read the kind back. The kinds have names:
`WISHFINDER_KIND_FORGE` and `KIND_FORGE` are 0, the `UPGRADE` names are 1. A key that
matches nothing the Smithy reports still lists and still counts toward quests. It just stays on the
list after the player makes the item.

> [!NOTE]
> The level in a key counts from 0. Everywhere else in the API, levels count from 1, as the player
> sees them.

[Adding what the player picked](adding.md) shows when to use kind 0 and kind 1, and
[Keys](../reference/keys.md) lists every screen's key.

## The player's list and yours

WishFinder holds two kinds of entries. Pick by what the item is to the player:

| | The player's list | Your mod's list |
| --- | --- | --- |
| Changed with | `add`, `remove`, `target` | `sync` |
| Use it when | the player asks your mod to list something | your mod keeps a list of its own |
| The panel shows | `Craft: name`, with a Remove button | `[TAG] Craft: name`, no Remove button |
| Saved | in `wishfinder.ini` | no, send it after every start |
| Per save slot | yes, each slot has its own | no, it stays when the player loads another slot |
| Leaves when made | yes, if its key is the Smithy's | no, it changes only when you sync |
| Holds | 64 items | 64 items, shared by every mod that syncs |

`search(0, key)` asks the player's list for the loaded slot. Within a second of the player loading
another slot, it answers from that slot's list. `search(tag, key)` asks the entries your mod synced under
its tag. [A list button](list-button.md) covers the player's list, and [Your mod's own
list](own-list.md) covers yours.

## Calls that queue and calls that answer

`add`, `remove`, `target` and `sync` change the list. They queue the change for WishFinder's next
update and return at once:

- `true` means WishFinder queued it. The list changes at its next update.
- `false` means it was not taken. Try again on a later update.

Every other call answers on the spot. `search` and `protected_` read the list as WishFinder's last
update left it. So they show your queued change from the next update on.

> [!TIP]
> Every call is safe from any thread, including from inside a hook. None of them lock, wait or
> read files.

## Limits

| What | Limit |
| --- | --- |
| The player's list | 64 items, adds queued this update included |
| Synced items, all mods together | 64 |
| Changes waiting for the next update | 64 adds, removes and targets, and 2 syncs |
| Materials in one entry | 4, each count up to 255 |

Reference: [`WishFinderEntry`](../records/entry.md), [Keys](../reference/keys.md),
[Queued and immediate calls](../reference/threads.md), [Limits](../reference/limits.md)
