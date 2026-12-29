//! Lock-free hand-off from native hooks and other plugins to `forge_onUpdate`. A push never waits and is never
//! refused: each value is one allocation, freed when the update takes it.
use alloc::{boxed::Box, vec::Vec};
use core::sync::atomic::{AtomicPtr, Ordering};

struct Node<T> {
    value: T,
    next: *mut Node<T>,
}
pub struct Queue<T> {
    head: AtomicPtr<Node<T>>,
}
// SAFETY: a node belongs to the pusher until the exchange publishes it, then to whoever `drain` hands the list to.
unsafe impl<T: Send> Sync for Queue<T> {}
impl<T> Queue<T> {
    pub const fn new() -> Self {
        Self { head: AtomicPtr::new(core::ptr::null_mut()) }
    }
    pub fn push(&self, value: T) {
        let node = Box::into_raw(Box::new(Node { value, next: self.head.load(Ordering::Relaxed) }));
        // SAFETY: `node` is this call's alone until the exchange succeeds.
        while let Err(head) =
            self.head.compare_exchange_weak(unsafe { (*node).next }, node, Ordering::Release, Ordering::Relaxed)
        {
            unsafe { (*node).next = head };
        }
    }
    /// Everything pushed so far, in the order it was pushed.
    pub fn drain(&self) -> Vec<T> {
        let mut out = Vec::new();
        let mut head = self.head.swap(core::ptr::null_mut(), Ordering::Acquire);
        while !head.is_null() {
            // SAFETY: the swap took the whole list, so no one else holds these nodes.
            let node = unsafe { Box::from_raw(head) };
            head = node.next;
            out.push(node.value);
        }
        out.reverse();
        out
    }
}
impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self::new()
    }
}
impl<T> Drop for Queue<T> {
    fn drop(&mut self) {
        self.drain();
    }
}
