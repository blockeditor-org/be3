use super::*;

#[test]
fn shapes_read_back_as_they_are_written() {
    for text in [
        "()",
        "bool",
        "char",
        "u8",
        "i128",
        "f64",
        "nonzero<u32>",
        "text",
        "uuid",
        "reference",
        "duration",
        "[u8]",
        "[[i16]; 3]",
        "option<option<text>>",
        "map<text, [u64]>",
        "set<char>",
        "(u8, text, (bool, f32))",
        "a::b::Type",
        "a::b::Pair<map<text, u8>, a::C<u8>>",
    ] {
        let shape = Shape::parse(text).unwrap();
        assert_eq!(shape.to_string(), text);
    }
    for wrong in ["", "Type", "[u8", "map<u8>", "u8 ", "a::B<u8"] {
        assert!(Shape::parse(wrong).is_err(), "{wrong}");
    }
}
