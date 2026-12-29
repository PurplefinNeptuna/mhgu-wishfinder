//! A list one writer publishes and any thread reads without a lock. Its slots are atomics in a block behind a
//! pointer. A list too long for the block gets a bigger one, and the old block is never freed, because a hook may
//! still be reading it. Blocks double, so the old ones together are smaller than the current one.
use alloc::{boxed::Box, vec::Vec};
use core::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

const FIRST_SLOTS: usize = 64;

/// `repr(C)`: the native test reads it.
#[repr(C)]
struct Block<T> {
    count: AtomicUsize,
    slots: Box<[T]>,
}
pub struct Published<T: 'static> {
    block: AtomicPtr<Block<T>>,
}
impl<T: Default + Sync> Published<T> {
    pub const fn new() -> Self {
        Self { block: AtomicPtr::new(core::ptr::null_mut()) }
    }
    fn block(&self) -> Option<&'static Block<T>> {
        // SAFETY: published by `fill` and never freed.
        unsafe { self.block.load(Ordering::Acquire).as_ref() }
    }
    /// The slots in use. A rewrite during the read mixes old and new values and never leaves the block.
    pub fn get(&self) -> &'static [T] {
        self.block().map_or(&[], |block| &block.slots[..block.count.load(Ordering::Acquire)])
    }
    /// Readers see an empty list until the next `fill`. The writer hides every list that belongs together first.
    pub fn hide(&self) {
        if let Some(block) = self.block() {
            block.count.store(0, Ordering::Release);
        }
    }
    /// Writes slots 0 to `count` with `write` and shows them. One writer at a time.
    pub fn fill(&self, count: usize, mut write: impl FnMut(usize, &T)) {
        self.hide();
        let block = self.block().filter(|block| block.slots.len() >= count).unwrap_or_else(|| {
            let mut slots = Vec::new();
            slots.resize_with(count.next_power_of_two().max(FIRST_SLOTS), T::default);
            Box::leak(Box::new(Block { count: AtomicUsize::new(0), slots: slots.into_boxed_slice() }))
        });
        for (i, slot) in block.slots[..count].iter().enumerate() {
            write(i, slot);
        }
        block.count.store(count, Ordering::Release);
        self.block.store(block as *const Block<T> as *mut Block<T>, Ordering::Release);
    }
}
impl<T: Default + Sync> Default for Published<T> {
    fn default() -> Self {
        Self::new()
    }
}
