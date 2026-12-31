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
                <Text>"Everyone sees as much of it"</Text>
            </Root>
        }
    }

    #[component]
    fn Preview(_editor: Editor) -> beui::NodeId {
        view! {
            <beui::styled::List spacing=beui::styled::Space::None>
                <Text @test_id="line">"Everyone sees as much of it"</Text>
            </beui::styled::List>
        }
    }
}

#[test]
fn a_preview_draws_its_text_at_the_usual_size_whatever_the_persons() {
    let editor = open(&Host::default(), Uuid::new_v4());
    let mut test: BeuiTest<LineRoot> = BeuiTest::preview(editor);
    test.run();
    let usual = test.rect_of("line").height();
    let preferences = test.document().preferences().current();
    test.set_preferences(be_sdk_api::Preferences {
        text_scale: TextScale::new(2.0),
        ..preferences
    });
    test.run();
    assert_eq!(test.rect_of("line").height(), usual);
}

test_editor!(LineRoot);
