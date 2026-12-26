use super::*;

#[test]
fn an_app_that_names_libraries_without_a_plan_is_refused() {
    let (app, root) = unplanned_app();
    let Err(error) = host().load_bytes_with_libraries(&app, |_| Ok(root.clone())) else {
        panic!("an app that is linked to a library was run without it");
    };
    assert!(error.contains("no link plan"), "{error}");
}
