# sync

<!-- check: copy -->
```cpp
bool (*sync)(uint32_t owner, const WishFinderEntry *entries, uint32_t count);   // api->sync
```

<!-- check: copy -->
```rust
pub fn sync(api: &Api, owner: u32, entries: &[Entry]) -> bool   // wishfinder.rs
```

Replaces everything your mod has listed with `entries`. Your items show in WishFinder's panel with
your tag and no Remove button. They count toward quests and material totals like the player's.

Used in: [Your mod's own list](../manual/own-list.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `owner` | `uint32_t` | `u32` | Your tag: four ASCII bytes read as a little-endian word, never 0. See [Your owner tag](../manual/own-list.md#your-owner-tag). |
| `entries` | `const WishFinderEntry *` | `&[Entry]` | Your whole list. |
| `count` | `uint32_t` | (the slice's length) | How many entries, 0 to 64. 0 clears your list. |

## Returns

`true` when WishFinder queued the list for its next update. `false` when it was not taken:

- `owner` is 0;
- `count` is above 64;
- `entries` is not aligned to 4 bytes, or can't be read in full;
- two syncs are already waiting for the next update.

## When to call

When your list changes, or every update with the full list. At any time after
[`wishfinder_on_register`](on-register.md), from any thread.

## Notes

WishFinder copies the entries during the call. It doesn't save them, so send your list again after
every start.

Keys only need to be unique within your own list. When a key repeats, WishFinder keeps the first.

Every mod that syncs shares one limit of 64 items, apart from the player's 64. What would pass it
is dropped.

## Example

<!-- check: uses g_api OWNER -->
```cpp
bool g_changed = true;

// From forge_onUpdate: sends the list until WishFinder takes it. example.cpp's `keep` does the same
// and notices a changed list by itself.
void send_list(const WishFinderEntry *list, uint32_t count) {
    if (g_api && g_changed && g_api->sync(OWNER, list, count)) g_changed = false;
}
```

```rust
use core::sync::atomic::{AtomicBool, Ordering};

// The tag shown in the panel: four ASCII bytes read as a little-endian word.
const OWNER: u32 = u32::from_le_bytes(*b"EXA\0");
static CHANGED: AtomicBool = AtomicBool::new(true);

// From forge_onUpdate: sends the list until WishFinder takes it. example.rs's `keep` does the same
// and notices a changed list by itself.
fn send_list(list: &[Entry]) {
    let Some(api) = api() else { return };
    if CHANGED.load(Ordering::Relaxed) && sync(api, OWNER, list) {
        CHANGED.store(false, Ordering::Relaxed);
    }
}
```
