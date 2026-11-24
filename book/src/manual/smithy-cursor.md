# Following the Smithy cursor

Your mod can tell which row of the Smithy's weapon or armor list the player is on. This works even
when another mod draws that list, such as KatSmithy. WishFinder reads the game's own Smithy object,
not the rows on screen.

1. [Reading the row](#reading-the-row)
2. [Waiting for the row to settle](#waiting-for-the-row-to-settle)
3. [The weapon under the cursor](#the-weapon-under-the-cursor)
4. [The armor piece under the cursor](#the-armor-piece-under-the-cursor)
5. [No level on the weapon list](#no-level-on-the-weapon-list)

## Reading the row

`smithy_node` fills a `WishFinderSmithyNode` (`SmithyNode` in Rust):

| Field | What it holds |
| --- | --- |
| `state` | The Smithy window's state word. Its low bytes are `03 00` on the weapon and armor list. |
| `category` | The row's equipment type: 1 to 5 for armor, 7 to 21 for weapons. |
| `number` | The row's weapon or armor number. 0 for an empty row. |
| `frame` | Counts every time WishFinder fills the node, since it loaded. |

It answers false when:

- the Smithy is closed;
- the list hasn't changed in more than two of WishFinder's updates;
- the window is not the game's weapon or armor list. Decorations and the upgrade list don't count.

## Waiting for the row to settle

A mod that redraws the list can change the row for a single frame. So act on a row only when two
reads in a row agree. The example plugins read the node once per update in `read_node`:

<!-- check: uses g_api -->
```cpp
{{#include ../../../examples/cpp/example.cpp:read_node}}
```

```rust
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

{{#include ../../../examples/rust/example.rs:read_node}}
```

Call it from `forge_onUpdate`. A button press then checks that the row has settled before it acts.

## The weapon under the cursor

On a settled weapon row, the node gives you the weapon's type and number:

```cpp
// The settled weapon row, packed as category << 16 | number. 0 when there is none.
uint32_t settled_weapon() {
    if (!g_settled || g_node.number == 0) return 0;
    // Weapons are types 7 to 21; 12 is unused.
    if (g_node.category < 7 || g_node.category > 21 || g_node.category == 12) return 0;
    return (uint32_t)g_node.category << 16 | g_node.number;
}
```

```rust
// The settled weapon row, packed as category << 16 | number. 0 when there is none.
fn settled_weapon() -> u32 {
    let row = LAST_ROW.load(Ordering::Relaxed);
    let (category, number) = ((row >> 16) as u32 & 0xffff, row as u16);
    if !SETTLED.load(Ordering::Relaxed) || number == 0 {
        return 0;
    }
    // Weapons are types 7 to 21; 12 is unused.
    if category < 7 || category > 21 || category == 12 {
        return 0;
    }
    category << 16 | number as u32
}
```

The example plugins' `toggle_weapon_line` passes that weapon to `toggle_line`, up to its top level.
[Weapon lines](weapon-lines.md) explains lines.

## The armor piece under the cursor

On an armor row, `smithy_entry` fills an entry for the row's piece. It holds the key the forge
reports for it, its four materials and its name. It answers false on a weapon row, and whenever `smithy_node`
would. It also answers false when another mod has rewritten the row, so it no longer names the
window's own piece. [A list button](list-button.md) uses it to add or remove the piece.

## No level on the weapon list

The node has no level. The game keeps none on the Smithy's weapon list: it holds the equipment type
and the weapon number. The rows are display slots another mod can rewrite, so a row's level may
belong to something else.

Take the levels from the tables instead. `weapon_owned` gives the highest level the player owns,
and `top_level` in the examples gives the highest level the tables have. Or ask the player.

Reference: [`smithy_node`](../functions/smithy-node.md), [`WishFinderSmithyNode`](../records/smithy-node.md),
[`smithy_entry`](../functions/smithy-entry.md), [`weapon_owned`](../functions/weapon-owned.md)
