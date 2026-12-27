use super::*;

/// Of short lists, the fewest items there are to remove and add are; long ones, of common items
/// with some rare ones between, are made each other too.
#[test]
fn random_lists_are_made_each_other_with_the_fewest_changes() {
    let mut below = random();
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
        assert_eq!(made(&old, &new, &regions), new);
    }
    for _ in 0..20 {
        let mut list = || -> Vec<u64> {
            let items = 0..COMPARED_WHOLE as u64 + below(4_000);
            items
                .map(|at| match below(40) {
                    0 => 10 + at / 50,
                    _ => below(4),
                })
                .collect()
        };
        let (old, new) = (list(), list());
        let regions = changed_regions(&old, &new);
        assert!(regions.len() > 1, "nothing in common was found");
        assert!(made(&old, &new, &regions) == new);
    }
}
