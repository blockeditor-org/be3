use super::*;

#[test]
fn decoding_allocates_within_a_budget() {
    let list = |wire, count| {
        let mut w = Writer::new();
        w.list_header(wire, count);
        outermost(Wire::List, &w.into_bytes())
    };
    // A list of four billion units, in eight bytes.
    let units = list(Wire::Empty, u32::MAX as usize);
    assert_eq!(units.len(), 8);
    assert_eq!(kind(decode::<Vec<()>>(&units)), ErrorKind::OverBudget);
    // A list claiming more items than its bytes could hold is refused before allocating.
    let many = list(Wire::Message, 1000);
    assert_eq!(kind(decode::<Vec<PersonV1>>(&many)), ErrorKind::BadList);
    // The budget is the caller's to give.
    let list = bytes(&vec![(); 100]);
    assert_eq!(decode_with_budget::<Vec<()>>(&list, 100), Ok(vec![(); 100]));
    assert_eq!(
        kind(decode_with_budget::<Vec<()>>(&list, 99)),
        ErrorKind::OverBudget
    );
}
