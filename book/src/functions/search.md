# search

<!-- check: copy -->
```cpp
bool (*search)(uint32_t owner, uint32_t key);   // api->search, wishfinder_search
```

<!-- check: copy -->
```rust
pub fn search(api: &Api, owner: u32, key: u32) -> bool   // wishfinder.rs
```

Tells you whether a key is listed.

Used in: [The wishlist](../manual/wishlist.md), [A list button](../manual/list-button.md), [Your mod's own list](../manual/own-list.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `owner` | `uint32_t` | `u32` | 0 for the player's own list, or a mod's tag for the entries it synced. |
| `key` | `uint32_t` | `u32` | The key to look for. See [Keys](../reference/keys.md). |

## Returns

`true` when that list has `key`.

## When to call

At any time, from any thread. It answers on the spot.

## Notes

`search` reads the list as WishFinder's last update left it. A change you queued this update with
`add`, `remove`, `target` or `sync` shows from the next update on.

## Example

<!-- check: uses g_api PLAYER -->
```cpp
// Adds the entry, or removes it when it is listed: a toggle button.
bool toggle(const WishFinderEntry &entry) {
    if (!g_api) return false;
    return g_api->search(PLAYER, entry.key) ? g_api->remove(entry.key) : g_api->add(&entry);
}
```

```rust
// Adds the entry, or removes it when it is listed: a toggle button.
fn toggle(entry: &Entry) -> bool {
    let Some(api) = api() else { return false };
    if search(api, PLAYER, entry.key) { remove(api, entry.key) } else { add(api, entry) }
}
```
