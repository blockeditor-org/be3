use super::*;

#[test]
fn nested_paste_field() {
    drive(
        "nested_paste",
        include_str!("../drive_native/nested_paste_field.drive"),
    );
}
