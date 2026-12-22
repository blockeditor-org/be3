use super::*;

#[test]
fn a_field_the_type_does_not_have_is_refused_or_written_back() {
    let mut read = from_text::<Settings>(r#"{"colour": {"red": [1.5, -2]}, "size": 1}"#).unwrap();
    assert_eq!(
        read.clone().exact().unwrap_err().to_string(),
        "colour: there is no such field"
    );
    read.value.size = 9;
    let text = read.to_text().unwrap();
    assert_eq!(from_text::<Settings>(&text), Ok(read));
    let written: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        written,
        serde_json::json!({"size": 9, "colour": {"red": [1.5, -2]}})
    );
}
