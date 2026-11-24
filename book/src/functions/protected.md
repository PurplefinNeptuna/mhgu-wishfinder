# protected_

<!-- check: copy -->
```cpp
bool (*protected_)(uint32_t key);   // api->protected_, wishfinder_protected
```

<!-- check: copy -->
```rust
pub fn protected(api: &Api, key: u32) -> bool   // wishfinder.rs
```

Tells you whether a chain target keeps a key on the player's list. The player can't remove such a
key, and [`remove`](remove.md) leaves it.

The C++ entry is named `protected_` because `protected` is a C++ keyword. The exported function is
`wishfinder_protected`.

Used in: [A list button](../manual/list-button.md), [Weapon lines](../manual/weapon-lines.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `key` | `uint32_t` | `u32` | The key to ask about. |

## Returns

`true` when `key` is on the player's list and a listed chain target still needs it.

## When to call

Before you offer to remove an item, so you can play the deny tone instead. At any time, from any
thread. It answers on the spot.

## Notes

Like [`search`](search.md), it reads the list as WishFinder's last update left it. A target queued
this update protects its steps from the next update on.

## Example

<!-- check: uses g_api -->
```cpp
// The Smithy's tone for a removal the player asked for.
void remove_with_sound(uint32_t key) {
    if (!g_api) return;
    bool ok = !g_api->protected_(key) && g_api->remove(key);
    g_api->smithy_sound(ok ? WISHFINDER_SOUND_CANCEL : WISHFINDER_SOUND_DENY);
}
```

```rust
// The Smithy's tone for a removal the player asked for.
fn remove_with_sound(key: u32) {
    let Some(api) = api() else { return };
    let ok = !protected(api, key) && remove(api, key);
    smithy_sound(api, if ok { SOUND_CANCEL } else { SOUND_DENY });
}
```
