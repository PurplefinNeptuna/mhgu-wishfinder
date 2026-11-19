# sync

```c
bool (*sync)(uint32_t owner, const WishFinderEntry *entries, uint32_t count);   /* api->sync, wishfinder_sync */
```

Replaces everything your mod has listed with `entries`. Your entries show in WishFinder's panel with
your tag and no Remove button, and count toward quests and material totals like the player's.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `owner` | `uint32_t` | Your tag: four ASCII bytes read as a little-endian word, never 0. See [Owner tags](../guide/lists.md#owner-tags). |
| `entries` | `const WishFinderEntry *` | Your whole list, `count` records in a row. Ignored when `count` is 0. |
| `count` | `uint32_t` | How many entries, 0 to 64. 0 clears your list. |

## Returns

`true` when WishFinder queued the list for its next update, `false` when it was not taken:

- `owner` is 0;
- `count` is above 64;
- `count` is not 0 and `entries` is not aligned to 4 bytes or cannot be read in full;
- two syncs are already waiting for the next update.

## When to call

When your list changes, or once a second with the full list. At any time after
[`wishfinder_on_register`](on-register.md), from any thread.

## Notes

WishFinder copies the entries when you call.

Your entries are not saved. Send your list again after every start.

Keys only need to be unique within your own entries. A repeated key is listed once.

Every mod that syncs shares one limit of 64 entries, kept apart from the player's 64.

## Example

<!-- check: uses g_api OWNER -->
```c
static WishFinderEntry g_list[2];
static bool g_list_changed = true;

/* From forge_onUpdate: sends the list until WishFinder takes it. */
void send_list(void) {
    if (g_api != NULL && g_list_changed && g_api->sync(OWNER, g_list, 2)) g_list_changed = false;
}
```
