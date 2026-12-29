use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{EditorExt, LiveExt};
use beui::styled::Root;
use beui::{Rect, Vec2};

use super::*;

thread_local! {
    static PLACED: RefCell<Vec<Rect>> = const { RefCell::new(Vec::new()) };
}

struct PlacedRoot;

test_editor!(PlacedRoot);

#[component]
impl BeuiRoot for PlacedRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let content = NodeRef::new();
        editor.frame(&content);
        let placed = editor.placed().signal();
        create_effect(move || PLACED.with_borrow_mut(|held| held.push(placed.get())));
        view! {
            <Root>
                <Frame
                    @node_ref=&content
                    @test_id={"content"}
                    width={Length::FILL}
                    height={Length::FILL}
                />
            </Root>
        }
    }
}

#[test]
fn a_resized_editors_content_is_placed_in_that_frame_and_wants_no_other() {
    let mut test: BeuiTest<PlacedRoot> = BeuiTest::new(open(&Host::default(), Uuid::new_v4()));
    test.run();

    test.in_one_frame(|test| test.set_size(Vec2::new(300.0, 200.0)));

    let content = test.rect_of("content");
    assert_eq!(content.width(), 300.0);
    assert_eq!(
        PLACED.with_borrow(|held| held.last().copied()),
        Some(content)
    );
    assert!(!test.wants_another_frame(), "nothing is left to show");
}
