use super::given;

#[test]
fn arguments_are_taken_by_name_then_in_order_and_the_rest_refused() {
    let mut arguments = given(&[
        "new",
        "--json",
        "milk",
        "--body",
        "--json is a flag",
        "more",
    ]);
    assert!(arguments.flag("--json"));
    assert!(!arguments.flag("--json"));
    assert_eq!(
        arguments.value("--body").unwrap().as_deref(),
        Some("--json is a flag")
    );
    assert_eq!(arguments.value("--body").unwrap(), None);
    assert_eq!(arguments.next().as_deref(), Some("new"));
    assert_eq!(arguments.next().as_deref(), Some("milk"));
    assert!(arguments.clone().finish().unwrap_err().contains("more"));
    assert_eq!(arguments.next().as_deref(), Some("more"));
    assert_eq!(arguments.next(), None);
    arguments.finish().unwrap();
    assert!(given(&["--body"]).value("--body").is_err());
}
