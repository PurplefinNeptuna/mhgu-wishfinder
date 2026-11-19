# Limits

| What | Limit |
| --- | --- |
| Entries on the player's own list | 64 |
| Entries synced by all mods together | 64, apart from the player's |
| Entries in one `sync` call | 64 |
| `add`, `target` and `remove` requests waiting for the next update | 64 together |
| `sync` calls waiting for the next update | 2 |
| Materials per entry | 4, each count up to 255 |
| Name length | 47 bytes and a NUL |
| Owner tag | 4 ASCII bytes, never 0 |
| Derives a chain follows back | 6 parents |
| Item IDs kept | 1 up to the game's last item (2990 in 1.4.0) |
