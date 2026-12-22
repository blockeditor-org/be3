use super::*;

#[test]
fn a_freed_handle_is_the_next_given() {
    let mut handles = Handles::default();
    for object in 0..4 {
        handles.add(0, object).unwrap();
    }
    handles.take(0, 2).unwrap();
    handles.take(0, 3).unwrap();
    assert_eq!(handles.add(0, 9), Ok(3), "the last freed first");
    assert_eq!(handles.add(0, 9), Ok(2));
    assert_eq!(handles.add(0, 9), Ok(5));
}
