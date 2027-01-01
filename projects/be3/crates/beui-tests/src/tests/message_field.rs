use super::*;

#[test]
fn message_field() {
    drive(
        "message_field",
        include_str!("../drive/message_field.drive"),
    );
}
