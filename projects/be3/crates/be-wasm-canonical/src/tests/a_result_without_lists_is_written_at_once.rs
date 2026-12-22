use super::*;

#[test]
fn a_result_without_lists_is_written_at_once() {
    let mut guest = Fake::new(64);
    let mut head = [0; 8];
    let mut result = Lowering::new(&mut head, 4);
    result.put(0, 0, 7u32.to_le_bytes());
    result.put(0, 4, [1]);
    guest.memory[16..24].fill(9);
    result.give(&mut guest, 16).unwrap();
    assert!(guest.owed.is_none());
    assert_eq!(
        guest.memory[16..24],
        [7, 0, 0, 0, 1, 9, 9, 9],
        "what its case does not hold stays as it was"
    );

    let misplaced = Lowering::new(&mut [0; 8], 4).give(&mut guest, 18);
    assert!(misplaced.is_err());
}
