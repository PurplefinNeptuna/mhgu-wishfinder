# remove

```c
bool (*remove)(uint32_t key);   /* api->remove, wishfinder_remove */
```

Takes one item off the player's own list, as the player's own removal does.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `key` | `uint32_t` | The item's key. See [Keys](../reference/keys.md). |

## Returns

`true` when WishFinder queued the request for its next update, `false` when the request queue is
full (64 requests of `add`, `target` and `remove` together). Try again on a later frame.

`true` does not mean the item will go. WishFinder decides when it applies the request:

- a key that is not listed changes nothing;
- a step that a chain target still needs stays (see [`protected_`](protected.md));
- a chain target goes with every step of its chain that no other target needs.

## When to call

At any time after [`wishfinder_on_register`](on-register.md), from any thread.

## Notes

`remove` only touches the player's list. To take your own synced entries off, send a new list with
[`sync`](sync.md).

## Example

<!-- check: uses g_api PLAYER -->
```c
/* Removes a key when the player's list has it and no chain target needs it. */
bool unlist(uint32_t key) {
    if (g_api == NULL || !g_api->search(PLAYER, key)) return false;
    if (g_api->protected_(key)) {
        g_api->smithy_sound(WISHFINDER_SOUND_DENY);
        return false;
    }
    return g_api->remove(key);
}
```
