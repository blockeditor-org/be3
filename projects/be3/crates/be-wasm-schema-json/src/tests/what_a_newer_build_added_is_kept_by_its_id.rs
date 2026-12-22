use super::*;

/// `newer`'s bytes read as `Older`, written as text, read back, and read as `Newer` again.
fn through<Newer, Older>(newer: &Newer) -> (String, Newer)
where
    Newer: for<'de> Decode<'de>,
    Older: for<'de> Decode<'de>,
{
    let older: Older = be_wasm_schema::decode(&be_wasm_schema::encode(newer).unwrap()).unwrap();
    let text = to_text(&older).unwrap();
    let older: Older = from_text(&text).unwrap().exact().unwrap();
    let newer = be_wasm_schema::decode(&be_wasm_schema::encode(&older).unwrap()).unwrap();
    (text, newer)
}

#[test]
fn what_a_newer_build_added_is_kept_by_its_id() {
    let newer = Newer { added: "hi".into() };
    let (text, back) = through::<Newer, Older>(&newer);
    assert_eq!(text, "{\n  \"#1\": \"47020000006869\"\n}");
    assert_eq!(back, newer);

    let newer = NewerMode::Added(7);
    let (text, back) = through::<NewerMode, OlderMode>(&newer);
    assert_eq!(text, "{\n  \"#1\": \"4107\"\n}");
    assert_eq!(back, newer);
}
