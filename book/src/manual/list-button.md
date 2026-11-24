# A list button

A button on your screen can add an item to the player's list, or take it off when it's already
there. With the Smithy's own tones, it feels like the right stick in the Smithy.

1. [Add or remove](#add-or-remove)
2. [Items a chain target keeps](#items-a-chain-target-keeps)
3. [The Smithy's tones](#the-smithys-tones)
4. [The armor piece under the cursor](#the-armor-piece-under-the-cursor)
5. [Checking the result](#checking-the-result)

## Add or remove

`search` with owner 0 tells you whether the player's list has a key. The button adds the item when
it doesn't, and removes it when it does.

The example plugins report what a toggle did as a `Toggle`, and play the matching tone in `finish`:

<!-- check: uses g_api PLAYER -->
```cpp
{{#include ../../../examples/cpp/example.cpp:toggle}}
```

```rust
{{#include ../../../examples/rust/example.rs:toggle}}
```

A button for any entry then looks like this:

```cpp
// Adds `entry`, or removes it when it is listed. Plays the Smithy's tone for the result.
Toggle toggle_entry(const WishFinderEntry &entry) {
    if (!g_api) return Toggle::Skipped;
    if (!g_api->search(PLAYER, entry.key)) return finish(g_api->add(&entry) ? Toggle::Added : Toggle::Refused);
    // A chain target still needs it, so the player can't remove it.
    if (g_api->protected_(entry.key)) return finish(Toggle::Refused);
    return finish(g_api->remove(entry.key) ? Toggle::Removed : Toggle::Refused);
}
```

```rust
// Adds `entry`, or removes it when it is listed. Plays the Smithy's tone for the result.
fn toggle_entry(entry: &Entry) -> Toggle {
    let Some(api) = api() else { return Toggle::Skipped };
    if !search(api, PLAYER, entry.key) {
        return finish(if add(api, entry) { Toggle::Added } else { Toggle::Refused });
    }
    // A chain target still needs it, so the player can't remove it.
    if protected(api, entry.key) {
        return finish(Toggle::Refused);
    }
    finish(if remove(api, entry.key) { Toggle::Removed } else { Toggle::Refused })
}
```

Fill the entry with `weapon_step` or `armor_piece`, as [Adding what the player picked](adding.md)
shows. The key is then the Smithy's, so the item also leaves the list when the player makes it.

## Items a chain target keeps

A weapon step that a chain target needs can't be removed by the player. WishFinder's panel shows
no Remove button for it, and `remove` leaves it on the list. `protected_` tells you this ahead of
time, so your button can play the deny tone.

Removing the chain target itself works. It takes the steps only it needed along with it.
[Weapon lines](weapon-lines.md) explains chain targets.

## The Smithy's tones

`smithy_sound` plays the tones the right stick plays in the Smithy:

| Kind | C++ | Rust | Plays when |
| --- | --- | --- | --- |
| 0 | `WISHFINDER_SOUND_ACCEPT` | `SOUND_ACCEPT` | an item was added |
| 1 | `WISHFINDER_SOUND_CANCEL` | `SOUND_CANCEL` | an item was removed |
| 2 | `WISHFINDER_SOUND_DENY` | `SOUND_DENY` | nothing changed |

## The armor piece under the cursor

The example plugins have the same button for the Smithy's armor list. `smithy_entry` fills the
entry for the piece under the cursor, and answers false on any other row:

```cpp
{{#include ../../../examples/cpp/example.cpp:armor_piece}}
```

```rust
{{#include ../../../examples/rust/example.rs:armor_piece}}
```

## Checking the result

`add` and `remove` only queue the change. The list changes at WishFinder's next update. So `true`
from them means queued, and a refusal later is still possible:

- The same key is already on the list. Adding it again changes nothing.
- The same weapon level is on the list with the other kind, forge or upgrade. Adding it changes
  nothing.

To see what happened, call `search` again on a later update.

Reference: [`search`](../functions/search.md), [`add`](../functions/add.md),
[`remove`](../functions/remove.md), [`protected_`](../functions/protected.md),
[`smithy_sound`](../functions/smithy-sound.md), [`smithy_entry`](../functions/smithy-entry.md)
