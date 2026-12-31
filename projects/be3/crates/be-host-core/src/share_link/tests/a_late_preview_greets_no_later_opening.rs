use super::*;

#[test]
fn a_late_preview_greets_no_later_opening() {
    let mut stack = crate::StackState::open(
        be_host_stack::accounts::AccountStore::open(":memory:").expect("the accounts open"),
        false,
    )
    .expect("the stack's state opens");
    let missing = |stack: &crate::StackState| {
        (stack.share_links.previews.1).send(Previewed(InviteCode::generate(), Ok(None)));
    };
    stack.share_links.show();
    missing(&stack);
    crate::desk().deliver(&mut stack);
    assert!(stack.share_links.error.is_some(), "the dialog says it");

    missing(&stack);
    stack.share_links.close();
    stack.share_links.show();
    crate::desk().deliver(&mut stack);
    assert!(
        stack.share_links.error.is_none(),
        "closed, it asked nothing"
    );
}
