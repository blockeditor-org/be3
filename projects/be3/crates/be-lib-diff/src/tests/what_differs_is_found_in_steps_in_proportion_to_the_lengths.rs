use super::*;

/// Lists all different, sorted anew, with every tenth item left, of a few items over and over, of
/// more equal items than a type module's 32 bits count the pairs of, with each item twice, and
/// with common items between rare ones: the regions found make the one the other, in at most so
/// many steps for each item.
#[test]
fn what_differs_is_found_in_steps_in_proportion_to_the_lengths() {
    let old: Vec<u32> = (0..20_000_u32)
        .map(|at| at.wrapping_mul(0x9E37_79B1))
        .collect();
    let mut sorted = old.clone();
    sorted.sort_unstable();
    let other: Vec<u32> = old.iter().map(|item| !item).collect();
    let tenth = old.iter().zip(&other).enumerate();
    let tenth: Vec<u32> = tenth
        .map(|(at, (item, other))| if at % 10 == 0 { *item } else { *other })
        .collect();
    let few: Vec<u32> = sorted.iter().map(|item| item & 3).collect();
    let fewer: Vec<u32> = old.iter().map(|item| item >> 30).collect();
    let equal = vec![0; 1 << 16];
    let equal_apart = [&[1], &*equal, &[2]].concat();
    let equal_within = [&[3], &*equal, &[4]].concat();
    let twice: Vec<u32> = old.iter().flat_map(|item| [*item; 2]).collect();
    let common = |every: usize| -> Vec<u32> {
        let items = old.iter().enumerate();
        items
            .map(|(at, item)| if at % every == 0 { *item } else { item & 3 })
            .collect()
    };
    let (rare, rarer) = (common(500), common(1_000));
    for (name, old, new, most) in [
        ("other", &old, &other, 1),
        ("sorted", &old, &sorted, 20_000),
        ("tenth", &old, &tenth, 2_000),
        ("few", &few, &fewer, 1),
        ("equal", &equal_apart, &equal_within, 1),
        ("twice", &old, &twice, 20_000),
        ("common", &rare, &rarer, 20_000),
    ] {
        let mut regions = Vec::new();
        let steps = steps(|| regions = changed_regions(old, new));
        let items = (old.len() + new.len()) as u64;
        assert!(steps <= 40 * items, "{name}: {steps}");
        assert!(regions.len() <= most, "{name}: {}", regions.len());
        assert!(made(old, new, &regions) == *new, "{name}");
    }
}
