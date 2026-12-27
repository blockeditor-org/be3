use super::*;

/// Two lists all different, sorted anew, with every tenth item left, and of a few items over and
/// over: the regions found make the one the other, comparing each item so many times at most.
#[test]
fn what_differs_is_found_in_steps_in_proportion_to_the_lengths() {
    let old: Vec<u32> = (0..ITEMS).map(|at| at.wrapping_mul(0x9E37_79B1)).collect();
    let mut sorted = old.clone();
    sorted.sort_unstable();
    let other: Vec<u32> = old.iter().map(|item| !item).collect();
    let tenth = old.iter().zip(&other).enumerate();
    let tenth: Vec<u32> = tenth
        .map(|(at, (item, other))| if at % 10 == 0 { *item } else { *other })
        .collect();
    let few: Vec<u32> = old.iter().map(|item| item >> 30).collect();
    for (name, new, most) in [
        ("other", &other, 1),
        ("sorted", &sorted, usize::MAX),
        ("tenth", &tenth, 2_000),
        ("few", &few, 1),
    ] {
        let counted = |items: &[u32]| items.iter().copied().map(Counted).collect::<Vec<_>>();
        let (from, to) = (counted(&old), counted(new));
        COMPARED.with(|compared| compared.set(0));
        let regions = changed_regions(&from, &to);
        let compared = COMPARED.with(Cell::get);
        assert!(compared < 100 * old.len(), "{name}: {compared}");
        assert!(regions.len() <= most, "{name}: {}", regions.len());
        let mut made = Vec::new();
        let mut at = 0;
        for (a, b) in regions {
            made.extend_from_slice(&old[at..a.start]);
            made.extend_from_slice(&new[b]);
            at = a.end;
        }
        made.extend_from_slice(&old[at..]);
        assert!(made == *new, "{name}");
    }
}
