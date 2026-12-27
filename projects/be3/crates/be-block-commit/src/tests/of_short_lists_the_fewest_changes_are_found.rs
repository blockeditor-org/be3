use super::*;

/// Of short lists, the fewest items there are to remove and add are.
#[test]
fn of_short_lists_the_fewest_changes_are_found() {
    let mut state = 7_u64;
    let mut below = |bound: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % bound
    };
    for _ in 0..2_000 {
        let mut list = || -> Vec<u64> { (0..below(12)).map(|_| below(4)).collect() };
        let (old, new) = (list(), list());
        let mut alike = vec![vec![0; new.len() + 1]; old.len() + 1];
        for (a, item) in old.iter().enumerate() {
            for (b, other) in new.iter().enumerate() {
                alike[a + 1][b + 1] = match item == other {
                    true => alike[a][b] + 1,
                    false => alike[a][b + 1].max(alike[a + 1][b]),
                };
            }
        }
        let regions = changed_regions(&old, &new);
        let changed: usize = regions.iter().map(|(a, b)| a.len() + b.len()).sum();
        let fewest = old.len() + new.len() - 2 * alike[old.len()][new.len()];
        assert_eq!(changed, fewest, "{old:?} to {new:?}: {regions:?}");
        let made: Vec<u64> = {
            let mut made = old.clone();
            for (a, b) in regions.into_iter().rev() {
                made.splice(a, new[b].iter().copied());
            }
            made
        };
        assert_eq!(made, new);
    }
}
