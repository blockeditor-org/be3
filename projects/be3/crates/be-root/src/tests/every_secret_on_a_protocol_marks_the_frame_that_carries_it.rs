use be_wasm_ops::{Carried, Secrecy, secrecy};
use be_wasm_root_api::host::__args::HostUnlockArgs;
use be_wasm_stack_api::{
    AgentCredentials, CoreCommand, CoreSecret, NewAccount, PairingApproval, SecretCommand,
    ServerAccount, stack::__args::StackAskCoreArgs,
};

use super::*;

/// Each call and answer of `be3:root` and `be3:stack` that carries a `Password`, and those beside
/// them that carry none.
#[test]
fn every_secret_on_a_protocol_marks_the_frame_that_carries_it() {
    let password = || Password::from("hunter2".to_owned());
    let marked = |carried: Carried| secrecy(&carried.alone()) == Secrecy::Held;

    assert!(marked(Carried::of(&HostUnlockArgs {
        password: password()
    })));
    // What `host.secret`, `host.task` and `host.opened-links` answer.
    assert!(marked(Carried::of(&Some(password()))));
    assert!(!marked(Carried::of(&None::<Password>)));
    assert!(marked(Carried::of(&vec![password()])));
    assert!(!marked(Carried::of(&Vec::<Password>::new())));

    let asked = |command| marked(Carried::of(&StackAskCoreArgs { command }));
    let account = |gateway| {
        CoreCommand::AddAccount(NewAccount::Server(ServerAccount {
            url: "https://example.com".to_owned(),
            gateway,
        }))
    };
    for command in [
        account(Some(password())),
        CoreCommand::OpenInvitation(password()),
        CoreCommand::OpenLink(password()),
        CoreCommand::OpenContactLink(password()),
        CoreCommand::OpenShareLink(password()),
        CoreCommand::ConfirmRecovery(password()),
        CoreCommand::UnlockWithPhrase(password()),
        CoreCommand::ApprovePairing(PairingApproval {
            id: 1,
            code: password(),
        }),
    ] {
        let said = format!("{command:?}");
        assert!(asked(command), "{said}");
    }
    assert!(!asked(account(None)));
    assert!(!asked(CoreCommand::ListMembers));

    let made = |secret: CoreSecret| marked(Carried::of(&Some(secret)));
    assert!(made(CoreSecret::Link(password())));
    assert!(made(CoreSecret::Phrase(password())));
    assert!(made(CoreSecret::Code(password())));
    assert!(made(CoreSecret::Agent(AgentCredentials {
        name: "Agent".to_owned(),
        bundle: password(),
        proxy_bundle: password(),
        proxy_header: password(),
    })));
    assert!(!marked(Carried::of(&SecretCommand::ContactLink)));
}
