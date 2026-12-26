use crate::parse;
use crate::styled_api::styled_api_violations;

#[test]
fn the_styled_layer_offers_no_primitives() {
    let source = r#"pub use beui_view::primitives::{Drawing, ListItem};
pub use beui_components_unstyled::{Modality, PanZoom};
use beui_view::primitives::Interactive;
"#;
    let tree = parse(source.as_bytes()).unwrap();
    let styled = "projects/be3/crates/beui-components-styled/src/row.rs";

    let found = styled_api_violations(&tree, source, styled);

    for (line, name) in [(1, "Drawing"), (2, "PanZoom")] {
        assert!(
            found
                .iter()
                .any(|violation| violation.contains(&format!("row.rs:{line} `{name}`"))),
            "{name}: {found:#?}"
        );
    }
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(
        styled_api_violations(&tree, source, "projects/be3/crates/widget/src/lib.rs").is_empty()
    );
}
