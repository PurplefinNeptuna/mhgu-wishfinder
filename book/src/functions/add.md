# add

```c
bool (*add)(const WishFinderEntry *entry);   /* api->add, wishfinder_add */
```

Puts one item on the player's own list, as the right stick does in the Smithy. The item is saved in
`wishfinder.ini`, the player can remove it, and it leaves the list when the player makes it, if its
key is the Smithy's.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `entry` | `const WishFinderEntry *` | The item: its key, up to four materials and its name. See [WishFinderEntry](../records/entry.md). |

## Returns

`true` when WishFinder queued the request for its next update. That does not mean the list has
changed yet; call [`search`](search.md) on a later frame to see it. `false` when the request was not
taken:

- `entry` is not aligned to 4 bytes or cannot be read;
- the player's list is full, counting the adds already queued this update (64 entries);
- the request queue is full (64 requests of `add`, `target` and `remove` together).

Each answer is the only report you get, so check it. One update carries a whole list of requests.

## When to call

At any time after [`wishfinder_on_register`](on-register.md), from any thread, including inside a
hook.

## Notes

WishFinder copies the entry when you call, so you can reuse your record at once.

Adding a key that is already on the player's list changes nothing.

Materials with item ID 0, an ID above the game's last item or a count of 0 become empty slots. A
name is cut at 47 bytes.

The key's kind is the screen the player makes the item on: 0 for Forge Weapons or Forge Armor, 1 for
Upgrade Equipment. Making the item there takes it off the list. For a weapon level made both ways,
the player's choice decides. [Kind 0 or kind 1](../reference/keys.md#kind-0-or-kind-1) has both keys
of one weapon written out.

To list an item the way the Smithy would, take the entry from
[`weapon_step`](weapon-step.md), [`armor_piece`](armor-piece.md) or
[`smithy_entry`](smithy-entry.md) instead of building the key yourself.

## Example

<!-- check: uses g_api PLAYER -->
```c
/* Adds the armor piece under the Smithy's cursor, unless it is listed already. */
bool list_piece_under_cursor(void) {
    WishFinderEntry piece;
    if (g_api == NULL || !g_api->smithy_entry(&piece)) return false;
    if (g_api->search(PLAYER, piece.key)) return true;
    return g_api->add(&piece);
}
```
