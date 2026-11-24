# Rust bindings

Copy `wishfinder.rs` into your plugin's `src/` and declare it in `lib.rs` with `mod wishfinder;`.
It is the Rust side of the C header: the records, the table and a safe function for every call.
It also exports `wishfinder_on_register` and keeps the table for you. It builds without `std`.

```rust
{{#include ../../../examples/rust/wishfinder.rs}}
```
