use super::*;

#[test]
fn blocks_no_app_shows_take_no_place_of_those_one_does() {
    let mut names = table();
    for hidden in 1..=2 * FOUND as u128 {
        put(&mut names, hidden, None, "Plan");
        let row = names.rows.get_mut(&Uuid::from_u128(hidden));
        row.expect("it was put").content_type = Uuid::from_u128(8);
    }
    put(&mut names, 1_000, Some(1), "Costs");
    assert_eq!(found(&names, "plan"), ["Plan/Costs"]);
}
