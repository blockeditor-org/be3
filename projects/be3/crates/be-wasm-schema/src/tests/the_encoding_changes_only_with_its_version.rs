use super::*;
use crate::describe::FORMAT;

/// What `Everything` does not hold.
#[derive(Schema)]
#[schema(unfrozen)]
struct Pinned {
    everything: Everything,
    #[schema(critical)]
    critical: u16,
    numbers: Vec<u32>,
    names: Vec<String>,
    dot: Vec<ShapeV2>,
    worked: Result<u32, String>,
    failed: Result<u32, String>,
    maybe: Option<u8>,
    nested: Option<Option<u32>>,
    wide: f64,
    block: Reference,
    left_out: u32,
}

const PINNED: &str = "\
    489d01000041018101c8c401c7cfffffffffffff8502fcffffffffffffffffffffffffffffffc302\
    e900000083030000803ec4032a0000000000000087040400000009080706c9041400000007030000\
    0000000000010000000102000000020389052000000008020000000d000000470100000078870101\
    000000ff06000000470100000079c9051f00000008020000000c0000004701000000618301010000\
    000600000047010000006289060b0000000203000000010002000300c90614000000070200000004\
    000000626c75650300000072656488070b00000041018701030000006f6e65c80706000000410182\
    01feff88080d00000047010000006187010100000062c80816000000c80110000000440000000000\
    00f0bf870101000000738009c70906000000736861726564800a830b09000000c80b0f0000004403\
    000000000000008301fa000000850c0123456789abcdef0123456789abcdefca0c0d0000000d6100\
    0000df00000080f901008a0d030000000c0001ca0d21000000080100000000000000000000000000\
    0000ffffffffffffffffffffffffffffffff92010201ca010900000004010000000200000089020e\
    0000000702000000010000006100000000c90218000000080200000001000000400a000000840100\
    0000000000f03f8803050000004307000000c803080000008701020000006e6f810400c004840500\
    0000000000e03fc60500000000000000000000000000000002";

/// Bytes of one value of each kind, pinned. A change that fails this changed the encoding of
/// values whose types did not change: raise `FORMAT` with it, and pin the new bytes. Only the
/// types' descriptors are compared to tell whether another build's bytes can be read, and each
/// says which `FORMAT` it is of.
#[test]
fn the_encoding_changes_only_with_its_version() {
    let value = Pinned {
        everything: everything(),
        critical: 0x0102,
        numbers: vec![1, 2],
        names: vec!["a".to_owned(), String::new()],
        dot: vec![ShapeV2::Dot, ShapeV2::Circle(1.0)],
        worked: Ok(7),
        failed: Err("no".to_owned()),
        maybe: Some(0),
        nested: Some(None),
        wide: 0.5,
        block: Uuid::from_u128(2).into(),
        left_out: 0,
    };
    let hex: String = bytes(&value)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!((FORMAT, hex.as_str()), (1, PINNED));
    let described = Descriptor::of::<Pinned>().to_string();
    assert!(described.starts_with("format 1\n"), "{described}");
}
