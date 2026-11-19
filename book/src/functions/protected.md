# protected_

```c
bool (*protected_)(uint32_t key);   /* api->protected_, wishfinder_protected */
```

Tells you whether the player's list keeps a key because a chain target needs it. The player cannot
remove such a key, and [`remove`](remove.md) leaves it.

The entry is named `protected_` because `protected` is a C++ keyword; the exported function is
`wishfinder_protected`.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `key` | `uint32_t` | The key to ask about. |

## Returns

`true` when `key` is on the player's list and a listed chain target still needs it.

## When to call

Before you offer to remove an entry, so you can play the deny tone instead. At any time, from any
thread; it answers on the spot.

## Notes

Like [`search`](search.md), it reads the list as WishFinder's last update published it, so a target
queued this frame protects its steps from the next update on.

## Example

<!-- check: uses g_api -->
```c
/* The Smithy's tone for a removal the player asked for. */
void remove_with_sound(uint32_t key) {
    bool ok = !g_api->protected_(key) && g_api->remove(key);
    g_api->smithy_sound(ok ? WISHFINDER_SOUND_CANCEL : WISHFINDER_SOUND_DENY);
}
```
