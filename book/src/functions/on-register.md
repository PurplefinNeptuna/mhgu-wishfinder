# wishfinder_on_register

```c
void wishfinder_on_register(const WishFinderApi *api);
```

You write and export this function. WishFinder calls it once and hands it the table of its
functions.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `api` | `const WishFinderApi *` | WishFinder's table. See [WishFinderApi](../records/api.md). |

## When it is called

Once, from WishFinder's first `forge_onUpdate`. Forge runs every plugin's `forge_onInit` before any
`forge_onUpdate`, so whatever your `forge_onInit` set up is ready, whatever order the plugins load
in.

WishFinder looks the name up in your plugin's symbol table, so the function must be exported: add
it to your linker script's export list beside `forge_onInit`. In Rust, `#[unsafe(no_mangle)] pub
extern "C"` exports it.

## Notes

Keep the pointer, or the entries you use. The table stays valid for as long as the game runs, and
you can call its functions at any later time.

Check `api->version` before you use the table. Version 8 is the first that WishFinder hands over,
and it has every function in this book; a later version only adds entries at the end.

If your second `forge_onUpdate` arrives and this function has not been called, WishFinder is not
installed, is switched off or is older than r70. Your mod should then do its job without it.

## Example

```c
#include <stddef.h>
#include "wishfinder.h"

static const WishFinderApi *g_api = NULL;

void wishfinder_on_register(const WishFinderApi *api) {
    if (api != NULL && api->version >= WISHFINDER_API_VERSION) g_api = api;
}
```
