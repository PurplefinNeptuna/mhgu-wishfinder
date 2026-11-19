# smithy_sound

```c
bool (*smithy_sound)(uint8_t kind);   /* api->smithy_sound, wishfinder_smithy_sound */
```

Plays one of the Smithy's own tones, the same three a right-stick press makes there.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `kind` | `uint8_t` | `WISHFINDER_SOUND_ACCEPT` (0), `WISHFINDER_SOUND_CANCEL` (1) or `WISHFINDER_SOUND_DENY` (2). |

## Returns

`true` after playing the tone, `false` for any other `kind`.

## When to call

When your mod answers a press the player made in the Smithy, from any thread.

## Notes

WishFinder plays accept when it adds an entry, cancel when it removes one and deny when it refuses.
Using the same tones keeps your button consistent with the right stick.

## Example

<!-- check: uses g_api -->
```c
void answer(bool ok) {
    g_api->smithy_sound(ok ? WISHFINDER_SOUND_ACCEPT : WISHFINDER_SOUND_DENY);
}
```
