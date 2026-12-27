use super::*;

#[test]
fn a_length_is_written_in_its_shortest_form() {
    // On each side of where a length takes more bytes, and at every depth: each level's length
    // is of all the longer ones inside it.
    for length in [0, 251, 252, 253, 254, 255, 65_535, 65_536, 65_537] {
        let text = "a".repeat(length);
        let prefix = match length {
            0..=252 => 1,
            253..=65_535 => 3,
            _ => 5,
        };
        let encoded = bytes(&text);
        assert_eq!(encoded.len(), 1 + prefix + length);
        assert_eq!(decode_canonical::<String>(&encoded), Ok(text.clone()));
        let mut nested = Tree {
            value: 0,
            children: Vec::new(),
        };
        for value in 0..length.min(60) {
            nested = Tree {
                value: value as i32,
                children: vec![nested, chain(3)],
            };
        }
        let encoded = bytes(&nested);
        assert_eq!(encoded_len(&nested), Ok(encoded.len()));
        assert_eq!(decode_canonical::<Tree>(&encoded), Ok(nested));
    }

    // A longer form than a length needs is refused, for a list's count too.
    let longer: [&[u8]; 3] = [
        &[0xfd, 3, 0],
        &[0xfe, 3, 0, 0, 0],
        &[0xff, 3, 0, 0, 0, 0, 0, 0, 0],
    ];
    for prefix in longer {
        let text = [&[0x17], prefix, b"abc"].concat();
        assert_eq!(kind(decode::<String>(&text)), ErrorKind::BadLength);
        let units = [&[Wire::Empty as u8], prefix].concat();
        assert_eq!(
            kind(decode::<Vec<()>>(&outermost(Wire::List, &units))),
            ErrorKind::BadLength
        );
    }

    // One of more than is there is refused before anything is allocated for it.
    for prefix in [
        &[4][..],
        &[0xfd, 0xff, 0xff],
        &[0xfe, 0xff, 0xff, 0xff, 0xff],
        &[0xff, 0, 0, 0, 0, 1, 0, 0, 0],
        &[0xff; 9],
    ] {
        let text = [&[0x17], prefix, b"abc"].concat();
        assert_eq!(kind(decode::<String>(&text)), ErrorKind::Truncated);
        let many = [&[Wire::Fixed8 as u8], prefix, b"abc"].concat();
        assert_eq!(
            kind(decode::<BTreeSet<bool>>(&outermost(Wire::List, &many))),
            ErrorKind::BadList
        );
    }
}
