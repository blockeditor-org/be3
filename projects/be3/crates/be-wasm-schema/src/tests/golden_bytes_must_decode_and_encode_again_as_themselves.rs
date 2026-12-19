use super::*;
use crate::frozen::{Record, verdict};

fn asked(message: &str) -> String {
    message.split_once("\n\n").expect("a record").1.to_owned()
}

#[test]
fn golden_bytes_must_decode_and_encode_again_as_themselves() {
    let record = asked(&verdict::<PersonV1>(None).unwrap_err());
    let mut parsed = Record::parse(&record).unwrap();
    // Bytes this build cannot read.
    parsed.older.push(vec![0xff]);
    let message = verdict::<PersonV1>(Some(&parsed.to_text())).unwrap_err();
    assert!(
        message.contains("golden bytes ff no longer decode"),
        "{message}"
    );
    // Bytes it reads but writes otherwise: its encoding changed.
    parsed.older.clear();
    let mut fields = Vec::new();
    // age (2) before name (1), which this build writes the other way round.
    fields.extend_from_slice(&[0x83, 0x01]);
    fields.extend_from_slice(&36u32.to_le_bytes());
    fields.extend_from_slice(&[0x47, 3, 0, 0, 0]);
    fields.extend_from_slice(b"Ada");
    parsed.golden.push(fields);
    let message = verdict::<PersonV1>(Some(&parsed.to_text())).unwrap_err();
    assert!(message.contains("its encoding changed"), "{message}");
}
