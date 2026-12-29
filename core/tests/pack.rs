//! Tests for `wishfinder_core::pack`: against every possible order of short lists, and one past `KEPT`.
use wishfinder_core::pack::*;

fn used(blocks: &[Block], order: &[usize], page: usize) -> usize {
    order.iter().fold(0, |used, &i| place(used, blocks[i].rows, page))
}
fn together(blocks: &[Block], order: &[usize]) -> bool {
    let runs = order.chunk_by(|&a, &b| blocks[a].group.is_some() && blocks[a].group == blocks[b].group);
    let mut seen: Vec<_> = runs.filter_map(|run| blocks[run[0]].group).collect();
    let all = seen.len();
    seen.sort();
    seen.dedup();
    seen.len() == all
}
/// The fewest lines over every order that keeps the groups together.
fn fewest(blocks: &[Block], page: usize, order: &mut Vec<usize>) -> usize {
    if order.len() == blocks.len() {
        return if together(blocks, order) { used(blocks, order, page) } else { usize::MAX };
    }
    let mut least = usize::MAX;
    for i in 0..blocks.len() {
        if !order.contains(&i) {
            order.push(i);
            least = least.min(fewest(blocks, page, order));
            order.pop();
        }
    }
    least
}
/// The same numbers each run.
fn numbers() -> impl FnMut(usize) -> usize {
    let mut seed = 7u64;
    move |below| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % below
    }
}
fn random(next: &mut impl FnMut(usize) -> usize, n: usize, groups: usize) -> Vec<Block> {
    let mut block = || {
        let rows = if next(20) == 0 { 12 + next(9) } else { 2 + next(8) };
        Block { rows, group: Some(next(groups + 1) as u16).filter(|&g| g != 0) }
    };
    (0..n).map(|_| block()).collect()
}

#[test]
fn no_order_uses_fewer_lines() {
    let mut next = numbers();
    for case in 0..400 {
        let n = 1 + next(6);
        let blocks = random(&mut next, n, 3);
        let page = 11 + case % 2;
        let found = order(&blocks, page);
        assert!(together(&blocks, &found) && found.len() == n);
        assert_eq!(used(&blocks, &found, page), fewest(&blocks, page, &mut Vec::new()), "case {case}");
    }
}
#[test]
fn blocks_that_fit_keep_their_order() {
    let block = |rows, group| Block { rows, group };
    assert_eq!(order(&[block(3, None), block(2, Some(1)), block(4, Some(2))], 11), [0, 1, 2]);
    assert_eq!(order(&[block(3, Some(1)), block(2, Some(2)), block(4, Some(1))], 11), [0, 2, 1], "a group together");
    assert_eq!(order(&[], 11), []);
}
#[test]
fn a_quest_with_three_monsters_fills_its_first_pages() {
    // Quest 11406: four Diablos materials, one of Hermitaur, two of Deviljho; 26 lines.
    let rows = [(6, 1), (6, 1), (3, 1), (3, 1), (2, 2), (2, 3), (4, 3)];
    let blocks = rows.map(|(rows, group)| Block { rows, group: Some(group) });
    let found = order(&blocks, 11);
    assert!(together(&blocks, &found));
    assert_eq!(used(&blocks, &found, 11), 26, "no blank line before the last page: {found:?}");
}
#[test]
fn a_long_list_has_every_block_once() {
    let blocks = random(&mut numbers(), 120, 12);
    let mut found = order(&blocks, 11);
    assert!(together(&blocks, &found));
    let given: Vec<usize> = (0..120).collect();
    assert!(used(&blocks, &found, 11) < used(&blocks, &given, 11));
    found.sort();
    assert_eq!(found, given);
}
