use be_host_stack::invite_link;
use be_wasm_password::Password;
use be_wasm_stack_api::CoreCommand;

use super::*;

/// A link the host was opened at (`host.opened-links`, which a root asks the stack to open as
/// `core-command.open-link`) opens as its address names it: an invitation's at once, a share's
/// or a contact's once the organization open is ready, so neither dialog shows before then; an
/// address that names none opens nothing.
#[test]
fn a_link_the_host_was_opened_at_opens_as_its_address_names() {
    let mut stack = StackState::open(
        AccountStore::open(":memory:").expect("the accounts open"),
        false,
    )
    .expect("the stack's state opens");
    let open = |stack: &mut StackState, address: &str| {
        stack.core_command(CoreCommand::OpenLink(Password::from(address.to_owned())));
    };

    let code = be_block_keys::InviteCode::generate();
    let at = "https://example.com";

    open(&mut stack, &invite_link::link(at, &code));
    assert!(stack.joining.is_some(), "an invitation's opens at once");

    open(&mut stack, &invite_link::contact_link(at, &code));
    open(&mut stack, &invite_link::share_link(at, &code));
    assert!(
        !stack.contacts.open && !stack.share_links.open,
        "a contact's and a share's wait for the organization open"
    );
    assert!(
        !stack.open_address("https://example.com/#files"),
        "an address that names no link opens nothing"
    );
}
