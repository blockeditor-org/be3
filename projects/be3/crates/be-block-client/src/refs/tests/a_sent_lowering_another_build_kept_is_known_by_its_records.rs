use super::*;

/// A build that writes the server's operations another way still tells by the signed records
/// whether a lowering landed, but has no operation to send again.
#[test]
fn a_sent_lowering_another_build_kept_is_known_by_its_records() {
    let sent = SentLowering::of(&be_block_protocol::Op::AppendLog(
        be_block_protocol::LogRecord::Owner {
            block: Uuid::new_v4(),
            signed: vec![1, 2, 3],
        },
    ));
    assert_eq!(sent.records, [vec![1, 2, 3]]);
    let mut written = encode(&sent);
    assert_eq!(decode::<SentLowering>(&written).unwrap(), sent);

    let types = kept_ops::types_of::<be_block_protocol::Op>();
    let at = (0..written.len())
        .find(|at| written[*at..].starts_with(types.as_bytes()))
        .unwrap();
    written[at] ^= 1;
    let read: SentLowering = decode(&written).unwrap();
    assert_eq!(read, SentLowering { op: None, ..sent });
}
