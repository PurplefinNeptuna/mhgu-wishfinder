# Adding what the player picked

Your mod can put a weapon level or an armor piece on the player's wishlist. It shows in WishFinder's
panel and counts toward the quest icons. When the player makes it in the Smithy, it leaves the list
by itself.

1. [The shortest way](#the-shortest-way)
2. [What the player sees](#what-the-player-sees)
3. [Forge or upgrade](#forge-or-upgrade)
4. [One armor piece](#one-armor-piece)
5. [When it doesn't work](#when-it-doesnt-work)

## The shortest way

It takes three steps:

1. WishFinder hands your plugin its table of functions once, through `wishfinder_on_register`.
2. `weapon_step` fills an entry for one weapon level: its key, its materials and its name.
3. `add` puts that entry on the player's list.

This adds Bone Bludgeon 1. Hammers are equipment type 9, and Bone Bludgeon is hammer number 38.

```cpp
// wishfinder.h comes with this book's examples.
#include "wishfinder.h"

// WishFinder's table. It stays null when WishFinder is missing or older than r70.
const WishFinderApi *g_api = nullptr;

// Export this next to forge_onInit. WishFinder calls it once, on its first update.
extern "C" void wishfinder_on_register(const WishFinderApi *api) {
    if (api && api->version >= WISHFINDER_API_VERSION) g_api = api;
}

bool add_bone_bludgeon_1() {
    if (!g_api) return false;
    WishFinderEntry entry{};
    // Hammer (type 9), weapon 38, level 1.
    if (!g_api->weapon_step(9, 38, 1, &entry)) return false;
    return g_api->add(&entry);
}
```

```rust
// wishfinder.rs comes with this book's examples. It exports wishfinder_on_register and keeps
// the table for you.
use crate::wishfinder::*;

fn add_bone_bludgeon_1() -> bool {
    let Some(api) = api() else { return false };
    // Hammer (type 9), weapon 38, level 1.
    let Some(entry) = weapon_step(api, 9, 38, 1) else { return false };
    add(api, &entry)
}
```

The three numbers come from the game:

- Type is the equipment type the game stores in the equipment box. Weapons are 7 to 21, one per
  weapon class.
- Number is the weapon's number in the game's Smithy tables and equipment box.
- Level counts from 1, as the player sees it.

> [!NOTE]
> `add` returns `true` once WishFinder has queued the item. The item shows up at WishFinder's next
> update, not during your call.

## What the player sees

After the next update, WishFinder's panel shows this line:

```text
Craft: Bone Bludgeon lv1
```

Quests that reward its materials get an icon. When the player forges Bone Bludgeon in the Smithy,
the line goes away.

The panel says "Craft" because `weapon_step` returned the forge: the Forge Weapons screen makes it.
That comes from the entry's key, which the next section explains.

## Forge or upgrade

Every entry has a key. It names the item and the Smithy screen that makes it. When the player
finishes an item on that screen, WishFinder takes the matching key off the list.

The top two bits of the key are its kind:

| Kind | The player makes it on | The panel shows |
| --- | --- | --- |
| 0 | Forge Weapons or Forge Armor | `Craft:` |
| 1 | Upgrade Equipment | `Upgrade:` |

`weapon_step` sets the right kind for most levels, because most levels are made only one way. Some
can be made both ways. You can forge Bone Bludgeon 1 from materials, or upgrade Bone Hammer 2 into
it. The two cost different materials:

| The player picks | Key | Materials |
| --- | --- | --- |
| Forge | `0x00090026` | Iron Ore x3, Jumbo Bone x3 |
| Upgrade from Bone Hammer 2 | `0x40090026` | Iron Ore x2, Mystery Bone x2, Jumbo Bone x1 |

For a level like this, `weapon_step` always returns the forge. If the player picked the upgrade,
change the kind to 1. Then copy the upgrade's materials from your own screen. No WishFinder function
returns them.

The example plugins have one function for each pick, `add_weapon_forge` and `add_weapon_upgrade`:

```cpp
{{#include ../../../examples/cpp/example.cpp:add_weapon_level}}
```

```rust
{{#include ../../../examples/rust/example.rs:add_weapon_level}}
```

A forge button and an upgrade button on your screen then call it like this. The item IDs are Iron
Ore (318), Mystery Bone (410) and Jumbo Bone (424).

```cpp
bool on_forge_pressed() {
    return add_weapon_forge(9, 38, 1);
}

bool on_upgrade_pressed() {
    return add_weapon_upgrade(9, 38, 1, {318, 410, 424, 0}, {2, 2, 1, 0});
}
```

```rust
fn on_forge_pressed() -> bool {
    add_weapon_forge(9, 38, 1)
}

fn on_upgrade_pressed() -> bool {
    add_weapon_upgrade(9, 38, 1, &[318, 410, 424, 0], &[2, 2, 1, 0])
}
```

> [!WARNING]
> Give the item the kind of the screen the player will make it on. With the wrong kind, the item
> stays on the list after the player makes it.

The player's pick covers only that one level. If you also list the levels on the way to it, add
each one as `weapon_step` returns it. Chapter 4, Weapon lines, covers that.

## One armor piece

`armor_piece` fills the entry for one armor piece. Armor types are 1 head, 2 chest, 3 arms, 4 waist
and 5 legs. All pieces of a set share one number. Leather Headgear is the head piece of set 1.

```cpp
bool add_leather_headgear() {
    if (!g_api) return false;
    WishFinderEntry piece{};
    // Head (type 1), set 1.
    if (!g_api->armor_piece(1, 1, &piece)) return false;
    return g_api->add(&piece);
}
```

```rust
fn add_leather_headgear() -> bool {
    let Some(api) = api() else { return false };
    // Head (type 1), set 1.
    let Some(piece) = armor_piece(api, 1, 1) else { return false };
    add(api, &piece)
}
```

The panel shows `Craft: Leather Headgear`. Armor is made on Forge Armor, so its key is kind 0. The
panel shows no level for armor.

## When it doesn't work

`add` returns `false` when WishFinder did not take the item:

- The player's list is full. It holds 64 items, and adds queued this update count.
- WishFinder's queue is full. Up to 64 adds, removes and targets can wait for one update. Try again
  on the next one.
- The entry is not aligned to 4 bytes, or cannot be read.

A `true` can still change nothing:

- The same key is already on the list.
- The same weapon level is on the list with the other kind. Remove that one first if the player
  changed their mind.

To check the result, call `search` on a later update. Its owner 0 means the player's own list:

```cpp
bool is_listed(uint32_t key) {
    return g_api && g_api->search(0, key);
}
```

```rust
fn is_listed(key: u32) -> bool {
    api().is_some_and(|api| search(api, PLAYER, key))
}
```

> [!TIP]
> If the item stays listed after the player makes it, check its kind first. Then check the level.
> The key stores the level counted from 0, so level 1 is 0.

Reference: [`weapon_step`](../functions/weapon-step.md), [`armor_piece`](../functions/armor-piece.md),
[`add`](../functions/add.md), [`search`](../functions/search.md), [Keys](../reference/keys.md),
[Equipment types](../reference/equipment-types.md)
