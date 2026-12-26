use super::*;

#[test]
fn a_handle_is_of_one_type_and_gone_once_taken() {
    let mut handles = Handles::default();
    let first = handles.add(1, 70).unwrap();
    let second = handles.add(2, 80).unwrap();
    assert_eq!((first, second), (1, 2), "no handle is 0");
    assert_eq!(handles.object(1, first), Ok(70));
    assert!(handles.object(2, first).is_err(), "of another type");
    assert!(handles.object(1, 0).is_err());
    assert!(handles.object(1, 3).is_err());

    assert!(handles.take(2, first).is_err());
    assert_eq!(handles.take(1, first), Ok(70));
    assert!(handles.object(1, first).is_err(), "a handle taken is gone");
    assert!(handles.take(1, first).is_err(), "and is not taken twice");
}
