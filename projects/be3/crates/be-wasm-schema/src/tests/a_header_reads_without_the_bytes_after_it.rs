use super::*;

/// The message a head begins, whole.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Headed<H> {
    header: H,
    payload: Vec<u8>,
}

fn reads<H: Clone + for<'a> Decode<'a> + std::fmt::Debug + PartialEq>(header: H, length: usize) {
    let head = encode_head(&header, length as u64).unwrap();
    let payload = vec![7; length];
    let whole = [&head[..], &payload].concat();
    let start = head.len() as u64;
    let range = start..start + length as u64;
    assert_eq!(decode_head(&head), Ok((header.clone(), range.clone())));
    assert_eq!(decode_head(&whole), Ok((header.clone(), range)));

    let headed = Headed { header, payload };
    let mut w = Writer::new();
    headed.encode(&mut w).unwrap();
    if length > 0 {
        assert_eq!(w.into_bytes(), whole, "it is the message of the two fields");
    }
    assert_eq!(decode_raw(Wire::Message, &whole), Ok(headed));
}

#[test]
fn a_header_reads_without_the_bytes_after_it() {
    for length in [0, 1, 252, 253, 65_535, 65_536] {
        reads(
            PersonV1 {
                name: "a".repeat(300),
                age: 7,
            },
            length,
        );
        reads(
            PersonV1 {
                name: String::new(),
                age: 0,
            },
            length,
        );
        // One that is its default is left out.
        reads(String::new(), length);
        reads("name".to_owned(), length);
    }
    // Longer than a 32-bit machine can hold.
    let head = encode_head(&7_u8, 5 << 32).unwrap();
    let start = head.len() as u64;
    assert_eq!(decode_head(&head), Ok((7_u8, start..start + (5 << 32))));

    // What a newer build adds to the header is read past.
    let newer = PersonV2 {
        name: "Ada".to_owned(),
        age: 36,
        email: Some("ada@example.com".to_owned()),
        tags: vec!["x".to_owned()],
    };
    let head = encode_head(&newer, 9).unwrap();
    let (older, _) = decode_head::<PersonV1>(&head).unwrap();
    assert_eq!((&older.name, older.age), (&newer.name, newer.age));

    // Cut short, right before the bytes' key too.
    for head in [&head, &encode_head(&newer, 0).unwrap()] {
        for cut in 0..head.len() {
            assert_eq!(
                kind(decode_head::<PersonV1>(&head[..cut])),
                ErrorKind::Truncated
            );
        }
    }
    // The bytes' key and length are the last two bytes of it.
    let header = head.len() - 2;
    let twice = [&head[..header], &head].concat();
    assert_eq!(
        kind(decode_head::<PersonV1>(&twice)),
        ErrorKind::Repeated(1)
    );
    let mut w = Writer::new();
    w.field(Key::new(2), &7_u8).unwrap();
    assert_eq!(
        kind(decode_head::<String>(&w.into_bytes())),
        ErrorKind::Wire {
            expected: Wire::Bytes,
            found: Wire::Fixed8
        }
    );
}
