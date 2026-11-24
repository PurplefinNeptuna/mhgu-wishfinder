# target

<!-- check: copy -->
```cpp
bool (*target)(const WishFinderEntry *entry);   // api->target, wishfinder_target
```

<!-- check: copy -->
```rust
pub fn target(api: &Api, entry: &Entry) -> bool   // wishfinder.rs
```

Puts one weapon step on the player's list, as [`add`](add.md) does, and marks it as a chain target.
While it is listed, the player can't remove the steps on the way to it. Removing it takes those
steps with it.

Used in: [Weapon lines](../manual/weapon-lines.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `entry` | `const WishFinderEntry *` | `&Entry` | The last step of the line, usually from [`weapon_step`](weapon-step.md). |

## Returns

`true` when WishFinder queued the request. `false` when it was not taken:

- `entry` is not aligned to 4 bytes, or can't be read;
- the key isn't listed yet and the player's list is full, adds queued this update included;
- the request queue is full: 64 adds, targets and removes together.

## When to call

After you have added the steps below it with `add`. At any time after
[`wishfinder_on_register`](on-register.md), from any thread.

## Notes

When the key is already listed, `target` only adds the mark.

When the same weapon level is listed with the other kind, forge or upgrade, the target replaces
that entry. If the replaced entry was a target, the steps only its chain needed leave with it.

Only weapon steps have a chain: key kinds 0 and 1 with a weapon type. A target with any other key
is listed and marked, but protects nothing. WishFinder works out the chain from its own weapon
table, following derives back six weapons at most.

The mark is saved in `wishfinder.ini` as a `target = KEY` line.

## Example

<!-- check: uses g_api -->
```cpp
// Bone Bludgeon (hammer 38) levels 1 to 3: the forge, then two upgrades. Level 3 is the target.
bool list_bone_bludgeon_to_3() {
    if (!g_api) return false;
    WishFinderEntry step{};
    bool all = true;
    for (uint8_t level = 1; level <= 3; ++level) {
        if (!g_api->weapon_step(9, 38, level, &step)) return false;
        all = (level == 3 ? g_api->target(&step) : g_api->add(&step)) && all;
    }
    return all;
}
```

```rust
// Bone Bludgeon (hammer 38) levels 1 to 3: the forge, then two upgrades. Level 3 is the target.
fn list_bone_bludgeon_to_3() -> bool {
    let Some(api) = api() else { return false };
    let mut all = true;
    for level in 1..=3 {
        let Some(step) = weapon_step(api, 9, 38, level) else { return false };
        all &= if level == 3 { target(api, &step) } else { add(api, &step) };
    }
    all
}
```
