//! Tests for `wishfinder_core::queue`.
use wishfinder_core::queue::*;
#[test]
fn keeps_every_value_in_order() {
    let queue = Queue::<u32>::new();
    assert!(queue.drain().is_empty());
    (0..300).for_each(|i| queue.push(i));
    assert_eq!(queue.drain(), (0..300).collect::<Vec<u32>>());
    assert!(queue.drain().is_empty());
}
#[test]
fn threads_lose_nothing() {
    let queue = Queue::<u32>::new();
    let mut got = Vec::new();
    std::thread::scope(|scope| {
        for t in 0..4 {
            let queue = &queue;
            scope.spawn(move || (0..5000).for_each(|i| queue.push(t << 16 | i)));
        }
        while got.len() < 20_000 {
            got.extend(queue.drain());
        }
    });
    for t in 0..4 {
        let mine: Vec<u32> = got.iter().filter(|&&v| v >> 16 == t).map(|v| v & 0xffff).collect();
        assert_eq!(mine, (0..5000).collect::<Vec<u32>>(), "each thread's own order");
    }
}
