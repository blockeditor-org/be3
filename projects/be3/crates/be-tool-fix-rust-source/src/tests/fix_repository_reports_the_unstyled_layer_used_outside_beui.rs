use super::*;
use crate::fix_repository as fix;
use std::fs;

#[test]
fn fix_repository_reports_the_unstyled_layer_used_outside_beui() {
    let root = temporary_directory();
    let source = root.join("projects/be3/crates/widget/src");
    fs::create_dir_all(&source).unwrap();
    fs::write(
        source.join("lib.rs"),
        r#"use beui::unstyled::gestures;
use beui_components_unstyled::Button;
use beui_components_unstyled::datetime::DateTime;
use beui::reactive::*;

const NAME: &str = "beui-components-unstyled";

#[component]
fn Label() -> NodeId {
    view! { <beui::dock_host::unstyled::DockHost /> }
}
"#,
    )
    .unwrap();
    let allowed = root.join("projects/be3/crates/beui-components-styled/src");
    fs::create_dir_all(&allowed).unwrap();
    fs::write(
        allowed.join("lib.rs"),
        "use beui_components_unstyled as unstyled;\n",
    )
    .unwrap();

    let error = fix(&root, true).unwrap_err().to_string();

    assert!(error.contains("unstyled outside beui: projects/be3/crates/widget/src/lib.rs:1"));
    assert!(error.contains("unstyled outside beui: projects/be3/crates/widget/src/lib.rs:2"));
    assert!(error.contains("unstyled outside beui: projects/be3/crates/widget/src/lib.rs:3"));
    assert!(
        !error.contains("unstyled outside beui: projects/be3/crates/widget/src/lib.rs:6"),
        "a string names nothing: {error}"
    );
    assert!(error.contains("unstyled outside beui: projects/be3/crates/widget/src/lib.rs:10"));
    assert!(!error.contains("projects/be3/crates/beui-components-styled"));

    fs::remove_dir_all(root).unwrap();
}
