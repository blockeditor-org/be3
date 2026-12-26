use super::*;

/// Worked out by another HKDF, so that a new version of ours cannot change what earlier ones
/// sealed.
#[test]
fn a_derived_nonce_is_what_it_was_before() {
    assert_eq!(
        hex::encode(aead::derived_nonce(&[7; 32], b"binding", b"plain").as_slice()),
        "459a95088e295d0cd29140dd3fbc91844be766cd9675b105"
    );
}
