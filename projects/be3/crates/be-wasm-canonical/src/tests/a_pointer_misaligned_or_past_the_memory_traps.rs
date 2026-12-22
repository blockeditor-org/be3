use super::*;

#[test]
fn a_pointer_misaligned_or_past_the_memory_traps() {
    let mut guest = Fake::new(64);
    assert_eq!(value::<8>(&mut guest, 56, 8), Ok([0; 8]));
    assert!(value::<8>(&mut guest, 60, 8).is_err(), "misaligned");
    assert!(value::<8>(&mut guest, 60, 4).is_err(), "past the end");
    assert!(
        value::<8>(&mut guest, u32::MAX - 7, 8).is_err(),
        "far past it"
    );
    assert!(list(&mut guest, 2, 1, 4, 4).is_err(), "misaligned");
    assert!(list(&mut guest, 60, 2, 4, 4).is_err(), "past the end");
    assert!(
        list(&mut guest, 64, 0, 4, 4).is_ok(),
        "an empty list may be at the end"
    );
    assert!(
        list(&mut guest, 68, 0, 4, 4).is_err(),
        "but not past it, though nothing is read"
    );
    assert!(
        list(&mut guest, 0, u32::MAX, 24, 4).is_err(),
        "longer than any list"
    );
}
