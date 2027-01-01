use be_lib_parts::WrittenContent;
use be_sdk_api::{
    BlockAgent, HoldsSecrets, LinkAdmits, ReplicaFrame, SecretText, ShareLink, WifiRequest,
    WifiSecurity,
};
use be_wasm_ops::{Carried, Secrecy, secrecy};
use be_wasm_root_api::host::__args::HostUnlockArgs;
use be_wasm_stack_api::{
    AgentCredentials, CoreCommand, CoreSecret, Does, NewAccount, PairingApproval, SecretCommand,
    ServerAccount, Task, stack::__args::StackAskCoreArgs,
};
use uuid::Uuid;

use super::*;

/// Each call and answer of `be3:root`, `be3:stack` and `be3:app` that carries a secret, and those
/// beside them that carry none.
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
        CoreCommand::Do(Task {
            server: "https://example.com".to_owned(),
            gateway: None,
            token: password(),
            account: Uuid::nil(),
            organization: Uuid::nil(),
            identity: password(),
            block: Uuid::nil(),
            block_type: Uuid::nil(),
            does: Does::Host,
        }),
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

    // Content a kind says may hold one, whatever is in it, as it is handed on, written or stored.
    let frame = |secrets| {
        marked(Carried::of(&ReplicaFrame {
            bytes: Vec::new().into(),
            secrets: HoldsSecrets(secrets),
        }))
    };
    assert!(frame(true) && !frame(false));
    let written = |secrets| {
        marked(Carried::of(&WrittenContent {
            secrets: HoldsSecrets(secrets),
            ..WrittenContent::whole(b"key".to_vec())
        }))
    };
    assert!(written(true) && !written(false));

    let text = || SecretText::from("hunter2".to_owned());
    let link = |url| ShareLink {
        id: String::new(),
        access: be_sdk_api::AccessLevel::View,
        admits: LinkAdmits::One,
        url,
        maker: Uuid::nil(),
        maker_name: String::new(),
        opened_by: None,
    };
    // What `make-share-link`, `make-contact-link` and `rotate-agent-token` answer, and
    // `list-share-links`.
    assert!(marked(Carried::of(&Ok::<_, String>(text()))));
    assert!(marked(Carried::of(&vec![
        link(SecretText::default()),
        link(text())
    ])));
    assert!(!marked(Carried::of(&vec![link(SecretText::default())])));
    assert!(marked(Carried::of(&BlockAgent {
        agent: Uuid::nil(),
        credentials: text(),
    })));
    let connect = |password| WifiRequest::Connect {
        ssid: "Home".to_owned(),
        password,
    };
    assert!(marked(Carried::of(&connect(Some(text())))));
    assert!(!marked(Carried::of(&connect(None))));
    assert!(marked(Carried::of(&WifiRequest::JoinHidden {
        ssid: "Home".to_owned(),
        security: WifiSecurity::Password,
        password: Some(text()),
    })));
}
