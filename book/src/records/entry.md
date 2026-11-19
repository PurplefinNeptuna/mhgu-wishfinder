# WishFinderEntry

```c
typedef struct {
    uint32_t key;
    uint16_t items[4];
    uint8_t counts[4];
    char name[48];
} WishFinderEntry;
```

One item on the list: its key, up to four materials and the name shown for it. It is 64 bytes,
aligned to 4.

| Field | Description |
| --- | --- |
| `key` | What the item is. A key the Smithy would report makes the item leave the player's list when it is made. See [Keys](../reference/keys.md). |
| `items` | Game item IDs of up to four materials, 0 for an empty slot. |
| `counts` | How many of each material. |
| `name` | The name shown in the list, UTF-8, NUL-terminated or cut at 47 bytes. |

When WishFinder takes an entry, a material with item ID 0, an ID above the game's last item or a
count of 0 becomes an empty slot.

The functions that fill an entry ([`weapon_step`](../functions/weapon-step.md),
[`armor_piece`](../functions/armor-piece.md), [`smithy_entry`](../functions/smithy-entry.md)) write
all 64 bytes, so you need not clear the record first.

The layout has not changed since API version 1.
