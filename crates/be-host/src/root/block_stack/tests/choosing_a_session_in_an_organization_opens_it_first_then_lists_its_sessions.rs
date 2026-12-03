use be_wasm_root_api::CoreCommand;

use super::*;

/// The root's Sessions on an organization asks the block stack to open it (`ask-core`) and the
/// host to list its sessions (`ask-host`): the host does the stack's command first, so opening
/// the organization, which lets go of a session being chosen, does not undo the choosing.
#[test]
fn choosing_a_session_in_an_organization_opens_it_first_then_lists_its_sessions() {
    let mut served = Served::new(true);
    let looms = be_block_protocol::Organization {
        id: Uuid::new_v4(),
        name: "Looms".to_owned(),
        kind: be_block_protocol::OrganizationKind::Company,
        role: be_block_protocol::OrganizationRole::Editor,
        escrows: Vec::new(),
    };
    served.core.stack.organizations = vec![looms.clone()];

    served.stack.serve(
        &mut served.core,
        &served.context,
        vec![
            CoreCommand::OpenOrganization(looms.id.into_bytes()),
            CoreCommand::ChooseSession,
        ],
        Vec::new(),
        Vec::new(),
        |_, _| true,
    );

    assert_eq!(
        served.core.stack.organization.as_ref().map(|open| open.id),
        Some(looms.id),
        "the organization is open"
    );
    assert!(
        served.core.stack.choosing_session,
        "and its sessions are listed to choose from"
    );
}
