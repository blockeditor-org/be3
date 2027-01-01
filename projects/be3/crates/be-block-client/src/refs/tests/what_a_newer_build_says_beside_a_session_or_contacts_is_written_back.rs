use be_block_protocol::{OrganizationKind, OrganizationRole};
use be_wasm_schema::{Key, Unknown, Value};

use super::*;

/// The session and the contacts are one row each for the whole account, so an older build has to
/// read them whatever a newer one put in them, and writes that back as they change.
#[test]
fn what_a_newer_build_says_beside_a_session_or_contacts_is_written_back() {
    let db = RefsDb::memory();
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let session = |server_offset, rest| Session {
        role: OrganizationRole::Editor,
        kind: OrganizationKind::Personal,
        escrows: Vec::new(),
        pinned: crate::contacts::Pinned::default(),
        server: None,
        server_offset,
        database: None,
        rest,
    };
    let contact = crate::contacts::OwnContact {
        card: be_block_keys::ContactCard {
            account: [1; 16],
            public: be_block_keys::RecoveryPublic([2; 32]),
            signing: be_block_keys::SigningPublic([3; 32]),
            display_name: "Ada".into(),
            email: "ada@example.com".into(),
            rest: Unknown::default(),
        },
        verified: 4,
        through: 5,
        holds: None,
        rest: Unknown::default(),
    };
    let mut newer = Unknown::default();
    newer.keep(Key::new(99), Value::Fixed32(7)).unwrap();
    let kept = kept_rows::KeptContacts {
        contacts: Vec::new(),
        former: Vec::new(),
        rest: newer.clone(),
    };
    let rows = vec![
        row!(Table::Session, &(), &session(None, newer.clone())),
        row!(Table::Contacts, &(), &kept),
    ];
    db.backend.write(&scope, rows).unwrap();

    let refs = db.scope(scope.clone()).unwrap();
    refs.set_session(session(Some(3), Unknown::default()))
        .unwrap();
    refs.set_contacts(vec![(Uuid::new_v4(), contact)]).unwrap();

    let again = db.scope(scope).unwrap();
    assert_eq!(again.session(), Some(session(Some(3), newer.clone())));
    assert_eq!(again.contacts().len(), 1);
    assert_eq!(again.state.lock().unwrap().contacts.rest, newer);
}
