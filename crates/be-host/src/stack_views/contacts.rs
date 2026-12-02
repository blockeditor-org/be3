//! The person's contacts as be-host's own dialog shows them (`ContactsView`), from the block
//! stack's state of them (`Contacts`, which also words a root guest's `ContactsArea`).

use be_block_keys::ContactCard;

use crate::ui::{ContactRow, ContactsView};
use be_host_core::contacts::{Contacts, named};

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
