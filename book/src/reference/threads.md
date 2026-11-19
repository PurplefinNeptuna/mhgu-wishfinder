# Queued and immediate calls

[`add`](../functions/add.md), [`target`](../functions/target.md), [`remove`](../functions/remove.md)
and [`sync`](../functions/sync.md) hand their request to WishFinder's next update and return at
once. `true` means the request was queued, not that the list has changed. Look with
[`search`](../functions/search.md) on a later frame to see the result. `false` means the request was
not taken; try again on a later frame.

Every other function answers on the spot. Nothing is queued, and you don't need a later frame to see
the result.

[`search`](../functions/search.md) and [`protected_`](../functions/protected.md) read the list as
WishFinder's last update published it, so they show your queued requests from the next update on.

## Threads and hooks

No function locks, reads files or waits. You may call any of them from any thread, including from
inside a hook.

## Pointers

Every pointer you pass must be aligned to 4 bytes. WishFinder checks that the memory can be read
(for an entry you pass in) or written (for a record it fills) before it touches it, and answers
`false` when it can't. A function that answers `false` leaves your record untouched.
