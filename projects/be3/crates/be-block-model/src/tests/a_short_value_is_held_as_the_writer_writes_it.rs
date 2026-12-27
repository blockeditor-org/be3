use super::*;
use be_wasm_schema::{Key, Writer};

#[test]
fn a_short_value_is_held_as_the_writer_writes_it() {
    let critical = Key {
        critical: true,
        ..Key::new(1)
    };
    let wires = [
        Wire::Empty,
        Wire::Fixed8,
        Wire::Fixed32,
        Wire::Fixed64,
        Wire::Fixed128,
        Wire::Bytes,
        Wire::Message,
        Wire::List,
        Wire::Packed,
    ];
    for key in [Key::new(1), Key::new(15), Key::new(16), critical] {
        for wire in wires {
            // On both sides of what is held in place, and of a length of one byte.
            let lengths = match wire.fixed_size() {
                Some(size) => size..size + 1,
                None => 0..300,
            };
            for length in lengths {
                let contents: Vec<u8> = (0..length).map(|at| at as u8).collect();
                let mut w = Writer::new();
                w.raw_field(key, wire, &contents).unwrap();
                assert_eq!(
                    &*crate::encoded::Encoded::field(key, wire, &contents).unwrap(),
                    &w.into_bytes()[..]
                );
            }
        }
    }
}
