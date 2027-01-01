use super::*;

/// Forty folders of a name with two notes in each, under the ids `id` gives.
fn filled(id: impl Fn(u128) -> u128) -> Names {
    let mut names = table();
    for folder in 0..40 {
        let holder = id(folder);
        put(&mut names, holder, None, &format!("Budget {folder:02}"));
        for (at, name) in ["Costs", "Rent"].into_iter().enumerate() {
            let note = id(100 + 2 * folder + at as u128);
            let changed = (note, 1 + folder as u64);
            put_changed(&mut names, NOTE, changed, Some(holder), name);
        }
    }
    names
}

#[test]
fn matches_as_good_as_each_other_come_in_one_order_whatever_their_ids() {
    let (rising, falling) = (filled(|id| id + 1), filled(|id| 1_000 - id));
    let all = found(&rising, "budget");
    assert_eq!(all.len(), FOUND);
    assert_eq!(all, found(&falling, "budget"));
    // None changed since the other: by name.
    assert_eq!(all[..2], ["Budget 00", "Budget 01"]);
    // Of what lies in the first of them, what changed last comes first, then by name.
    assert_eq!(
        all[40..43],
        ["Budget 05/Costs", "Budget 04/Costs", "Budget 04/Rent"]
    );
    // One the server has yet to take is the newest.
    let mut names = table();
    for (id, changed, name) in [(1, 5, "Trip one"), (2, 0, "Trip two"), (3, 9, "Trip three")] {
        put_changed(&mut names, NOTE, (id, changed), None, name);
    }
    assert_eq!(
        found(&names, "trip"),
        ["Trip two", "Trip three", "Trip one"]
    );
    // Of one name, by the folders.
    let mut names = table();
    for (folder, name) in [(3, "Coast"), (2, "Desert"), (1, "forest")] {
        put(&mut names, folder, None, name);
        put(&mut names, 20 - folder, Some(folder), "Trip");
    }
    assert_eq!(
        found(&names, "trip"),
        ["Coast/Trip", "Desert/Trip", "forest/Trip"]
    );
}
