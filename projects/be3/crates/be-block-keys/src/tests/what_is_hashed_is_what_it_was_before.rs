use sha2::Digest;

use super::*;

fn hashed(parts: &[&[u8]]) -> [u8; 32] {
    Sha256::digest(parts.concat()).into()
}

/// An access log's entries name each other by their hashes, a signed log's reader compares its
/// tree's root with others', and an agent's account is one: worked out again here, or by another
/// SHA-256.
#[test]
fn what_is_hashed_is_what_it_was_before() {
    let entry = Entry::root(
        &RecoverySecret::from_bytes([3; 32]),
        [1; 16],
        log_of([2; 16]),
    );
    let digest = hashed(&[b"be3.access.digest.v1", &entry.encode()]);
    assert_eq!(entry.digest(), digest);
    let reduced = be_wasm_schema::encode(&entry.reduced()).unwrap();
    assert_eq!(entry.reduced().digest, digest);
    assert_eq!(entry.hash(), hashed(&[b"be3.access.hash.v1", &reduced]));

    let identity = PublicIdentity {
        public: RecoveryPublic([2; 32]),
        signing: SigningPublic([3; 32]),
    };
    assert_eq!(
        hex::encode(agent_account([5; 16], &identity)),
        "41fd450c00bfd7e4ba97b6141ea7910c"
    );

    let mut tree = merkle::Tree::default();
    assert_eq!(
        hex::encode(tree.root()),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    for leaf in [b"a", b"b", b"c"] {
        tree.push(merkle::leaf_hash(leaf));
    }
    assert_eq!(
        hex::encode(tree.root()),
        "36642e73c2540ab121e3a6bf9545b0a24982cd830eb13d3cd19de3ce6c021ec1"
    );
}
