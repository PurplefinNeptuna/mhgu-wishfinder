# Queued and immediate calls

## Calls that queue

[`add`](../functions/add.md), [`target`](../functions/target.md), [`remove`](../functions/remove.md)
and [`sync`](../functions/sync.md) hand their request to WishFinder's next update and return at
once.

- `true` means WishFinder queued the request. The list hasn't changed yet. Call
  [`search`](../functions/search.md) on a later update to see the result.
- `false` means the request was not taken. Try again on a later update.

## Calls that answer

Every other function answers on the spot. Nothing is queued, and the answer is ready when the call
returns.

[`search`](../functions/search.md) and [`protected_`](../functions/protected.md) read the list as
WishFinder's last update left it. So they show your queued requests from the next update on.

## Threads and hooks

No function locks, waits or reads files. You may call any of them from any thread, including from
inside a hook.

## Pointers

Every pointer you pass must be aligned to 4 bytes. WishFinder checks that it can read an entry you
pass in, or write a record it fills, before it touches it. When it can't, the function answers
`false` and leaves your record untouched. In Rust, the functions in `wishfinder.rs` pass valid
pointers for you.
