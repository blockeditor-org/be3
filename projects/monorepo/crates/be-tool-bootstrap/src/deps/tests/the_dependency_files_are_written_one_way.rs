use super::super::json::render;

#[test]
fn the_dependency_files_are_written_one_way() {
    let value: serde_json::Value =
        serde_json::from_str(r#"{"b": {"files": ["x", "y"], "empty": [], "none": {}}, "a": 1}"#)
            .unwrap();
    assert_eq!(
        render(&value),
        "{\n  \"a\": 1,\n  \"b\": {\n    \"empty\": [],\n    \"files\": [\n      \"x\",\n      \"y\"\n    ],\n    \"none\": {}\n  }\n}\n"
    );
}
