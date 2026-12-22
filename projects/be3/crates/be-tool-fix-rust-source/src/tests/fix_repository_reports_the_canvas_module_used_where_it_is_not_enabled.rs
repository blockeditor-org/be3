use super::*;
use crate::fix_repository as fix;
use std::fs;

#[test]
fn fix_repository_reports_the_canvas_module_used_where_it_is_not_enabled() {
    let root = temporary_directory();
    let source = root.join("projects/be3/crates/widget/src");
    fs::create_dir_all(&source).unwrap();
    fs::write(
        source.join("lib.rs"),
        r#"use be_sdk_beui::beui::canvas::Drawing;
use beui::reactive::*;
use beui::{
    NodeId,
    canvas::{self, Interactive},
};

#[component]
fn Label() -> NodeId {
    view! { <beui::canvas::Offset /> }
}
"#,
    )
    .unwrap();
    let enabled = root.join("projects/be3/crates/be-app-map/src");
    fs::create_dir_all(&enabled).unwrap();
    fs::write(enabled.join("lib.rs"), "use beui::canvas::Drawing;\n").unwrap();

    let error = fix(&root, true).unwrap_err().to_string();

    for line in [1, 5, 10] {
        assert!(error.contains(&format!(
            "beui::canvas not enabled: projects/be3/crates/widget/src/lib.rs:{line} "
        )));
    }
    assert!(!error.contains("be-app-map"));

    fs::remove_dir_all(root).unwrap();
}
