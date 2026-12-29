# remove

<!-- check: copy -->
```cpp
bool (*remove)(uint32_t key);   // api->remove, wishfinder_remove
```

<!-- check: copy -->
```rust
pub fn remove(api: &Api, key: u32) -> bool   // wishfinder.rs
```

Takes one item off the player's own list, as the player's own Remove does.

Used in: [A list button](../manual/list-button.md), [Weapon lines](../manual/weapon-lines.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `key` | `uint32_t` | `u32` | The item's key. See [Keys](../reference/keys.md). |

## Returns

`true` when WishFinder queued the removal for its next update. This version always can. WishFinder r163 and older
return `false` for a 65th request in one update, so try again on a later one.

A `true` doesn't promise the item goes. WishFinder decides when it applies the removal:

- a key that isn't listed changes nothing;
- a step that a chain target still needs stays, as [`protected_`](protected.md) tells you;
- a chain target goes, with every step of its chain that no other target needs.

## When to call

At any time after [`wishfinder_on_register`](on-register.md), from any thread.

## Notes

`remove` only touches the player's list. To take your own synced entries off, send a new list with
[`sync`](sync.md).

## Example

<!-- check: uses g_api PLAYER -->
```cpp
// Removes a key when the player's list has it and no chain target needs it.
bool unlist(uint32_t key) {
    if (!g_api || !g_api->search(PLAYER, key)) return false;
    if (g_api->protected_(key)) {
        g_api->smithy_sound(WISHFINDER_SOUND_DENY);
        return false;
    }
    return g_api->remove(key);
}
```

```rust
// Removes a key when the player's list has it and no chain target needs it.
fn unlist(key: u32) -> bool {
    let Some(api) = api() else { return false };
    if !search(api, PLAYER, key) {
        return false;
    }
    if protected(api, key) {
        smithy_sound(api, SOUND_DENY);
        return false;
    }
    remove(api, key)
}
```
