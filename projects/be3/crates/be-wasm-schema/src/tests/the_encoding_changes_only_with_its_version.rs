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
    keyed: HashMap<String, u8>,
}

const PINNED: &str = "\
    18fd530118f4110121c832c7cf45fcffffffffffffffffffffffffffffff53e9000000630000803e\
    712a87040908070699080703000101020203a90d0802061701782701ff03170179b90c0802051701\
    61210103170162c9080203010002000300d90b070204626c756503726564e807110127036f6e65f8\
    04110121fe08400617016127016208440e380c14000000000000f0bf2701730048074c0673686172\
    65640050015809085c04110321fa05600123456789abcdef0123456789abcdef0a640d0d61000000\
    df00000080f901000a68030c00010a6c210801000000000000000000000000000000ffffffffffff\
    ffffffffffffffffffff020902013a0904010000000200000049050702016100590e080201100924\
    000000000000f03f68021107780427026e6f810090a4000000000000e03fb6000000000000000000\
    00000000000002d90e0802051701612102051701622101";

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
        keyed: [("b".to_owned(), 1), ("a".to_owned(), 2)].into(),
    };
    let hex: String = bytes(&value)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!((FORMAT, hex.as_str()), (2, PINNED));
    let described = Descriptor::of::<Pinned>().to_string();
    assert!(described.starts_with("format 2\n"), "{described}");
}
