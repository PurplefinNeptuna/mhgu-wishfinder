# weapon_parent

```c
bool (*weapon_parent)(uint32_t category, uint16_t number, uint8_t level, uint32_t *out);
/* api->weapon_parent, wishfinder_weapon_parent */
```

Names the weapon a step is derived from. A level-1 step that the create table does not price is a
derive: the player makes it out of another weapon at some level.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `category` | `uint32_t` | The weapon's equipment type, 7 to 21 but not 12. |
| `number` | `uint16_t` | The weapon number. Not 0. |
| `level` | `uint8_t` | The step's level, counted from 1. Derives start at level 1. |
| `out` | `uint32_t *` | Receives the parent as `(category << 16) \| (number << 8) \| level`. |

## Returns

`true` after writing `out`. `false`, with `out` untouched, when:

- `out` is not aligned to 4 bytes or cannot be written;
- `category`, `number` or `level` is out of range;
- the create table prices that level, even when it can also be derived: the shortest route forges
  it, so it needs no parent;
- the tables name no parent level, or WishFinder's table is not loaded yet.

## When to call

At any time, from any thread. It answers on the spot.

## Notes

The parent's three parts hand straight back to [`weapon_step`](weapon-step.md) and
[`weapon_owned`](weapon-owned.md). Its level counts from 1, like theirs.

When the game lists more than one derive for a weapon number, WishFinder names the shortest.

## Example

<!-- check: uses g_api -->
```c
/* Follows derives back from level 1 of a weapon to the weapon its line starts with. */
void line_start(uint32_t *category, uint16_t *number) {
    uint32_t parent;
    for (int depth = 0; depth < 6 && g_api->weapon_parent(*category, *number, 1, &parent); ++depth) {
        *category = parent >> 16;
        *number = (uint16_t)((parent >> 8) & 0xff);
    }
}
```
