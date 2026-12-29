# Limits

| What | Limit |
| --- | --- |
| Entries on the player's own list | None, while the save data has room |
| Synced entries | None |
| Requests waiting for the next update | None |
| Materials per entry | 4, each count up to 255 |
| Name length | 47 bytes and a NUL |
| Owner tag | 4 ASCII bytes, never 0 |
| Item IDs kept | 1 up to the game's last item (2990 in 1.4.0) |

WishFinder r163 and older have smaller limits. Your mod meets them when the player hasn't updated:

| What | Limit there |
| --- | --- |
| Entries on the player's own list | 64 |
| Entries synced by all mods together | 64, apart from the player's |
| Entries in one `sync` call | 64 |
| `add`, `target` and `remove` requests waiting for the next update | 64 together |
| `sync` calls waiting for the next update | 2 |

Past them, `add`, `target`, `remove` and `sync` return `false`. Synced entries past the shared 64 are
dropped without a report.
