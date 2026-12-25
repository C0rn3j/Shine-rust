//! Both versions sort all directed slots, even those discarded by v51 merging.
//! Equal flood sizes matter because completed rows prune subsequent flows.
use super::Bits;

#[test]
fn tie_order_includes_removed_slots() {
    let rows = vec![Bits::new(8); 8];
    assert_eq!(by_flood_size(&[true; 8], &rows), [1, 2, 3, 4, 5, 6, 7, 0]);
    let mut active = [true; 9];
    active[1] = false;
    assert_eq!(by_flood_size(&active, &rows), [3, 1, 2, 0, 4, 5, 6, 7]);
    let mut mixed = [
        (3, 0),
        (2, 1),
        (4, 2),
        (4, 3),
        (2, 4),
        (1, 5),
        (0, 6),
        (3, 7),
        (2, 8),
    ];
    sort(&mut mixed);
    assert_eq!(mixed.map(|s| s.0), [0, 1, 2, 2, 2, 3, 3, 4, 4]);
}

pub(super) fn by_flood_size(active: &[bool], rows: &[Bits]) -> Vec<usize> {
    let mut ids = rows.iter().enumerate();
    let mut slots: Vec<_> = active
        .iter()
        .map(|&keep| {
            if keep {
                let (id, row) = ids.next().unwrap();
                (row.0.iter().map(|w| w.count_ones()).sum::<u32>(), id)
            } else {
                (0, usize::MAX)
            }
        })
        .collect();
    sort(&mut slots);
    slots
        .into_iter()
        .filter_map(|(_, id)| (id != usize::MAX).then_some(id))
        .collect()
}

// 00453bde / 0046fa64 partition around the middle element. The two scans skip
// equal keys from opposite ends; neither partition includes their overlap.
fn sort(slots: &mut [(u32, usize)]) {
    let mut pending = vec![slots];
    while let Some(a) = pending.pop() {
        if a.len() <= 8 {
            // 0046fbb8 takes the first maximum on ties.
            for end in (1..a.len()).rev() {
                let mut max = 0;
                for i in 1..=end {
                    if a[i].0 > a[max].0 {
                        max = i;
                    }
                }
                a.swap(max, end);
            }
            continue;
        }
        a.swap(0, a.len() / 2);
        let pivot = a[0].0;
        let (mut left, mut right) = (1, a.len() - 1);
        loop {
            while left < a.len() && a[left].0 <= pivot {
                left += 1;
            }
            while right > 0 && a[right].0 >= pivot {
                right -= 1;
            }
            if left > right {
                break;
            }
            a.swap(left, right);
            left += 1;
            right -= 1;
        }
        a.swap(0, right);
        let (lo, hi) = a.split_at_mut(left);
        pending.push(&mut lo[..right]);
        pending.push(hi);
    }
}
