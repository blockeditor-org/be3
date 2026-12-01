use super::*;

#[test]
fn document_order() {
    drive(
        "document_order",
        include_str!("../drive/document_order.drive"),
    );
}
