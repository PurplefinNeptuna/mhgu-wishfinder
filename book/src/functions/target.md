# target

```c
bool (*target)(const WishFinderEntry *entry);   /* api->target, wishfinder_target */
```

Puts one weapon step on the player's list, as [`add`](add.md) does, and marks it as a chain target.
While it is listed, the player cannot remove the steps on the way to it, and removing it takes those
steps with it. [Weapon lines and chain targets](../guide/chains.md) explains the chain.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `entry` | `const WishFinderEntry *` | The last step of the line, usually from [`weapon_step`](weapon-step.md). |

## Returns

`true` when WishFinder queued the request, `false` when it was not taken:

- `entry` is not aligned to 4 bytes or cannot be read;
- the key is not listed yet and the player's list is full, counting the adds already queued;
- the request queue is full (64 requests of `add`, `target` and `remove` together).

## When to call

After you have added the steps below it with `add`. At any time after
[`wishfinder_on_register`](on-register.md), from any thread.

## Notes

When the key is already listed, `target` only adds the mark. When the same weapon level is listed
with the other kind (0 forged, 1 upgraded), the target replaces that entry, because the player picked
this route. If the replaced entry was a target, the steps only its chain needed leave with it.

Only weapon steps (key kinds 0 and 1 with a weapon type) have a chain. A target with any other key
is listed and marked, but protects nothing.

The mark is saved in `wishfinder.ini` as a `target = KEY` line.

## Example

<!-- check: uses g_api -->
```c
/* Lists one weapon up to level `top`, the last level as the chain target. The line starts at the
   highest level the Forge list makes (a kind 0 step), or at level 1. */
bool list_line(uint32_t category, uint16_t number, uint8_t top) {
    WishFinderEntry step;
    uint8_t from = 1;
    for (uint8_t level = top; level > 1; --level) {
        if (g_api->weapon_step(category, number, level, &step) && step.key >> 30 == 0) {
            from = level;
            break;
        }
    }
    bool all = true;
    for (uint8_t level = from; level <= top; ++level) {
        if (!g_api->weapon_step(category, number, level, &step)) return false;
        all = (level == top ? g_api->target(&step) : g_api->add(&step)) && all;
    }
    return all;
}
```
