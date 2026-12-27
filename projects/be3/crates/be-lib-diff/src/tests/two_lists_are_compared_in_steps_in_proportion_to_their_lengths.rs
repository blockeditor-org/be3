use super::*;

/// Two lists are compared whole only while the pairs of places alike are few or the lists short,
/// however often they hold an item: 65,536 times each is more pairs than a type module's own 32
/// bits count. The items they are compared by otherwise make few pairs for each place.
#[test]
fn two_lists_are_compared_in_steps_in_proportion_to_their_lengths() {
    let once = vec![[1, 1]; 1_000_000];
    assert_eq!(whole_by(&once, once.len()), Some(Algorithm::Hunt));
    let equal = |times: usize| whole_by(&[[times as u64; 2]], times);
    assert_eq!(equal(1_024), Some(Algorithm::Hunt));
    assert_eq!(equal(COMPARED_WHOLE), Some(Algorithm::Myers));
    assert_eq!(equal(COMPARED_WHOLE + 1), None);
    assert_eq!(equal(1 << 16), None);
    for held in 0..200 {
        for wanted in 0..200 {
            let few = held * wanted <= COMMON * (held + wanted);
            assert_eq!(is_common(&[held, wanted]), !few, "{held} and {wanted}");
        }
    }
}
