use super::*;

/// Every seal names its scheme in its first byte, which it binds: one of another scheme does not
/// open as this one's.
#[test]
fn a_seal_of_another_scheme_does_not_open() {
    let ada = RecoveryPhrase::generate().secret();
    let party = Party {
        account: [1; 16],
        public: ada.public(),
    };
    let to = ada.seal_for([1; 16], &party, b"key", b"plain").unwrap();
    let opened = |sealed: &[u8]| ada.open_from(&party, [1; 16], b"key", sealed);
    assert_eq!(opened(&to).unwrap(), b"plain");
    let own = ada.seal_own(Own::Contact, b"plain");
    assert_eq!(ada.open_own(Own::Contact, &own).unwrap(), b"plain");
    assert_eq!((to[0], own[0]), (SCHEME, SCHEME));
    let of_another = |sealed: &[u8]| [&[SCHEME + 1], &sealed[1..]].concat();
    assert!(opened(&of_another(&to)).is_err());
    assert!(ada.open_own(Own::Contact, &of_another(&own)).is_err());
    assert!(opened(&[]).is_err());
}
