# add

<!-- check: copy -->
```cpp
bool (*add)(const WishFinderEntry *entry);   // api->add, wishfinder_add
```

<!-- check: copy -->
```rust
pub fn add(api: &Api, entry: &Entry) -> bool   // wishfinder.rs
```

Puts one item on the player's own list, as the right stick does in the Smithy. The item is saved in
`wishfinder.ini`, and the player can remove it. It leaves the list when the player makes it.

Used in: [Adding what the player picked](../manual/adding.md), [A list button](../manual/list-button.md), [Weapon lines](../manual/weapon-lines.md), [Armor sets](../manual/armor-sets.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `entry` | `const WishFinderEntry *` | `&Entry` | The item. See [WishFinderEntry](../records/entry.md). |

## Returns

`true` when WishFinder queued the item for its next update. The list hasn't changed yet; call
[`search`](search.md) on a later update to see it. `false` when the item was not taken:

- `entry` is not aligned to 4 bytes, or can't be read;
- the player's list is full: 64 items, adds queued this update included;
- the request queue is full: 64 adds, targets and removes together.

The answer is the only report you get, so check it.

## When to call

At any time after [`wishfinder_on_register`](on-register.md), from any thread, including inside a
hook.

## Notes

WishFinder copies the entry during the call, so you can reuse your record at once.

Adding a key that is already listed changes nothing. Adding a weapon level that is listed with the
other kind, forge or upgrade, changes nothing either.

A material with item ID 0, an ID above the game's last item or a count of 0 becomes an empty slot.
A name is cut at 47 bytes.

The item leaves the list when made only if its key is the one the Smithy reports. Entries from
[`weapon_step`](weapon-step.md), [`armor_piece`](armor-piece.md) and
[`smithy_entry`](smithy-entry.md) have it. [Keys](../reference/keys.md) explains the rest.

## Example

<!-- check: uses g_api PLAYER -->
```cpp
// Adds the armor piece under the Smithy's cursor, unless it is listed already.
bool list_piece_under_cursor() {
    WishFinderEntry piece{};
    if (!g_api || !g_api->smithy_entry(&piece)) return false;
    if (g_api->search(PLAYER, piece.key)) return true;
    return g_api->add(&piece);
}
```

```rust
// Adds the armor piece under the Smithy's cursor, unless it is listed already.
fn list_piece_under_cursor() -> bool {
    let Some(api) = api() else { return false };
    let Some(piece) = smithy_entry(api) else { return false };
    search(api, PLAYER, piece.key) || add(api, &piece)
}
```
