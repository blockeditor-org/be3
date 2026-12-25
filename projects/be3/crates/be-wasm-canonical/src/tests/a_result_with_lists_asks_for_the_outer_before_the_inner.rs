use super::*;

#[test]
fn a_result_with_lists_asks_for_the_outer_before_the_inner() {
    // list<string> of "ab" and "", as { pointer, length } at 0.
    let mut guest = Fake::new(256);
    let mut head = [0; 8];
    let mut result = Lowering::new(&mut head, 4);
    let strings = result.list(0, 0, 2, 8, 4).unwrap();
    result.bytes(strings, 0, b"ab".to_vec()).unwrap();
    result.bytes(strings, 8, Vec::new()).unwrap();
    result.give(&mut guest, 0).unwrap();
    assert_eq!(guest.memory[..8], [0; 8], "nothing is written until paid");
    let owed = guest.owed.take().expect("it holds lists");
    owed.pay(&mut guest).unwrap();

    assert_eq!(
        guest.asked,
        [(4, 16), (1, 2), (1, 0)],
        "an empty list asks too"
    );
    let word = |at: usize| u32::from_le_bytes(guest.memory[at..at + 4].try_into().unwrap());
    let list = word(0) as usize;
    assert_eq!(word(4), 2);
    let first = word(list) as usize;
    assert_eq!(word(list + 4), 2);
    assert_eq!(&guest.memory[first..first + 2], b"ab");
    assert_eq!(word(list + 12), 0);
}
