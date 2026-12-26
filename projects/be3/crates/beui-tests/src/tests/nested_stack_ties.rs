use super::*;

#[test]
fn nested_stack_ties() {
    drive(
        "nested_stack_ties",
        include_str!("../drive/nested_stack_ties.drive"),
    );
}
