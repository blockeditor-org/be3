use be_block_store::{Ledger, Noted};

use super::*;

/// An `UnnamedKey` with a field added since.
#[derive(be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct LaterUnnamedKey {
    object: Hash,
    store: Vec<u8>,
    part: u64,
}

#[test]
fn an_unnamed_objects_row_goes_if_damaged_and_stays_if_newer() {
    let db = RefsDb::memory();
    let ledger = DeviceLedger {
        backend: Arc::clone(&db.backend),
        store: b"store".to_vec(),
    };
    let [ours, newer, damaged] = [b"ours".as_slice(), b"newer", b"damaged"].map(Hash::of);
    let noted = Noted {
        block: Uuid::new_v4(),
        owner: Hash::of(b"owner"),
    };
    assert_eq!(ledger.note(ours, noted).unwrap(), None);

    let later = LaterUnnamedKey {
        object: newer,
        store: ledger.store.clone(),
        part: 1,
    };
    let valued = |object, value| Row {
        value: Some(value),
        ..row!(Table::Unnamed, &ledger.key(&object), &noted)
    };
    let stay = vec![
        Row {
            key: row_key(&later),
            ..row!(Table::Unnamed, &ledger.key(&newer), &noted)
        },
        valued(newer, vec![0xff]),
    ];
    let mut cut_key = row!(Table::Unnamed, &ledger.key(&damaged), &noted);
    cut_key.key.pop();
    let mut cut_value = encode(&noted);
    cut_value.pop();
    let go = vec![cut_key, valued(damaged, cut_value)];
    let written = [stay.clone(), go].concat();
    db.backend.write(&RefsDb::DEVICE, written).unwrap();

    assert_eq!(ledger.noted().unwrap(), vec![(ours, noted)]);
    let kept = db.backend.load(&RefsDb::DEVICE).unwrap();
    assert_eq!(kept.len(), 3, "{kept:?}");
    assert!(stay.iter().all(|row| kept.contains(row)), "{kept:?}");

    // Noted here too, it stays the newer build's.
    assert_eq!(ledger.note(newer, noted).unwrap(), Some(noted));
    assert_eq!(db.backend.load(&RefsDb::DEVICE).unwrap(), kept);
}
