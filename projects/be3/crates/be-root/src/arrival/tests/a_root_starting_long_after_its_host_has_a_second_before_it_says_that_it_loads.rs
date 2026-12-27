use super::*;

/// Its host's clock runs on as the root starts again on a new GPU.
#[test]
fn a_root_starting_long_after_its_host_has_a_second_before_it_says_that_it_loads() {
    let arrival = Arrival::default();
    assert_eq!(at(&arrival, 0), (Shows::Nothing, false));
    assert_eq!(at(&arrival, 999), (Shows::Nothing, false));
    assert_eq!(at(&arrival, 1_000), (Shows::Loading, false));
    assert_eq!(at(&arrival, 4_999), (Shows::Loading, false));
    assert_eq!(at(&arrival, 5_000), (Shows::Loading, true));
}
