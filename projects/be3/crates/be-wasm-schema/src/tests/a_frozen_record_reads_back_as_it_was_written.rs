use crate::frozen::{Record, file_text};

#[test]
fn a_frozen_record_reads_back_as_it_was_written() {
    let text = "\
frozen a::Page
  golden 0102
  older 03
struct a::Page
  keeps unknown
  1 title: text
  2 tags: map<text, [u8]> [critical, no_copy]
  3 tries: u8 [default = 07]
  4 retired old: option<a::Shape>
  5 pairs: [(u8, [u8])]
  6 bytes: [u8] [default]
enum a::Shape
  open
  1 Dot: () [default]
  2 Square: a::Shape::Square
enum a::Tone
  grows
  1 Plain: ()
newtype a::Id: u64
struct a::Shape::Square
  1 side: f64
";
    let record = Record::parse(text).unwrap();
    assert_eq!(record.golden, [vec![1, 2]]);
    assert_eq!(record.older, [vec![3]]);
    assert_eq!(record.descriptor.definitions.len(), 5);
    let reordered = record.to_text();
    assert_eq!(Record::parse(&reordered).unwrap(), record);
    let file = file_text(&[record.clone(), record.clone()]);
    assert_eq!(Record::parse_all(&file).unwrap(), [record.clone(), record]);
    assert!(Record::parse("struct a::B\n").is_err());
    assert!(Record::parse("frozen a::B\n  golden 0g\n").is_err());
}
