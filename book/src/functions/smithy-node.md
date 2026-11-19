# smithy_node

```c
bool (*smithy_node)(WishFinderSmithyNode *out);   /* api->smithy_node, wishfinder_smithy_node */
```

Fills `out` with the Smithy row the player is on: the screen's state, the equipment type and the
row's number. It reads the game's own Smithy object, so it answers even when another mod draws the
list. [Reading the Smithy](../guide/smithy.md) shows how to use it.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `out` | `WishFinderSmithyNode *` | The record to fill. See [WishFinderSmithyNode](../records/smithy-node.md). |

## Returns

`true` after filling `out`. `false`, with `out` untouched, when:

- `out` is not aligned to 4 bytes or cannot be written;
- the Smithy is closed, or its weapon list stopped changing more than two WishFinder updates ago.

## When to call

Once per update while the player is in the Smithy, from any thread. It answers on the spot.

## Notes

Only the weapon and armor list of the game's own Smithy fills the node: `state` low bytes `03 00`
and a `category` that is a weapon type (7 to 21, never 12) or an armor type (1 to 5, head to legs).
The Decorations list (`05 00`) and the upgrade list (`07 19`) do not fill it.

On an empty row `number` is 0 but `state` is still filled, so you can tell an empty row from no
answer.

There is no level: the game holds none on this list (see
[No level on the weapon list](../guide/smithy.md#no-level-on-the-weapon-list)).

## Example

<!-- check: uses g_api -->
```c
/* The weapon on the cursor's row, or false when the row is not a weapon. */
bool weapon_under_cursor(uint32_t *category, uint16_t *number) {
    WishFinderSmithyNode node;
    if (!g_api->smithy_node(&node) || node.number == 0) return false;
    if (node.category < 7 || node.category > 21 || node.category == 12) return false;
    *category = node.category;
    *number = node.number;
    return true;
}
```
