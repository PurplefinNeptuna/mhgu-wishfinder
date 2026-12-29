//! The order that puts blocks of lines on the fewest pages, with the blocks of one group next to each other.
use alloc::{collections::BTreeMap, vec, vec::Vec};

/// A block's lines from the top of a page, and the group it stays with. Without one it can go anywhere.
#[derive(Clone, Copy)]
pub struct Block {
    pub rows: usize,
    pub group: Option<u16>,
}

/// The lines used once a block of `rows` follows `used` lines, blank ends of pages included. A block that does not fit
/// on the rest of its page starts the next one.
pub fn place(used: usize, rows: usize, page: usize) -> usize {
    if used % page + rows <= page { used + rows } else { used.next_multiple_of(page) + rows }
}

/// Orders kept at each step; a list that never has more gets the best order there is.
/// shortcut: past it only the orders with the fewest blank lines go on, raise it if a long list wastes a page.
const KEPT: usize = 256;

/// Things that can stand in for each other: their numbers, first to last, and the lines used after one of them.
struct Kind<F> {
    members: Vec<usize>,
    rows: usize,
    step: F,
}
/// The order of every member that uses the fewest lines after `used`, and that count. Of equal ones, the earliest.
fn best<F: Fn(usize) -> usize>(used: usize, kinds: &[Kind<F>]) -> (usize, Vec<usize>) {
    // Per how many of each kind are placed: (blank lines, order, lines used). Fewer lines are never worse later on.
    let mut layer = BTreeMap::from([(vec![0; kinds.len()], (0, Vec::new(), used))]);
    for _ in 0..kinds.iter().map(|k| k.members.len()).sum() {
        let mut next = BTreeMap::new();
        for (placed, (blank, order, used)) in &layer {
            for (k, kind) in kinds.iter().enumerate() {
                let Some(&member) = kind.members.get(placed[k]) else { continue };
                let after = (kind.step)(*used);
                let mut placed: Vec<usize> = placed.clone();
                placed[k] += 1;
                let mut order: Vec<usize> = order.clone();
                order.push(member);
                let state = (blank + after - used - kind.rows, order, after);
                match next.get_mut(&placed) {
                    Some(kept) if *kept <= state => {}
                    Some(kept) => *kept = state,
                    None => {
                        next.insert(placed, state);
                    }
                }
            }
        }
        if next.len() > KEPT {
            let mut states: Vec<_> = next.into_iter().collect();
            states.sort_unstable_by(|a, b| a.1.cmp(&b.1));
            states.truncate(KEPT);
            next = states.into_iter().collect();
        }
        layer = next;
    }
    layer.into_values().next().map_or((used, Vec::new()), |(_, order, used)| (used, order))
}

/// The order of `blocks` on pages of `page` lines: the fewest pages, then the shortest last page, then the order given.
pub fn order(blocks: &[Block], page: usize) -> Vec<usize> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, block) in blocks.iter().enumerate() {
        match groups.iter_mut().find(|g| block.group.is_some() && blocks[g[0]].group == block.group) {
            Some(group) => group.push(i),
            None => groups.push(vec![i]),
        }
    }
    // Each group from every line of a page: the lines it uses and its order.
    let from: Vec<Vec<(usize, Vec<usize>)>> = groups
        .iter()
        .map(|group| {
            let mut sizes: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            group.iter().for_each(|&i| sizes.entry(blocks[i].rows).or_default().push(i));
            let step = |rows| move |used| place(used, rows, page);
            let kinds: Vec<_> =
                sizes.into_iter().map(|(rows, members)| Kind { members, rows, step: step(rows) }).collect();
            (0..page).map(|line| best(line, &kinds)).collect()
        })
        .collect();
    let mut alike: BTreeMap<Vec<usize>, Vec<usize>> = BTreeMap::new();
    for (g, from) in from.iter().enumerate() {
        alike.entry(from.iter().map(|f| f.0).collect()).or_default().push(g);
    }
    let kinds: Vec<_> = alike
        .iter()
        .map(|(ends, members)| Kind {
            members: members.clone(),
            rows: groups[members[0]].iter().map(|&i| blocks[i].rows).sum(),
            step: |used: usize| used - used % page + ends[used % page],
        })
        .collect();
    let mut used = 0;
    let mut out = Vec::new();
    for g in best(0, &kinds).1 {
        let (end, order) = &from[g][used % page];
        out.extend(order);
        used = used - used % page + end;
    }
    out
}
