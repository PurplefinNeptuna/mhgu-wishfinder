//! Tests for `wishfinder_core::mailbox`.
use wishfinder_core::mailbox::*;
#[test]
fn drops_when_full_and_reuses_slots() {
    let box_ = Mailbox::<u32, 2>::new();
    assert!(box_.pop().is_none());
    assert!(box_.push(1) && box_.push(2) && !box_.push(3));
    assert_eq!((box_.take_dropped(), box_.take_dropped()), (1, 0), "counted once");
    let first = box_.pop().unwrap();
    assert!(box_.push(4));
    let mut got = [first, box_.pop().unwrap(), box_.pop().unwrap()];
    got.sort();
    assert_eq!(got, [1, 2, 4]);
    assert!(box_.pop().is_none());
}
