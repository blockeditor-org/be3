//! The organization's invitations as the host shows them: its Invite member dialog and invite
//! list (`InviteView`, `InvitationsView`) and a root guest's `core-view` (`InvitationsArea`),
//! from the block stack's state of them (`Invitations`).

use be_block_protocol::InvitationState;
use be_host_stack::Invite;

use crate::ui::{InvitationRow, InvitationsView, InviteView};
use be_host_core::invitations::Invitations;

/// The Invite member dialog, while it is open.
pub(crate) fn invite_view(invitations: &Invitations, organization: String) -> Option<InviteView> {
    invitations.inviting.then(|| InviteView {
        organization,
        busy: invitations.busy && invitations.made.is_none(),
        error: invitations.error.clone(),
        link: invitations.made.clone(),
    })
}

/// The invite list, while it is open.
pub(crate) fn view(invitations: &Invitations) -> Option<InvitationsView> {
    invitations.listing.then(|| InvitationsView {
        rows: invitations.rows.iter().map(row).collect(),
        busy: invitations.busy,
        error: invitations.error.clone().filter(|_| !invitations.inviting),
    })
}

fn row(invite: &Invite) -> InvitationRow {
    let open = matches!(
        invite.state,
        InvitationState::Waiting | InvitationState::Opened
    );
    let (state, detail) = match invite.state {
        InvitationState::Waiting => (
            "Waiting".to_owned(),
            format!("Not opened yet · expires {}", date(invite.expires)),
        ),
        InvitationState::Opened => (
            "Opened".to_owned(),
            format!(
                "Opened {} · expires {}",
                date(invite.opened),
                date(invite.expires)
            ),
        ),
        InvitationState::Accepted => (
            "Accepted".to_owned(),
            format!("By {} on {}", invite.accepter, date(invite.ended)),
        ),
        InvitationState::Expired => ("Expired".to_owned(), format!("On {}", date(invite.expires))),
        InvitationState::Revoked => ("Revoked".to_owned(), format!("On {}", date(invite.ended))),
    };
    InvitationRow {
        id: invite.id,
        title: format!(
            "{state} · made by {} on {}",
            invite.inviter,
            date(invite.created)
        ),
        detail,
        link: invite.link.clone().filter(|_| open),
        revocable: open,
        renewable: invite.state == InvitationState::Expired,
    }
}

#[cfg(not(target_os = "android"))]
/// The organization's invitations as a root shows them: listed once `show` asked and the
/// server answered.
pub(crate) fn root_area(invitations: &Invitations) -> be_wasm_root_api::InvitationsArea {
    use be_wasm_root_api::InvitationState as State;
    let at = |milliseconds: i64| (milliseconds != 0).then_some(milliseconds);
    be_wasm_root_api::InvitationsArea {
        listed: invitations.listing && !invitations.busy,
        rows: invitations
            .rows
            .iter()
            .map(|invite| be_wasm_root_api::InvitationRow {
                id: invite.id.into_bytes(),
                state: match invite.state {
                    InvitationState::Waiting => State::Waiting,
                    InvitationState::Opened => State::Opened,
                    InvitationState::Accepted => State::Accepted,
                    InvitationState::Expired => State::Expired,
                    InvitationState::Revoked => State::Revoked,
                },
                inviter: invite.inviter.clone(),
                accepter: (!invite.accepter.is_empty()).then(|| invite.accepter.clone()),
                created: invite.created,
                opened: at(invite.opened),
                expires: invite.expires,
                ended: at(invite.ended),
                has_link: be_host_core::invitations::open_link(invite).is_some(),
            })
            .collect(),
        busy: invitations.busy,
        error: invitations.error.clone().filter(|_| !invitations.inviting),
    }
}

/// A day in UTC, from milliseconds since the epoch, as `2026-11-15`.
fn date(milliseconds: i64) -> String {
    let days = milliseconds.div_euclid(86_400_000);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year}-{month:02}-{day:02}")
}
