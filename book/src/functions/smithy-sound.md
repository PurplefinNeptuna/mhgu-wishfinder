# smithy_sound

<!-- check: copy -->
```cpp
bool (*smithy_sound)(uint8_t kind);   // api->smithy_sound, wishfinder_smithy_sound
```

<!-- check: copy -->
```rust
pub fn smithy_sound(api: &Api, kind: u8) -> bool   // wishfinder.rs
```

Plays one of the Smithy's own tones, the same three a right-stick press makes there.

Used in: [A list button](../manual/list-button.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `kind` | `uint8_t` | `u8` | 0 accept, 1 cancel, 2 deny. Named `WISHFINDER_SOUND_ACCEPT` and so on in C++, `SOUND_ACCEPT` and so on in Rust. |

## Returns

`true` after playing the tone, `false` for any other `kind`.

## When to call

When your mod answers a press the player made in the Smithy, from any thread.

## Notes

WishFinder plays accept when it adds an item, cancel when it removes one and deny when it refuses.
The same tones keep your button in line with the right stick.

## Example

<!-- check: uses g_api -->
```cpp
// The Smithy's accept tone for a press that worked, its deny tone for one that didn't.
void answer(bool ok) {
    if (!g_api) return;
    g_api->smithy_sound(ok ? WISHFINDER_SOUND_ACCEPT : WISHFINDER_SOUND_DENY);
}
```

```rust
// The Smithy's accept tone for a press that worked, its deny tone for one that didn't.
fn answer(ok: bool) {
    let Some(api) = api() else { return };
    smithy_sound(api, if ok { SOUND_ACCEPT } else { SOUND_DENY });
}
```
