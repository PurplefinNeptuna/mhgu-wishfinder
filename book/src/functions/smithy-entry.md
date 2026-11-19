# smithy_entry

```c
bool (*smithy_entry)(WishFinderEntry *out);   /* api->smithy_entry, wishfinder_smithy_entry */
```

Fills `out` with the armor piece on the Smithy row the player is on, from the game's own row: the
key the forge reports when the player makes it, the four materials and the piece's name. Pass the
result to [`add`](add.md) to list the piece.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `out` | `WishFinderEntry *` | The record to fill. See [WishFinderEntry](../records/entry.md). |

## Returns

`true` after filling `out`. `false`, with `out` untouched, when:

- `out` is not aligned to 4 bytes or cannot be written;
- the row is a weapon row (another mod may have drawn it, so its bytes need not be the weapon's);
- the row's number is not the Smithy window's own;
- [`smithy_node`](smithy-node.md) would answer `false`.

## When to call

When the player presses your button on an armor row, from any thread. It answers on the spot.

## Notes

The key is kind 0, the armor type, the armor number and the row's level byte, as the forge reports
it. A mod that steers the game's armor list onto a piece, as KatSmithy's armor page does, can list
that piece this way.

For a piece the cursor is not on, use [`armor_piece`](armor-piece.md).

## Example

<!-- check: uses g_api PLAYER -->
```c
/* Adds or removes the armor piece under the cursor, with the Smithy's tones. */
void toggle_armor_piece(void) {
    WishFinderEntry piece;
    if (!g_api->smithy_entry(&piece)) return;
    bool listed = g_api->search(PLAYER, piece.key);
    if (listed && g_api->protected_(piece.key)) {
        g_api->smithy_sound(WISHFINDER_SOUND_DENY);
        return;
    }
    bool ok = listed ? g_api->remove(piece.key) : g_api->add(&piece);
    g_api->smithy_sound(!ok ? WISHFINDER_SOUND_DENY : listed ? WISHFINDER_SOUND_CANCEL : WISHFINDER_SOUND_ACCEPT);
}
```
