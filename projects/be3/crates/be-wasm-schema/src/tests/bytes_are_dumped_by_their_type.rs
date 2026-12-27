use super::*;

#[test]
fn bytes_are_dumped_by_their_type() {
    let drawing = Drawing {
        shape: ShapeV2::Square {
            side: 2.5,
            label: "box".into(),
        },
    };
    assert_eq!(
        dump_as::<Drawing>(&bytes(&drawing)).unwrap(),
        "\
shape 1: Square 3: {
  side 1: 2.5
  label 2: \"box\"
}
"
    );
    assert_eq!(
        dump_as::<PersonV2>(&bytes(&person_v2())).unwrap(),
        "\
name 1: \"Ada\"
age 2: 36
email 3: \"ada@example.com\"
tags 4: [2
  -: \"maths\"
  -: \"engines\"
]
"
    );
    // Bytes are bytes, even where they read as text.
    let blob = Blob {
        data: b"text".to_vec(),
    };
    assert_eq!(
        dump_as::<Blob>(&bytes(&blob)).unwrap(),
        "data 1: 4 bytes 74657874\n"
    );
    // What the type does not know is dumped as it is.
    assert_eq!(
        dump_as::<PersonV1>(&bytes(&person_v2())).unwrap(),
        "\
name 1: \"Ada\"
age 2: 36
3: \"ada@example.com\"
4: [2 Bytes
  -: \"maths\"
  -: \"engines\"
]
"
    );
    // Empty items take no bytes, so a few bytes may claim billions: only their count is written.
    let mut units = Writer::new();
    units.list_header(Wire::Empty, u32::MAX as usize);
    let units = outermost(Wire::List, &units.into_bytes());
    assert_eq!(dump_as::<Vec<()>>(&units).unwrap(), "[4294967295 Empty]\n");
    // Found by fuzzing.
    assert_eq!(
        dump(&outermost(Wire::List, &[0, 0xfe, 0, 0, 2, 0xfd])).map(|text| text.len() < 100),
        Ok(true)
    );
}
