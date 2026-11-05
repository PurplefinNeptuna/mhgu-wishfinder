//! Lock-free hand-off from native hooks to `forge_onUpdate`. A hook never waits:
//! when every slot is taken the value is dropped and the caller is told.
use core::{
    cell::UnsafeCell,
    sync::atomic::{AtomicU8, Ordering},
};
const EMPTY: u8 = 0;
const WRITING: u8 = 1;
const FULL: u8 = 2;
const READING: u8 = 3;

pub struct Mailbox<T: Copy, const N: usize> {
    state: [AtomicU8; N],
    value: [UnsafeCell<Option<T>>; N],
}
// SAFETY: a slot's value is touched only by whoever moved its state word to
// WRITING or READING, and the Release/Acquire pairs below publish the contents.
unsafe impl<T: Copy + Send, const N: usize> Sync for Mailbox<T, N> {}
impl<T: Copy, const N: usize> Mailbox<T, N> {
    pub const fn new() -> Self {
        Self {
            state: [const { AtomicU8::new(EMPTY) }; N],
            value: [const { UnsafeCell::new(None) }; N],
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
        false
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drops_when_full_and_reuses_slots() {
        let box_ = Mailbox::<u32, 2>::new();
        assert!(box_.pop().is_none());
        assert!(box_.push(1) && box_.push(2) && !box_.push(3));
        let first = box_.pop().unwrap();
        assert!(box_.push(4));
        let mut got = [first, box_.pop().unwrap(), box_.pop().unwrap()];
        got.sort();
        assert_eq!(got, [1, 2, 4]);
        assert!(box_.pop().is_none());
    }
}
