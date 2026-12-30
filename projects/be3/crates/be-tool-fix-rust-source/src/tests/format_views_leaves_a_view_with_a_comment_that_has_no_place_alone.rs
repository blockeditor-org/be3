use super::*;

#[test]
fn format_views_leaves_a_view_with_a_comment_that_has_no_place_alone() {
    for view in [
        "<Row   key /* why */ = 1 />",
        "<Show value={open}> /* why */ ||   <Page /></Show>",
        "<Each value={rows}>|row /* why */|   <Page /></Each>",
        "<Row></ /* why */   Row>",
    ] {
        let source = format!("fn build() -> NodeId {{\n    view! {{\n        {view}\n    }}\n}}\n");
        assert_eq!(formatted(&source), source);
    }
}
