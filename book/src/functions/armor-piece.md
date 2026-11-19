# armor_piece

```c
bool (*armor_piece)(uint32_t category, uint16_t number, WishFinderEntry *out);
/* api->armor_piece, wishfinder_armor_piece */
```

Fills `out` with the craft of any armor piece, from WishFinder's copy of the game's armor tables:
its key, its four materials and its name. Pass the result to [`add`](add.md).

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `category` | `uint32_t` | The armor type, 1 to 5: head, chest, arms, waist, legs. |
| `number` | `uint16_t` | The armor number. Not 0. |
| `out` | `WishFinderEntry *` | The record to fill. See [WishFinderEntry](../records/entry.md). |

## Returns

`true` after filling `out`. `false`, with `out` untouched, when:

- `out` is not aligned to 4 bytes or cannot be written;
- `category` is not 1 to 5, or `number` is 0;
- the tables have no such piece, or WishFinder's table is not loaded yet.

## When to call

At any time, from any thread. It answers on the spot.

## Notes

The key is kind 0 at row level 0, the key the forge reports when the player makes the piece. For
Leather Headgear that is `00010001`.

The pieces of one set share a number across the five armor types, so asking each type with the
set's number gives the set. A set without a piece of some type answers `false` for that type.

## Example

<!-- check: uses g_api PLAYER -->
```c
/* Adds every piece of a set that is not listed yet; returns how many were queued. */
uint32_t add_armor_set(uint16_t set) {
    uint32_t added = 0;
    for (uint32_t type = 1; type <= 5; ++type) {
        WishFinderEntry piece;
        if (!g_api->armor_piece(type, set, &piece) || g_api->search(PLAYER, piece.key)) continue;
        if (g_api->add(&piece)) ++added;
    }
    return added;
}
```
