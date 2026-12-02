//! The organization's members as the host shows them: its own dialog (`MembersView`) and a root
//! guest's `core-view` (`MembersArea`), from the block stack's state of them (`Members`).

use be_block_protocol::{Member, OrganizationRole};
use uuid::Uuid;

use crate::ui::{MemberRow, MembersView};
use be_host_core::members::Members;

/// The host's own members dialog, while it is open.
pub(crate) fn view(members: &Members, me: Uuid) -> Option<MembersView> {
    if !members.open {
        return None;
    }
    let removing = members.removing.and_then(|account| {
        members
            .members
            .iter()
            .find(|member| member.account == account)
            .map(|member| {
                format!(
                    "Remove {} from this organization? They lose everything shared with \
                     them here, and what they could open is given new keys.",
                    named(member)
                )
            })
    });
    Some(MembersView {
        members: members
            .members
            .iter()
            .map(|member| MemberRow {
                account: member.account,
                name: named(member),
                detail: match (member.created_by.is_some(), member.role) {
                    (true, _) => format!("{}, agent", member.email),
                    (false, role) if member.email.is_empty() => role.label().to_owned(),
                    (false, role) => format!("{}, {}", member.email, role.label()),
                },
                administrator: member.role == OrganizationRole::Administrator,
                me: member.account == me,
                agent: member.created_by.is_some(),
                // An agent waits unsigned until its maker's next `tend` signs it in.
                unsigned: member.created_by.is_none() && members.unsigned.contains(&member.account),
            })
            .collect(),
        removing,
        busy: members.busy,
        error: members.error.clone(),
    })
}

#[cfg(not(target_os = "android"))]
/// The organization's members as a root shows them, `me` the person's own account:
/// listed once `show` asked and the server answered.
pub(crate) fn root_area(members: &Members, me: Uuid) -> be_wasm_root_api::MembersArea {
    be_wasm_root_api::MembersArea {
        listed: members.open && !members.busy,
        members: members
            .members
            .iter()
            .map(|member| be_wasm_root_api::MemberRow {
                account: member.account.into_bytes(),
                name: named(member),
                email: member.email.clone(),
                role: match member.role {
                    OrganizationRole::Administrator => be_wasm_root_api::MemberRole::Administrator,
                    OrganizationRole::Editor => be_wasm_root_api::MemberRole::Editor,
                    OrganizationRole::Guest => be_wasm_root_api::MemberRole::Guest,
                },
                me: member.account == me,
                agent: member.created_by.is_some(),
                // An agent waits unsigned until its maker's next `tend` signs it in.
                unsigned: member.created_by.is_none() && members.unsigned.contains(&member.account),
            })
            .collect(),
        busy: members.busy,
        error: members.error.clone(),
    }
}

fn named(member: &Member) -> String {
    match member.display_name.trim().is_empty() {
        true => member.email.clone(),
        false => member.display_name.clone(),
    }
}
