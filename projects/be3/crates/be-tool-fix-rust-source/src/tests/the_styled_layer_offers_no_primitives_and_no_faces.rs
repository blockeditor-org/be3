use crate::parse;
use crate::styled_api::styled_api_violations;

#[test]
fn the_styled_layer_offers_no_primitives_and_no_faces() {
    let source = r#"pub use beui_view::primitives::{Drawing, ListItem};
pub use beui_components_unstyled::{Modality, PanZoom};
use beui_view::primitives::Interactive;

#[component]
pub fn RowFace(#[prop(default = false)] hovered: Prop<bool>) -> NodeId {}
#[component]
pub(crate) fn OwnFace(hovered: Prop<bool>) -> NodeId {}
#[component]
pub fn Row(label: Prop<String>) -> NodeId {}

impl Variant {
    pub fn fill(self, hovered: bool) -> ColorRole {}
}
pub struct TreeRowFace {
    pub hovered: ReadSignal<bool>,
}
struct OwnHandle {
    pub hovered: ReadSignal<bool>,
}
"#;
    let tree = parse(source.as_bytes()).unwrap();
    let styled = "projects/be3/crates/beui-components-styled/src/row.rs";

    let found = styled_api_violations(&tree, source, styled);

    for (line, name) in [
        (1, "Drawing"),
        (2, "PanZoom"),
        (5, "RowFace"),
        (13, "fill"),
        (15, "TreeRowFace"),
    ] {
        assert!(
            found
                .iter()
                .any(|violation| violation.contains(&format!("row.rs:{line} `{name}`"))),
            "{name}: {found:#?}"
        );
    }
    assert_eq!(found.len(), 5, "{found:#?}");
    assert!(
        styled_api_violations(&tree, source, "projects/be3/crates/widget/src/lib.rs").is_empty()
    );
}
