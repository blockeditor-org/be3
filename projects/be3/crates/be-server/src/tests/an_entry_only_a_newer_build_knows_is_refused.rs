use super::a_graph_change_reaches_only_the_members_who_may_see_it::join;
use super::*;
use be_block_graph::Access;
use be_block_keys::{AccessEntry, AsWritten, Below, Entry, LogId, Outline, Record};

/// An entry of a newer build's, holding a record this server does not know or a field it must
/// understand, is not appended: no older device would read the log past it, and the server
/// cannot tell what it gives. Neither as a grant nor as a new phrase's retirement.
#[tokio::test]
async fn an_entry_only_a_newer_build_knows_is_refused() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    let organization = owner.organization("newer").await;
    let block = owner.create_block(BlockParent::Root).await;
    let (_viewer, account) =
        join(&harness, &mut owner, organization, "viewer@example.com", 1).await;
    let signed = owner
        .signed_grant(block, account, Access::View)
        .await
        .unwrap();
    let me = owner.id();
    for newer in [with_unknown_record, with_critical_field] {
        let grant = owner
            .send_grant(block, account, Access::View, Some(newer(signed.clone())))
            .await;
        assert!(refused(&grant, "the record does not read"), "{grant:?}");
        let phrase = owner.new_phrase_retiring(me, newer).await.map(|_| ());
        assert!(
            refused(&phrase, "the retirement does not read"),
            "{phrase:?}"
        );
    }
    owner
        .send_grant(block, account, Access::View, Some(signed))
        .await
        .unwrap();

    harness.stop().await;
}

fn refused(answer: &Result<(), Error>, why: &str) -> bool {
    matches!(answer, Err(error) if error.message == why)
}

/// `entry` with its record of a kind past those `Record` has.
fn with_unknown_record(entry: Vec<u8>) -> Vec<u8> {
    let encoded = be_wasm_schema::encode(&Entry::decode(&entry).unwrap().record).unwrap();
    // Past the key and length of the record: its variant, whose key comes first.
    let known = &encoded[2..];
    let at = entry
        .windows(known.len())
        .position(|bytes| bytes == known)
        .unwrap();
    let mut newer = entry;
    newer[at] |= 0xf0;
    newer
}

/// `entry` with a field to be understood that `AccessEntry` does not have.
fn with_critical_field(entry: Vec<u8>) -> Vec<u8> {
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen, grows)]
    struct Newer {
        log: LogId,
        #[schema(with = Vec<u8>)]
        outline: AsWritten<Outline>,
        record: Record,
        below: Vec<Below>,
        signer: [u8; 16],
        #[schema(critical)]
        until: Option<u64>,
    }
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen, grows)]
    enum Statement {
        Access(Newer),
    }
    #[derive(be_wasm_schema::Schema)]
    #[schema(unfrozen)]
    struct Signed {
        bytes: Vec<u8>,
        signature: Vec<u8>,
    }
    let AccessEntry {
        log,
        outline,
        record,
        below,
        signer,
    } = AccessEntry::clone(&Entry::decode(&entry).unwrap());
    let bytes = be_wasm_schema::encode(&Statement::Access(Newer {
        log,
        outline,
        record,
        below,
        signer,
        until: Some(5),
    }))
    .unwrap();
    // It is refused before its signature is looked at.
    let signature = vec![0; 64];
    be_wasm_schema::encode(&Signed { bytes, signature }).unwrap()
}
