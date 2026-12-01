use be_wasm_stack_api::{CoreCommand, NewAccount, ServerAccount, embed::exports::stack};

use super::*;

/// The stack's instance shows the accounts the device keeps (`core`) and adds one when asked
/// (`ask-core`): a local one at once, kept in the directory granted, where the next instance
/// finds it; a server's address it needs, which it says when one is missing.
#[test]
fn the_stacks_instance_lists_the_accounts_the_device_keeps_and_adds_one() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-accounts-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");

    let mut served = Served::new(directory.clone());
    let core = stack::core(&mut served.connection, 0);
    let first = served.answer(core);
    assert!(first.accounts.is_empty(), "the device keeps no account yet, got {first:?}");
    assert_eq!(first.signing_in, None);

    let asked = stack::ask_core(
        &mut served.connection,
        CoreCommand::AddAccount(NewAccount::Local("Ada".to_owned())),
    );
    served.answer(asked);
    let core = stack::core(&mut served.connection, first.generation);
    let added = served.answer(core);
    let [ada] = added.accounts.as_slice() else {
        panic!("one account is kept, got {added:?}");
    };
    assert_eq!(ada.name, "Ada");
    assert_eq!(ada.server, None, "a local account has no server");
    assert!(!ada.current, "adding an account opens none");
    assert!(added.generation > first.generation);

    let asked = stack::ask_core(
        &mut served.connection,
        CoreCommand::AddAccount(NewAccount::Server(ServerAccount {
            url: " ".to_owned(),
            gateway: None,
        })),
    );
    served.answer(asked);
    let core = stack::core(&mut served.connection, added.generation);
    let refused = served.answer(core);
    assert_eq!(
        refused.account_error.as_deref(),
        Some("a server address is required")
    );
    assert_eq!(refused.signing_in, None, "nothing is being signed in to");
    drop(served);

    let mut again = Served::new(directory);
    let core = stack::core(&mut again.connection, 0);
    let kept = again.answer(core);
    assert_eq!(
        kept.accounts.iter().map(|account| account.name.as_str()).collect::<Vec<_>>(),
        ["Ada"],
        "the account is kept on the device"
    );
}
