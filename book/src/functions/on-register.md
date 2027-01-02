# wishfinder_on_register

<!-- check: copy -->
```cpp
void wishfinder_on_register(const WishFinderApi *api);
```

<!-- check: copy -->
```rust
pub unsafe extern "C" fn wishfinder_on_register(api: *const Api)   // wishfinder.rs
```

You write and export this function. WishFinder calls it once and hands it its table of functions.
In Rust, `wishfinder.rs` already has it.

Used in: [Getting started](../manual/getting-started.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `api` | `const WishFinderApi *` | `*const Api` | WishFinder's table. See [WishFinderApi](../records/api.md). |

## When it is called

Once, from WishFinder's first `forge_onUpdate`. Forge runs every plugin's `forge_onInit` before any
`forge_onUpdate`. So whatever your `forge_onInit` set up is ready, in any load order.

WishFinder looks the name up in your plugin's symbol table, so the function must be exported. In
C++, add it to your export list beside `forge_onInit`. In Rust, `#[unsafe(no_mangle)] pub extern
"C"` exports it.

## Notes

Keep the pointer. The table stays valid for as long as the game runs.

Check `version` before you use the table. Version 8 is the first that WishFinder hands over.
Version 9 has every function in this book. A later version only adds entries at the end.

If your second `forge_onUpdate` comes and this function hasn't been called, WishFinder is missing,
switched off or older than r72.

## Example

```cpp
#include "wishfinder.h"

const WishFinderApi *g_api = nullptr;

// Export this next to forge_onInit.
extern "C" void wishfinder_on_register(const WishFinderApi *api) {
    if (api && api->version >= WISHFINDER_API_VERSION) g_api = api;
}
```

<!-- check: copy -->
```rust
// wishfinder.rs has this already. Copy the file and the function comes with it.
static API: AtomicPtr<Api> = AtomicPtr::new(core::ptr::null_mut());

/// WishFinder calls this once with its table, which this module keeps.
/// # Safety
/// `api` is null or WishFinder's table, which stays valid for as long as the game runs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wishfinder_on_register(api: *const Api) {
    // SAFETY: the caller's contract.
    if unsafe { api.as_ref() }.is_some_and(|api| api.version >= WISHFINDER_API_VERSION) {
        API.store(api.cast_mut(), Ordering::Release);
    }
}
```
