use be_wasm_schema::{Key, Unknown, Value};

use super::*;

/// An editor sets a header whole, which must not erase what a newer build put in it.
#[test]
fn a_field_of_a_newer_builds_header_outlives_an_edit_of_the_rest() {
    let mut rest = Unknown::default();
    rest.keep(Key::new(99), Value::Fixed32(7)).unwrap();
    let mut newer = image("frame.png", b"pixels");
    newer.set_header(ImageHeader {
        rest: rest.clone(),
        ..newer.header().clone()
    });

    let mut held = ImageContent::decode(&newer.encode()).unwrap();
    let header = ImageHeader {
        width: 320,
        ..held.header().clone()
    };
    held.apply(&ImageOp::SetHeader(header));
    let saved = ImageContent::decode(&held.encode()).unwrap();
    assert_eq!((saved.header().width, &saved.header().rest), (320, &rest));
}
