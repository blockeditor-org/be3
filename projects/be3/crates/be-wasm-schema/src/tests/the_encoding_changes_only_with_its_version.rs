use super::*;

#[derive(Schema)]
#[schema(unfrozen)]
struct Pinned {
    number: u16,
    #[schema(critical)]
    text: String,
    numbers: Vec<u32>,
    names: Vec<String>,
    counts: BTreeMap<String, u8>,
    seen: BTreeSet<Vec<u8>>,
    shape: ShapeV2,
    maybe: Option<u8>,
    id: Uuid,
    block: Reference,
    nothing: u32,
}

const PINNED: &str = "\
    4202019701020000006869ca010900000004010000000200000089020e0000000702000000010000\
    006100000000c9022200000008020000000c00000047040000006c6f6e6781010109000000470100\
    00007a81010289031000000007020000000200000001010100000002c80316000000c80110000000\
    44000000000000f03f87010100000073810400c50400000000000000000000000000000001860500\
    000000000000000000000000000002";

/// Bytes of one value of each kind, pinned. A change that fails this changed the encoding of
/// values whose types did not change: raise `FORMAT` with it, and pin the new bytes. Only the
/// types' descriptors are compared to tell whether another build's bytes can be read, and each
/// says which `FORMAT` it is of.
#[test]
fn the_encoding_changes_only_with_its_version() {
    let value = Pinned {
        number: 0x0102,
        text: "hi".to_owned(),
        numbers: vec![1, 2],
        names: vec!["a".to_owned(), String::new()],
        counts: [("long".to_owned(), 1), ("z".to_owned(), 2)].into(),
        seen: [vec![2], vec![1, 1]].into(),
        shape: ShapeV2::Square {
            side: 1.0,
            label: "s".to_owned(),
        },
        maybe: Some(0),
        id: Uuid::from_u128(1),
        block: Uuid::from_u128(2).into(),
        nothing: 0,
    };
    let hex: String = bytes(&value)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!((FORMAT, hex.as_str()), (1, PINNED));
    let described = Descriptor::of::<Pinned>().to_string();
    assert!(described.starts_with("format 1\n"), "{described}");
}
