# search

```c
bool (*search)(uint32_t owner, uint32_t key);   /* api->search, wishfinder_search */
```

Tells you whether a key is listed.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `owner` | `uint32_t` | 0 for the player's own list, or a tag to ask about that mod's synced entries. |
| `key` | `uint32_t` | The key to look for. See [Keys](../reference/keys.md). |

## Returns

`true` when the list has `key`: the player's list for owner 0, otherwise the entries synced under
`owner`.

## When to call

At any time, from any thread. It answers on the spot.

## Notes

`search` reads the list as WishFinder's last update published it. A request you queued this frame
with `add`, `remove`, `target` or `sync` shows from the next update on.

## Example

<!-- check: uses g_api PLAYER -->
```c
/* Adds the entry, or removes it when it is listed: a toggle button. */
bool toggle(const WishFinderEntry *entry) {
    return g_api->search(PLAYER, entry->key) ? g_api->remove(entry->key) : g_api->add(entry);
}
```
