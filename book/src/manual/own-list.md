# Your mod's own list

Your mod may keep a list of its own, such as a build planner's goals. WishFinder can show it beside
the player's list. Quest icons and material totals count it. Only your mod can change it.

1. [Your owner tag](#your-owner-tag)
2. [Sending the list](#sending-the-list)
3. [What the player sees](#what-the-player-sees)
4. [Keys in your list](#keys-in-your-list)
5. [Limits](#limits)

## Your owner tag

Your entries go under an owner tag: up to four ASCII bytes read as a little-endian number.
WishFinder's panel shows the tag before each of your items.

<!-- check: uses g_api -->
```cpp
// The tag shown in WishFinder's panel: four ASCII bytes read as a little-endian word.
constexpr uint32_t OWNER = 'E' | 'X' << 8 | 'A' << 16;
```

```rust
use core::sync::atomic::{AtomicU32, Ordering};

// The tag shown in WishFinder's panel: four ASCII bytes read as a little-endian word.
const OWNER: u32 = u32::from_le_bytes(*b"EXA\0");
```

Tag 0 is the player's own list, so `sync` refuses it. The panel shows the tag's printable bytes, up
to the first one that isn't.

## Sending the list

`sync(tag, list, count)` replaces everything you listed before with `list`. A count of 0 clears it.
WishFinder doesn't save these entries, so send the list again after every start.

The example plugins wrap this in `keep`. It remembers a checksum of the list WishFinder took last.
So you can call it every update, and it only sends a changed list:

```cpp
{{#include ../../../examples/cpp/example.cpp:keep}}
```

```rust
{{#include ../../../examples/rust/example.rs:keep}}
```

Call it from `forge_onUpdate` with your list as it is now:

```cpp
WishFinderEntry g_goals[2] = {
    {1, {318, 321, 0, 0}, {5, 5, 0, 0}, "Defender"},
    {2, {323, 0, 0, 0}, {3, 0, 0, 0}, "Defender II"},
};

extern "C" void forge_onUpdate(float) {
    keep(g_goals, 2);
}
```

```rust
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "C" fn forge_onUpdate(_delta: f32) {
    let goals = [
        Entry::new(1, &[(318, 5), (321, 5)], "Defender"),
        Entry::new(2, &[(323, 3)], "Defender II"),
    ];
    keep(&goals);
}
```

> [!NOTE]
> `sync` only queues the list, like `add`. A `false` means WishFinder couldn't queue it this
> update. `keep` sends it again on the next call.

## What the player sees

WishFinder's panel shows each of your items with your tag:

```text
[EXA] Craft: Defender
[EXA] Craft: Defender II
```

The word after the tag comes from the key's kind, as it does for the player's own items. Your items
have no Remove button. They stay on the list until your mod sends a list without them, even after
the player makes them in the Smithy.

To check your list, call `search` with your tag: `search(OWNER, 1)` is true while key 1 is listed.

## Keys in your list

Any key works, as long as it is unique within your own list. If your list has a key twice, WishFinder
keeps the first. Another mod's keys and the player's keys don't clash with yours.

## Limits

Every mod that syncs shares one limit of 64 items, apart from the player's own 64. When a list would
pass it, WishFinder keeps the items that fit and drops the rest. Up to 2 syncs can wait for one
update.

Reference: [`sync`](../functions/sync.md), [`search`](../functions/search.md),
[Limits](../reference/limits.md)
