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

    open(&mut stack, "https://example.com/#invite/not-a-code");
    assert!(
        stack.organization_error.is_some(),
        "an invitation's opens at once, saying why this one is no invitation"
    );

    open(&mut stack, "https://example.com/#contact/waits");
    open(&mut stack, "https://example.com/#share/waits");
    assert!(
        !stack.contacts.open && !stack.share_links.open,
        "a contact's and a share's wait for the organization open"
    );
    assert!(
        !stack.open_address("https://example.com/#files"),
        "an address that names no link opens nothing"
    );
}
