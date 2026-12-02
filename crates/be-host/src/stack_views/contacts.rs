//! The person's contacts as the host shows them: its own dialog (`ContactsView`) and a root
//! guest's `core-view` (`ContactsArea`), from the block stack's state of them (`Contacts`).

use be_block_keys::ContactCard;

use crate::ui::{ContactRow, ContactsView};
use be_host_core::contacts::Contacts;

/// The host's own contacts dialog, while it is open.
pub(crate) fn view(contacts: &Contacts) -> Option<ContactsView> {
    if !contacts.open {
        return None;
    }
    let listed = be_host_stack::contacts();
    let removing = contacts.removing.and_then(|account| {
        listed
            .iter()
            .find(|contact| contact.account == account)
            .map(|contact| {
                format!(
                    "Remove {}? Whatever you and they have shared with each other is \
                     unshared.",
                    named(&contact.display_name, &contact.email)
                )
            })
    });
    Some(ContactsView {
        contacts: listed
            .into_iter()
            .map(|contact| ContactRow {
                account: contact.account,
                name: contact.display_name,
                email: contact.email,
                verified: contact.public.is_some(),
                mismatch: contact.mismatch,
            })
            .collect(),
        link: contacts.link.clone(),
        offer: contacts
            .offered
            .as_ref()
            .map(|offered| format!("Connect with {}?", described(&offered.card))),
        connected: contacts
            .connected
            .as_ref()
            .map(|card| format!("You and {} are now contacts.", described(card))),
        removing,
        busy: contacts.busy,
        error: contacts.error.clone(),
    })
}

#[cfg(not(target_os = "android"))]
/// The person's contacts and the link opened as a root shows them, whether or not the
/// host's own dialog is open.
pub(crate) fn root_area(contacts: &Contacts) -> be_wasm_root_api::ContactsArea {
    let card = |card: &ContactCard| be_wasm_root_api::ContactCard {
        name: named(&card.display_name, &card.email),
        email: card.email.clone(),
    };
    be_wasm_root_api::ContactsArea {
        contacts: be_host_stack::contacts()
            .into_iter()
            .map(|contact| be_wasm_root_api::ContactRow {
                account: contact.account.into_bytes(),
                name: named(&contact.display_name, &contact.email),
                email: contact.email,
                verified: contact.public.is_some(),
                mismatch: contact.mismatch.map(|mismatch| match mismatch {
                    be_block_client::contacts::Mismatch::Older => {
                        be_wasm_root_api::ContactMismatch::Older
                    }
                    be_block_client::contacts::Mismatch::Unreadable => {
                        be_wasm_root_api::ContactMismatch::Unreadable
                    }
                }),
            })
            .collect(),
        offered: contacts.offered.as_ref().map(|offered| card(&offered.card)),
        connected: contacts.connected.as_ref().map(card),
        busy: contacts.busy,
        error: contacts.error.clone(),
    }
}

fn named(name: &str, email: &str) -> String {
    match name.trim().is_empty() {
        true => email.to_owned(),
        false => name.to_owned(),
    }
}

fn described(card: &ContactCard) -> String {
    if card.email.is_empty() {
        return card.display_name.clone();
    }
    format!(
        "{} ({})",
        named(&card.display_name, &card.email),
        card.email
    )
}
