/// RendOGL 0x2004c860. Pass the entire view in submission order, including
/// non-water items: partition swaps determine the blend order of equal keys.
pub fn sort_render_key_pairs<T>(mut pairs: &mut [(u32, T)]) {
    while pairs.len() > 8 {
        pairs.swap(0, pairs.len() / 2);
        let pivot = pairs[0].0;
        let mut left = 1;
        let mut right = pairs.len() - 1;
        loop {
            while left < pairs.len() && pairs[left].0 <= pivot {
                left += 1;
            }
            while right > 0 && pairs[right].0 >= pivot {
                right -= 1;
            }
            if left > right {
                break;
            }
            pairs.swap(left, right);
            left += 1;
            right -= 1;
        }
        pairs.swap(0, right);
        // The scans can cross over a run of pivot keys. Leave that run alone.
        let (prefix, suffix) = pairs.split_at_mut(left);
        let prefix = &mut prefix[..right];
        let (small, large) = if prefix.len() < suffix.len() {
            (prefix, suffix)
        } else {
            (suffix, prefix)
        };
        sort_render_key_pairs(small);
        pairs = large;
    }

    // Select the first maximum, including when every remaining key ties.
    for end in (1..pairs.len()).rev() {
        let mut max = 0;
        for i in 1..=end {
            if pairs[i].0 > pairs[max].0 {
                max = i;
            }
        }
        pairs.swap(max, end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_keys_at_partition_cutoff() {
        for expected in [&[1, 2, 3, 4, 5, 6, 7, 0][..], &[4, 1, 2, 3, 0, 5, 6, 7, 8]] {
            let mut queue: Vec<_> = (0..expected.len()).map(|i| (0x80003e80, i)).collect();
            sort_render_key_pairs(&mut queue);
            assert!(queue.iter().map(|p| p.1).eq(expected.iter().copied()));
        }
    }

    #[test]
    fn mixed_keys_keep_payloads_and_sort_unsigned() {
        for len in 0..128 {
            let keys = [0x80003e80, 0x30003100, 0x90052d80, 0x30003d00, 0x80003e80];
            let mut queue: Vec<_> = (0..len).map(|i| (keys[i % keys.len()], i)).collect();
            let original = queue.clone();
            sort_render_key_pairs(&mut queue);
            assert!(queue.is_sorted_by_key(|p| p.0));
            queue.sort_by_key(|p| p.1);
            assert_eq!(queue, original);
        }
    }
}
