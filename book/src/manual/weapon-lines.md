# Weapon lines

The weapon a player wants is often several Smithy steps away. Your mod can list every step on the
way and tie them to the last one, the chain target. The steps then stay on the list together and
leave together.

1. [What a line is](#what-a-line-is)
2. [Finding the steps](#finding-the-steps)
3. [Listing the line](#listing-the-line)
4. [What the player sees](#what-the-player-sees)
5. [A line to an upgrade the player picked](#a-line-to-an-upgrade-the-player-picked)
6. [Taking a line off](#taking-a-line-off)

## What a line is

A line is every step between what the player owns and the level they want. WishFinder takes the
shortest route. Some hammers from the game show how it works:

| The player wants | They own | The steps |
| --- | --- | --- |
| Bone Bludgeon (hammer 38), level 3 | none of it | level 1 (forged), 2, 3 |
| Great Nova (hammer 5), level 7 | none of it | level 5 (forged), 6, 7 |
| Great Nova, level 3 | nothing | Petrified Hammer (hammer 1) levels 1 (forged) to 4, then Great Nova 1 to 3 |
| Great Nova, level 3 | Petrified Hammer, level 2 | Petrified Hammer 3 and 4, then Great Nova 1 to 3 |

Three rules decide the route:

- It starts above the level the player owns.
- It starts at the highest level the Forge list makes, if there is one. Great Nova can be forged at
  level 5, so levels 1 to 4 aren't needed for level 7.
- Sometimes the player owns none of the weapon, and it can't be forged. Then its level 1 is an
  upgrade from another weapon, and that weapon's steps come first. Great Nova 1 is an upgrade from Petrified Hammer 4.

> [!NOTE]
> The names above are each line's level 1 name. The game renames some levels: Great Nova's level 5
> is Super Nova.

## Finding the steps

The example plugins find the steps in `weapon_line`. It needs the table and the player's list
owner, 0. `toggle_line` below also returns a `Toggle` and plays the Smithy's tone through `finish`:

```cpp
#include "wishfinder.h"

// WishFinder's table, kept by wishfinder_on_register (see Getting started).
const WishFinderApi *g_api = nullptr;
// Owner 0 is the player's own list.
constexpr uint32_t PLAYER = 0;
```

```rust
// wishfinder.rs keeps the table and defines PLAYER, the player's own list.
use crate::wishfinder::*;
```

```cpp
{{#include ../../../examples/cpp/example.cpp:toggle}}
```

```rust
{{#include ../../../examples/rust/example.rs:toggle}}
```

Each step comes from `weapon_step`, which you met in [Adding what the player
picked](adding.md). Two more functions find the route:

- `weapon_owned(type, number)` is the highest level of that weapon the player owns, or 0.
- `weapon_parent(type, number, 1, &out)` names the weapon a level 1 is upgraded from. `out` packs
  it as `type << 16 | number << 8 | level`.

```cpp
{{#include ../../../examples/cpp/example.cpp:line}}
```

```rust
{{#include ../../../examples/rust/example.rs:line}}
```

## Listing the line

`toggle_line` lists the line in one call. Give it the weapon's type and number and the level the
player wants. It adds each step with `add` and the last one with `target`, which makes it the chain
target. Called again, it takes the line off. It also plays the Smithy's accept, cancel or deny
tone, so it fits a button.

```cpp
{{#include ../../../examples/cpp/example.cpp:toggle_line}}
```

```rust
{{#include ../../../examples/rust/example.rs:toggle_line}}
```

A button for Great Nova level 7 then calls it like this:

```cpp
void on_great_nova_7_pressed() {
    // Hammer (type 9), weapon 5, level 7.
    toggle_line(9, 5, 7);
}
```

```rust
fn on_great_nova_7_pressed() {
    // Hammer (type 9), weapon 5, level 7.
    toggle_line(9, 5, 7);
}
```

> [!TIP]
> The steps go in oldest first. WishFinder's panel then lists them in the order the player makes
> them.

## What the player sees

The target's line in WishFinder's panel ends with `(chain)`. Each step names the target it is
needed for, and has no Remove button. A line to Bone Bludgeon 1, upgraded from Bone Hammer 2, looks
like this:

```text
Craft: Bone Hammer lv1 (needed for Bone Bludgeon lv1)
Upgrade: <its name at level 2> lv2 (needed for Bone Bludgeon lv1)
Upgrade: Bone Bludgeon lv1 (chain)
```

While the target is listed, the player can't remove its steps. The right stick in the Smithy plays
the deny tone for them, and `remove` leaves them. Making any step or the target in the Smithy still
takes it off the list.

## A line to an upgrade the player picked

`toggle_line` takes the shortest route. For Bone Bludgeon 1 that is the forge, a line of one step.
If the player picked the upgrade from Bone Hammer 2 on your screen, list that line yourself:

1. Add the steps to Bone Hammer 2 from `weapon_line`.
2. Make Bone Bludgeon 1 the target, with kind 1 and the upgrade's materials from your screen.

```cpp
bool list_bone_bludgeon_upgrade() {
    if (!g_api) return false;
    // Your screen knows the upgrade starts from Bone Hammer (hammer 25) at level 2.
    WishFinderEntry steps[MAX_STEPS];
    uint32_t count = weapon_line(9, 25, 2, steps);
    bool all = true;
    for (uint32_t i = 0; i < count; ++i) {
        if (!g_api->search(PLAYER, steps[i].key) && !g_api->add(&steps[i])) all = false;
    }
    // The target: weapon_step's name, kind 1, and the upgrade's materials from your screen.
    WishFinderEntry upgrade{};
    if (!g_api->weapon_step(9, 38, 1, &upgrade)) return false;
    upgrade.key = wishfinder_key(WISHFINDER_KIND_UPGRADE, 9, 38, 0);
    const uint16_t items[4] = {318, 410, 424, 0};
    const uint8_t counts[4] = {2, 2, 1, 0};
    for (int i = 0; i < 4; ++i) {
        upgrade.items[i] = items[i];
        upgrade.counts[i] = counts[i];
    }
    return g_api->target(&upgrade) && all;
}
```

```rust
fn list_bone_bludgeon_upgrade() -> bool {
    let Some(api) = api() else { return false };
    // Your screen knows the upgrade starts from Bone Hammer (hammer 25) at level 2.
    let mut steps = [Entry::EMPTY; MAX_STEPS];
    let count = weapon_line(9, 25, 2, &mut steps);
    let mut all = true;
    for step in &steps[..count] {
        all &= search(api, PLAYER, step.key) || add(api, step);
    }
    // The target: weapon_step's name, kind 1, and the upgrade's materials from your screen.
    let Some(mut upgrade) = weapon_step(api, 9, 38, 1) else { return false };
    upgrade.key = key(KIND_UPGRADE, 9, 38, 0);
    (upgrade.items, upgrade.counts) = ([318, 410, 424, 0], [2, 2, 1, 0]);
    target(api, &upgrade) && all
}
```

WishFinder works out which steps a target protects from its own weapon table. As a kind 1 target,
Bone Bludgeon 1 protects Bone Hammer 1 and 2. As a kind 0 target, the forge, it protects nothing.

> [!WARNING]
> A weapon level is on the list only once. A target replaces the same level listed with the other
> kind. If the player had Bone Bludgeon 1 listed as a forge, this upgrade target takes its place.

## Taking a line off

Remove the target, and WishFinder removes every step of its chain with it. A step that another
target still needs stays. `protected_` tells you when a target or step is held by another target:

```cpp
// Takes a line off by its target's key. False when another target still needs it.
bool remove_line(uint32_t target_key) {
    if (!g_api || g_api->protected_(target_key)) return false;
    return g_api->remove(target_key);
}
```

```rust
// Takes a line off by its target's key. False when another target still needs it.
fn remove_line(target_key: u32) -> bool {
    api().is_some_and(|api| !protected(api, target_key) && remove(api, target_key))
}
```

Like `add`, `remove` only queues the change. The line leaves at WishFinder's next update.

Reference: [`weapon_step`](../functions/weapon-step.md), [`weapon_owned`](../functions/weapon-owned.md),
[`weapon_parent`](../functions/weapon-parent.md), [`target`](../functions/target.md),
[`remove`](../functions/remove.md), [`protected_`](../functions/protected.md)
