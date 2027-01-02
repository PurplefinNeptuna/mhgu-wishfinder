# Constants

The numbers the API uses, and where each is explained.

| What | Values | Page |
| --- | --- | --- |
| Key kinds | 0 forge, 1 upgrade, 2 decoration, 3 kinsect level-up | [Keys](keys.md) |
| Key layout | kind, level from 0, equipment type, number | [Keys](keys.md) |
| Equipment types | 1 to 5 armor, 6 talismans and decorations, 7 to 21 weapons, 25 to 31 weapons other mods add | [Equipment types](equipment-types.md) |
| Smithy tones | 0 accept, 1 cancel, 2 deny | [`smithy_sound`](../functions/smithy-sound.md) |
| The player's list | owner 0 | [`search`](../functions/search.md) |
| API version | 9 | [Versions](versions.md) |

The names in code:

| C++ (`wishfinder.h`) | Rust (`wishfinder.rs`) |
| --- | --- |
| `WISHFINDER_KIND_FORGE` and the other `WISHFINDER_KIND_` names | `KIND_FORGE` and the other `KIND_` names |
| `wishfinder_key`, `wishfinder_key_kind` | `key`, `key_kind` |
| `WISHFINDER_SOUND_ACCEPT`, `_CANCEL`, `_DENY` | `SOUND_ACCEPT`, `SOUND_CANCEL`, `SOUND_DENY` |
| `WISHFINDER_API_VERSION` | `WISHFINDER_API_VERSION` |
| | `PLAYER`, owner 0 |
