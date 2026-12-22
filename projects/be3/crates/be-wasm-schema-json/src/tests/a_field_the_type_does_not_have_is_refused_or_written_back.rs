use super::*;

#[test]
fn a_field_the_type_does_not_have_is_refused_or_written_back() {
    let text = r#"{
        "colour": "red",
        "places": [{"x": 1}, {"y": 2, "z": [3]}, {"w": 4}],
        "look": {"Spread": {"gap": 1, "rows": 5}}
    }"#;
    let mut read = from_text::<Settings>(text).unwrap();
    let mut unknown: Vec<_> = read.unknown().collect();
    unknown.sort();
    assert_eq!(
        unknown,
        ["colour", "look.Spread.rows", "places.1.z", "places.2.w"]
    );
    assert_eq!(
        read.clone().exact().unwrap_err().to_string(),
        "colour: there is no such field"
    );

    read.value.size = 9;
    read.value.places.pop();
    let written: serde_json::Value = serde_json::from_str(&read.to_text().unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "size": 9,
            "colour": "red",
            "places": [{"x": 1.0}, {"y": 2.0, "z": [3]}],
            "look": {"Spread": {"gap": 1, "rows": 5}},
        })
    );
}
