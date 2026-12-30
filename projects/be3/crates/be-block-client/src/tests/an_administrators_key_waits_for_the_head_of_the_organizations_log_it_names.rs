use be_block_keys::{Administrator, Checked, LogId};

use super::*;

/// An administrator's word stands for a key whoever the block's log grants, sealed by a contact or
/// to the escrow. The server withholds the demotion of one, who names it as the head their key was
/// made under, so that the key would count as made after it once it is served: not trusted until
/// the organization's log reaches the head it names, and then only from one who administered it as
/// of that head.
#[test]
fn an_administrators_key_waits_for_the_head_of_the_organizations_log_it_names() {
    let organization = LogId::Organization(Uuid::from_u128(7).into_bytes());
    let case = JudgedKey::new();
    let deputy = RecoveryPhrase::generate().secret();
    let root = Entry::root(&case.owner, OWNER.into_bytes(), organization);
    let check = |steps: &[Step]| -> Checked {
        be_block_keys::check_log(organization, root.hash(), steps, &|_| None).unwrap()
    };
    let with = |steps: &[Step], account: Uuid, identity, administrator| {
        let record = Record::Administrator(Administrator {
            account: account.into_bytes(),
            identity,
            administrator,
        });
        let next = check(steps).next(&case.owner, OWNER.into_bytes(), organization, record);
        [steps.to_vec(), vec![next.unwrap().into()]].concat()
    };
    let promoted = with(&[root.clone().into()], OTHER, deputy.identity(), true);
    let demoted = with(&promoted, OTHER, deputy.identity(), false);
    // Signed in again as a member, their keys are still named.
    let invitation = be_block_keys::InviteCode::generate();
    let id = Uuid::from_u128(7).into_bytes();
    let member = {
        let record = Record::Invitation(be_block_keys::Invitation {
            key: invitation.invitation_key(id),
            open: true,
        });
        let next = check(&demoted).next(&case.owner, OWNER.into_bytes(), organization, record);
        let opened = next.unwrap();
        let entry = Entry::accepted(&invitation, id, opened.hash(), OTHER.into_bytes(), &deputy);
        [demoted.clone(), vec![opened.into(), entry.into()]].concat()
    };
    let restored = with(&demoted, OTHER, deputy.identity(), true);
    let another = RecoveryPhrase::generate().secret().identity();
    let grown = with(&promoted, Uuid::from_u128(8), another, true);

    for escrowed in [false, true] {
        let sealed = |log: &[Step], head: Option<EntryHash>| {
            let device = case.device();
            device.set_organization(Some(&check(log)));
            let under = match escrowed {
                true => {
                    let (escrow, _) = device.mint_escrow(root.hash()).unwrap();
                    let to = Party {
                        account: escrow.id.into_bytes(),
                        public: RecoveryPublic(escrow.public),
                    };
                    (WrappedBy::Key(escrow.id), to)
                }
                false => {
                    device.set_contacts([(OTHER, deputy.public())]);
                    let to = Party {
                        account: VICTIM.into_bytes(),
                        public: case.victim.public(),
                    };
                    (WrappedBy::Account(VICTIM), to)
                }
            };
            case.read(&device, &case.log);
            let heads = Heads {
                block: Some(case.head()),
                organization: head,
            };
            device.absorb(case.wrapped((OTHER, &deputy), under, 7, heads));
            device
        };
        let read = |device: &crate::KeyBook, log: &[Step]| {
            assert!(device.organization_behind(), "its log is to be read again");
            device.set_organization(Some(&check(log)));
            device.absorb(KeySet::default());
        };
        let head = |log: &[Step]| log.last().map(Step::hash);
        let at = format!("to the escrow {escrowed}");

        let device = sealed(&promoted, head(&promoted));
        assert!(device.trusted(KEY), "an administrator's: {at}");
        assert!(!device.organization_behind());

        let device = sealed(&promoted, head(&demoted));
        assert!(!device.trusted(KEY), "the demotion is withheld: {at}");
        read(&device, &demoted);
        assert!(!device.trusted(KEY), "its maker was demoted: {at}");

        let device = sealed(&restored, head(&demoted));
        assert!(!device.trusted(KEY), "demoted as of its head: {at}");

        let device = sealed(&member, head(&promoted));
        assert!(device.trusted(KEY), "administered as of its head: {at}");
        let organization = Uuid::from_u128(7);
        device.note_log(organization, &check(&member), &member, device.marks());
        assert!(device.outdated(KEY, BLOCK), "a demotion since: {at}");

        let device = sealed(&promoted, head(&grown));
        assert!(!device.trusted(KEY), "its head is not read yet: {at}");
        read(&device, &grown);
        assert!(device.trusted(KEY), "its head is read: {at}");
    }
}
