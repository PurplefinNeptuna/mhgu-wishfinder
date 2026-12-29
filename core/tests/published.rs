//! Tests for `wishfinder_core::published`.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use wishfinder_core::published::Published;
#[test]
fn grows_past_its_block_and_keeps_the_old_one_readable() {
    let list = Published::<AtomicU32>::new();
    assert!(list.get().is_empty());
    let fill = |count: usize, add: u32| list.fill(count, |i, slot| slot.store(i as u32 + add, Relaxed));
    fill(64, 0);
    let old = list.get();
    for count in [65, 300] {
        fill(count, 1000);
        assert_eq!(list.get().len(), count);
        assert_eq!(list.get()[count - 1].load(Relaxed), 1000 + count as u32 - 1);
    }
    assert_eq!((old.len(), old[63].load(Relaxed)), (64, 63), "a reader keeps the list it started with");
    let block = list.get().as_ptr();
    fill(2, 7);
    assert_eq!((list.get().len(), list.get().as_ptr()), (2, block), "a shorter list reuses the block");
    list.hide();
    assert!(list.get().is_empty());
}
