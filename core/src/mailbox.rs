//! Lock-free hand-off from native hooks to `forge_onUpdate`. A hook never waits:
//! when every slot is taken the value is dropped and the caller is told.
use core::{
    cell::UnsafeCell,
    sync::atomic::{AtomicU8, AtomicU32, Ordering},
};
const EMPTY: u8 = 0;
const WRITING: u8 = 1;
const FULL: u8 = 2;
const READING: u8 = 3;

pub struct Mailbox<T: Copy, const N: usize> {
    state: [AtomicU8; N],
    value: [UnsafeCell<Option<T>>; N],
    dropped: AtomicU32,
}
// SAFETY: a slot's value is touched only by whoever moved its state word to
// WRITING or READING, and the Release/Acquire pairs below publish the contents.
unsafe impl<T: Copy + Send, const N: usize> Sync for Mailbox<T, N> {}
impl<T: Copy, const N: usize> Mailbox<T, N> {
    pub const fn new() -> Self {
        Self {
            state: [const { AtomicU8::new(EMPTY) }; N],
            value: [const { UnsafeCell::new(None) }; N],
            dropped: AtomicU32::new(0),
        }
    }
    pub fn push(&self, value: T) -> bool {
        for (state, slot) in self.state.iter().zip(&self.value) {
            if state
                .compare_exchange(EMPTY, WRITING, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
            {
                unsafe { *slot.get() = Some(value) };
                state.store(FULL, Ordering::Release);
                return true;
            }
        }
        self.dropped.fetch_add(1, Ordering::Relaxed);
        false
    }
    /// How many values found every slot taken since the last call.
    pub fn take_dropped(&self) -> u32 {
        self.dropped.swap(0, Ordering::Relaxed)
    }
    pub fn pop(&self) -> Option<T> {
        for (state, slot) in self.state.iter().zip(&self.value) {
            if state
                .compare_exchange(FULL, READING, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
            {
                let value = unsafe { (*slot.get()).take() };
                state.store(EMPTY, Ordering::Release);
                return value;
            }
        }
        None
    }
}
impl<T: Copy, const N: usize> Default for Mailbox<T, N> {
    fn default() -> Self {
        Self::new()
    }
}
