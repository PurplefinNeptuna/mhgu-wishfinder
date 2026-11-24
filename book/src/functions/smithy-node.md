# smithy_node

<!-- check: copy -->
```cpp
bool (*smithy_node)(WishFinderSmithyNode *out);   // api->smithy_node, wishfinder_smithy_node
```

<!-- check: copy -->
```rust
pub fn smithy_node(api: &Api) -> Option<SmithyNode>   // wishfinder.rs
```

Fills `out` with the Smithy row the player is on: the window's state, the equipment type and the
row's number. It reads the game's own Smithy object, so it answers even when another mod draws the
list.

Used in: [Following the Smithy cursor](../manual/smithy-cursor.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `out` | `WishFinderSmithyNode *` | (returned) | The record to fill. See [WishFinderSmithyNode](../records/smithy-node.md). |

## Returns

`true` after filling `out`. In Rust, `Some(node)`. `false` (`None`), with `out` untouched, when:

- `out` is not aligned to 4 bytes, or can't be written;
- the Smithy is closed;
- its list hasn't changed in more than two of WishFinder's updates.

## When to call

Once per update while the player is in the Smithy, from any thread. It answers on the spot.

## Notes

Only the weapon and armor list of the game's own Smithy fills the node. There, `state` has low
bytes `03 00`. `category` is a weapon type (7 to 21, never 12) or an armor type (1 to 5). The
Decorations list (`05 00`) and the upgrade list (`07 19`) don't fill it.

On an empty row, `number` is 0 but `state` is still filled. So you can tell an empty row from no
answer.

The node has no level, because the game keeps none on this list. See [No level on the weapon
list](../manual/smithy-cursor.md#no-level-on-the-weapon-list).

## Example

<!-- check: uses g_api -->
```cpp
// The weapon on the cursor's row, packed as category << 16 | number. 0 when the row is not a weapon.
uint32_t weapon_under_cursor() {
    WishFinderSmithyNode node{};
    if (!g_api || !g_api->smithy_node(&node) || node.number == 0) return 0;
    // Weapons are types 7 to 21; 12 is unused.
    if (node.category < 7 || node.category > 21 || node.category == 12) return 0;
    return (uint32_t)node.category << 16 | node.number;
}
```

```rust
// The weapon on the cursor's row, packed as category << 16 | number. 0 when the row is not a weapon.
fn weapon_under_cursor() -> u32 {
    let Some(node) = api().and_then(smithy_node) else { return 0 };
    if node.number == 0 {
        return 0;
    }
    // Weapons are types 7 to 21; 12 is unused.
    if node.category < 7 || node.category > 21 || node.category == 12 {
        return 0;
    }
    (node.category as u32) << 16 | node.number as u32
}
```
