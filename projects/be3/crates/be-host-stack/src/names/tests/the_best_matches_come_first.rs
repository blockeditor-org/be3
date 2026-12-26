use super::*;

#[test]
fn the_best_matches_come_first() {
    let mut names = table();
    put(&mut names, 1, None, "Trips");
    put(&mut names, 2, Some(1), "Packing");
    put(&mut names, 3, None, "All trips planned");
    put(&mut names, 4, None, "Old trips planned");
    assert_eq!(
        found(&names, "trips"),
        [
            "Trips",
            "All trips planned",
            "Old trips planned",
            "Trips/Packing"
        ],
        "a whole name, the starts of words, then what its folder's name matches"
    );
    names.opened(HashSet::from([Uuid::from_u128(4)]));
    names.opened(HashSet::new());
    assert_eq!(
        found(&names, "trips"),
        [
            "Trips",
            "Old trips planned",
            "All trips planned",
            "Trips/Packing"
        ],
        "of those that match as well, the one shown lately"
    );
}
