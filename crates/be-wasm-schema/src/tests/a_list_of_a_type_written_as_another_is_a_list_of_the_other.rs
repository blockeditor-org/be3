use super::*;
use std::rc::Rc;
use std::sync::Arc;

#[test]
fn a_list_of_a_type_written_as_another_is_a_list_of_the_other() {
    // Packed numbers, as the descriptor says: a newtype's or a pointer's list is its field's.
    let numbers = bytes(&vec![1u32, 2, 3]);
    assert_eq!(bytes(&vec![Wrap(1), Wrap(2), Wrap(3)]), numbers);
    assert_eq!(
        bytes(&vec![Box::new(1u32), Box::new(2), Box::new(3)]),
        numbers
    );
    assert_eq!(
        bytes(&vec![
            Arc::new(Wrap(1)),
            Arc::new(Wrap(2)),
            Arc::new(Wrap(3))
        ]),
        numbers
    );
    assert_eq!(
        decode::<Vec<Wrap>>(&numbers),
        Ok(vec![Wrap(1), Wrap(2), Wrap(3)])
    );
    assert_eq!(
        decode::<Vec<Rc<u32>>>(&numbers),
        Ok(vec![Rc::new(1), Rc::new(2), Rc::new(3)])
    );
    // Bytes.
    let run = bytes(&vec![7u8, 8]);
    assert_eq!(bytes(&vec![WrapByte(7), WrapByte(8)]), run);
    assert_eq!(bytes(&vec![Box::new(7u8), Box::new(8)]), run);
    assert_eq!(
        decode::<Vec<WrapByte>>(&run),
        Ok(vec![WrapByte(7), WrapByte(8)])
    );
    // Floats keep one NaN either way.
    assert_eq!(bytes(&vec![Box::new(f64::NAN)]), bytes(&vec![-f64::NAN]));
    // Items stay items.
    let texts = bytes(&vec!["a".to_owned()]);
    assert_eq!(bytes(&vec![Box::new("a".to_owned())]), texts);
    assert_eq!(
        Descriptor::of::<Vec<Wrap>>().wire(&Descriptor::of::<Vec<Wrap>>().root),
        Wire::Packed
    );
}
