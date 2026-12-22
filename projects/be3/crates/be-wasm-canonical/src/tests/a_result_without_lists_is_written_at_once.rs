use super::*;

#[test]
fn a_result_without_lists_is_written_at_once() {
    let mut guest = Fake::new(64);
    let mut result = Lowering::new(8, 4);
    result.put(0, 0, 7u32.to_le_bytes());
    result.put(0, 4, [1]);
    result.give(&mut guest, 16).unwrap();
    assert!(guest.owed.is_none());
    assert_eq!(guest.memory[16..24], [7, 0, 0, 0, 1, 0, 0, 0]);

    let misplaced = Lowering::new(8, 4).give(&mut guest, 18);
    assert!(misplaced.is_err());
}
