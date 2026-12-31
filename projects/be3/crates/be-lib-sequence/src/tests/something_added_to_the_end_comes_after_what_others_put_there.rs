use super::*;

#[test]
fn something_added_to_the_end_comes_after_what_others_put_there() {
    let sequence = loaded("ab");
    let typed = typed(&mut sequence.clone(), ALICE, 2, "!");
    let appended = sequence.append(BOB, b"\n".to_vec()).expect("it is added");
    for order in [[&typed, &appended], [&appended, &typed]] {
        let mut sequence = sequence.clone();
        let mut undo = Vec::new();
        for op in order {
            undo.extend(sequence.inverse(op).map(|(back, _)| back));
            applied(&mut sequence, op);
        }
        assert_eq!(text(&sequence), "ab!\n");
        for back in undo.iter().rev() {
            applied(&mut sequence, back);
        }
        assert_eq!(text(&sequence), "ab");
    }
    let mut empty = loaded("");
    let first = empty.append(BOB, b"a".to_vec()).expect("it is added");
    applied(&mut empty, &first);
    assert_eq!(text(&empty), "a");
}
