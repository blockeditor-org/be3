use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use beui::TextScale;
use beui::styled::Root;

use super::*;

struct LineRoot;

#[component]
impl BeuiRoot for LineRoot {
    #[component]
    fn View(_editor: Editor) -> Root {
        view! {
            <Root>
                <beui::styled::List spacing=beui::styled::Space::None>
                    <Text @test_id="line">"Everyone sees as much of it"</Text>
                </beui::styled::List>
            </Root>
        }
    }
}

#[test]
fn text_on_a_canvas_keeps_its_size_whatever_text_size_the_person_has() {
    let mut test: BeuiTest<LineRoot> = BeuiTest::new(open(&Host::default(), Uuid::new_v4()));
    test.run();
    let usual = test.rect_of("line").height();
    let preferences = test.document().preferences().current();
    test.set_preferences(be_sdk_api::Preferences {
        text_scale: TextScale::new(2.0),
        ..preferences
    });
    test.run();
    let larger = test.rect_of("line").height();
    assert!(larger > 1.8 * usual, "in a tab: {usual} to {larger}");

    test.lay_on_canvas();
    assert_eq!(test.rect_of("line").height(), usual, "on a canvas");
}

test_editor!(LineRoot);
