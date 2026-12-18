use super::*;
use std::rc::Rc;
use std::sync::Arc;

#[test]
fn shared_text_and_lists_read_back() {
    let text: Box<str> = "boxed".into();
    assert_eq!(decode::<Box<str>>(&bytes(&text)), Ok(text.clone()));
    assert_eq!(bytes(&text), bytes("boxed"));
    let shared: Arc<str> = "shared".into();
    assert_eq!(decode::<Arc<str>>(&bytes(&shared)), Ok(shared));
    let numbers: Box<[u32]> = vec![1, 2, 3].into();
    assert_eq!(decode::<Box<[u32]>>(&bytes(&numbers)), Ok(numbers.clone()));
    assert_eq!(bytes(&numbers), bytes(&vec![1u32, 2, 3]));
    let counted: Rc<[u8]> = vec![9, 8].into();
    assert_eq!(decode::<Rc<[u8]>>(&bytes(&counted)), Ok(counted));
    assert_eq!(Descriptor::of::<Box<str>>().root, Shape::Text);
}
