use be_wasm_stack_api::{CoreCommand, NewAccount, ServerAccount, stack::embed as stack};

use super::*;

/// The stack's instance shows the accounts the device keeps (`core`) and adds one when asked
/// (`ask-core`): a local one at once, opened as it is added and kept in the directory granted,
/// where the next instance finds it; a server's address it needs, which it says when one is
/// missing, and a sign-in that fails says why.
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
    assert!(
        first.accounts.is_empty(),
        "the device keeps no account yet, got {first:?}"
    );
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
    assert!(ada.current, "the account added is the one open");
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

    // A sign-in that fails says why: this instance was granted no network.
    let asked = stack::ask_core(
        &mut served.connection,
        CoreCommand::AddAccount(NewAccount::Server(ServerAccount {
            url: "https://example.invalid".to_owned(),
            gateway: None,
        })),
    );
    served.answer(asked);
    let mut failed = refused.clone();
    while failed.account_error == refused.account_error || failed.signing_in.is_some() {
        let core = stack::core(&mut served.connection, failed.generation);
        failed = served.answer(core);
    }
    assert!(
        failed.account_error.is_some(),
        "the failed sign-in says why, got {failed:?}"
    );
    assert_eq!(failed.accounts.len(), 1, "and keeps no account");
    drop(served);

    let mut again = Served::new(directory.clone());
    let core = stack::core(&mut again.connection, 0);
    let kept = again.answer(core);
    assert_eq!(
        kept.accounts
            .iter()
            .map(|account| account.name.as_str())
            .collect::<Vec<_>>(),
        ["Ada"],
        "the account is kept on the device"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
