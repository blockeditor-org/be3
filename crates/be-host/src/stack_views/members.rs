//! The organization's members as be-host's own dialog shows them (`MembersView`), from the
//! block stack's state of them (`Members`, which also words a root guest's `MembersArea`).

use be_block_protocol::OrganizationRole;
use uuid::Uuid;

use crate::ui::{MemberRow, MembersView};
use be_host_core::members::{Members, named};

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
