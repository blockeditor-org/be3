use super::*;

#[test]
fn a_frozen_record_is_found_by_its_type_name() {
    let text = "# A comment.

frozen a::b::Point
  golden 00
struct a::b::Point
  1 x: i32
frozen a::Pointer
  golden 01
newtype a::Pointer: u64
";
    assert_eq!(
        frozen_record(text, "Point").as_deref(),
        Some("frozen a::b::Point\n  golden 00\nstruct a::b::Point\n  1 x: i32\n")
    );
    assert_eq!(
        frozen_record(text, "Pointer").as_deref(),
        Some("frozen a::Pointer\n  golden 01\nnewtype a::Pointer: u64\n")
    );
    assert_eq!(frozen_record(text, "Line"), None);
}
