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
    let first = served.core(&be_wasm_stack_api::CoreView::default());
    assert!(
        first.accounts.is_empty(),
        "the device keeps no account yet, got {first:?}"
    );
    assert_eq!(first.signing_in, None);

    let asked = stack::ask_core(
        &mut served.connection,
        CoreCommand::AddAccount(NewAccount::Local),
    );
    served.answer(asked);
    let added = served.core(&first);
    let [local] = added.accounts.as_slice() else {
        panic!("one account is kept, got {added:?}");
    };
    assert_eq!(local.name, "Local account");
    assert_eq!(local.server, None, "a local account has no server");
    assert!(local.current, "the account added is the one open");
    assert!(added.generation > first.generation);

    let asked = stack::ask_core(
        &mut served.connection,
        CoreCommand::AddAccount(NewAccount::Server(ServerAccount {
            url: " ".to_owned(),
            gateway: None,
        })),
    );
    served.answer(asked);
    let refused = served.core(&added);
    assert_eq!(
        refused
            .sign_in_failed
            .as_ref()
            .map(|failed| failed.error.why.as_str()),
        Some("Enter the server’s address.")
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
    while failed.sign_in_failed == refused.sign_in_failed || failed.signing_in.is_some() {
        failed = served.core(&failed);
    }
    assert!(
        failed.sign_in_failed.is_some(),
        "the failed sign-in says why, got {failed:?}"
    );
    assert_eq!(failed.accounts.len(), 1, "and keeps no account");
    drop(served);

    let mut again = Served::new(directory.clone());
    let kept = again.core(&be_wasm_stack_api::CoreView::default());
    assert_eq!(
        kept.accounts
            .iter()
            .map(|account| account.name.as_str())
            .collect::<Vec<_>>(),
        ["Local account"],
        "the account is kept on the device"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
