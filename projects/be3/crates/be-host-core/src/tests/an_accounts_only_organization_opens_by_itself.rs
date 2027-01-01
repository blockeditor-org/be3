use super::a_sign_in_to_another_server_adds_its_account_while_one_waits_to_be_signed_in_to_again::signed_in;
use super::*;
use crate::core_view::CoreWait;
use crate::{Organization, OrganizationResult};
use be_block_protocol::{OrganizationKind, OrganizationRole};
use be_host_stack::keys::KeyEvent;

fn organization(name: &str, kind: OrganizationKind) -> Organization {
    Organization {
        id: Uuid::now_v7(),
        name: name.to_owned(),
        kind,
        role: OrganizationRole::Editor,
        escrows: Vec::new(),
    }
}

/// The server answers `stack` with `organizations` and keys that `identity` opens: the name of the
/// one open then.
fn listed(
    stack: &mut StackState,
    organizations: &[Organization],
    identity: [u8; 32],
) -> Option<String> {
    let keys = be_host_stack::accounts::Keys {
        account: stack.account.id,
        recovery: Some(be_block_keys::RecoverySecret::from_bytes(identity).public()),
        sealed: Vec::new(),
        logs: Vec::new(),
    };
    let asked = (stack.server_url.clone(), stack.account.id);
    let loaded = OrganizationResult::Loaded(organizations.to_vec(), keys, asked);
    stack.organization_answered(Ok(loaded));
    stack.organization.as_ref().map(|open| open.name.clone())
}

/// An account that opens on no organization of its last run opens its only one by itself, and one
/// just given its recovery phrase its own among several, with nothing to choose shown meanwhile.
/// Several, and the person's own asking to choose, leave it to them.
#[test]
fn an_accounts_only_organization_opens_by_itself() {
    let own = organization("Personal", OrganizationKind::Personal);
    let company = organization("Acme", OrganizationKind::Company);
    let both = [company, own.clone()];
    let identity = [7; 32];
    let opened = || {
        let (mut stack, account) = signed_in("https://one.test");
        stack.identity = Some(identity);
        (stack, account)
    };

    let (mut stack, _) = opened();
    assert_eq!(stack.waits_for(), Some(CoreWait::Arriving));
    let only = std::slice::from_ref(&own);
    assert_eq!(
        listed(&mut stack, only, identity).as_deref(),
        Some("Personal")
    );

    let (mut stack, _) = opened();
    assert_eq!(listed(&mut stack, &both, identity), None);
    assert_eq!(stack.waits_for(), Some(CoreWait::Organization));

    let (mut stack, _) = opened();
    stack.key_event(Some(KeyEvent::RecoverySaved(identity)));
    assert_eq!(stack.waits_for(), Some(CoreWait::Arriving));
    assert_eq!(
        listed(&mut stack, &both, identity).as_deref(),
        Some("Personal")
    );

    let (mut stack, account) = opened();
    stack.choose_organization_of(account);
    stack.identity = Some(identity);
    assert_eq!(listed(&mut stack, only, identity), None);
    assert_eq!(stack.waits_for(), Some(CoreWait::Organization));
}
