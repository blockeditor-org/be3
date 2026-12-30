use super::*;
use crate::icons::ICON_PLUS;
use crate::reactive::*;
use crate::styled::*;

/// The field gets narrower where there is too little room, and the button keeps its size.
#[test]
fn a_settings_rows_controls_keep_inside_it() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        view! {
            <Page>
                <SettingsRow label="New tag" @test_id={"row"}>||
                    <Button
                        label="A field that says more than there is room for in it"
                        @test_id={"field"}
                    />
                    <Button icon_only=true glyph=ICON_PLUS label="Add" @test_id={"button"} />
                </SettingsRow>
            </Page>
        }
    });
    let mut harness = Harness::sized(document, vec2(900.0, 200.0));
    let mut fields = Vec::new();
    let mut buttons = Vec::new();
    for width in [900.0, 420.0, 200.0] {
        harness.resize(vec2(width, 200.0));
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        let rect = |id: &str| {
            let node = harness.document().find_test_id(id).expect("it is shown");
            harness.rect(node)
        };
        assert!(
            rect("row").contains_rect(rect("field")) && rect("row").contains_rect(rect("button")),
            "{:?} and {:?} are in {:?}",
            rect("field"),
            rect("button"),
            rect("row"),
        );
        fields.push(rect("field").width());
        buttons.push(rect("button").width());
    }
    assert!(fields[2] < fields[0], "{fields:?}");
    assert_eq!(buttons, vec![buttons[0]; 3]);
}
