use super::*;

#[test]
fn every_kind_of_value_reads_back() {
    let value = everything();
    let text = to_text(&value).unwrap();
    assert_eq!(text, include_str!("everything.json").trim_end());
    assert_eq!(from_text(&text).and_then(Text::exact), Ok(value));
}
