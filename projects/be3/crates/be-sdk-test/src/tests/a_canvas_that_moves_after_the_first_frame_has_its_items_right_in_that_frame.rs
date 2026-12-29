use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{EditorExt, LiveExt};
use beui::canvas::{Canvas, CanvasItem};
use std::cell::Cell;

use beui::styled::Root;
use beui::{Align, CanvasView, Rect, Vec2, pos2};

use super::*;

const BAR: f32 = 40.0;

thread_local! {
    static BAR_SHOWN: Cell<Option<Signal<bool>>> = const { Cell::new(None) };
}

struct MovingRoot;

#[component]
impl BeuiRoot for MovingRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <Moving editor={editor} />
            </Root>
        }
    }
}

/// An editor whose canvas starts at the content's corner and has a bar appear above it later.
#[component]
fn Moving(editor: Editor) -> NodeId {
    let (content, canvas) = (NodeRef::new(), NodeRef::new());
    editor.frame(&content);
    editor.name_canvas(&canvas);
    let bar = create_signal(false);
    BAR_SHOWN.with(|shown| shown.set(Some(bar)));
    let view: Memo<Option<CanvasView>> = editor.canvas().signal();
    view! {
        <List @node_ref=&content spacing=Space::None align=Align::Stretch>
            <Show value={move || bar.get()}>
                <Frame height={Size::Custom(BAR)} />
            </Show>
            <ListItem grow=1.0>
                <Canvas @node_ref=&canvas view={view}>
                    <CanvasItem x=10.0 y=5.0 width=20.0 height=10.0>
                        <Frame @test_id={"moving.item"} />
                    </CanvasItem>
                </Canvas>
            </ListItem>
        </List>
    }
}

#[test]
fn a_canvas_that_moves_after_the_first_frame_has_its_items_right_in_that_frame() {
    let mut test: BeuiTest<MovingRoot> = BeuiTest::new(open(&Host::default(), Uuid::new_v4()));
    test.set_view(
        Rect::from_min_size(pos2(100.0, 80.0), Vec2::new(400.0, 300.0)),
        2.0,
    );
    test.run();
    let item = Rect::from_min_size(pos2(120.0, 90.0), Vec2::new(40.0, 20.0));
    assert_eq!(test.rect_of("moving.item"), item);

    BAR_SHOWN.with(|shown| {
        shown
            .get()
            .expect("the editor built its bar signal")
            .set(true)
    });
    test.step(Vec::new());

    assert_eq!(
        test.rect_of("moving.item"),
        item,
        "the bar moved the canvas down, and the item stayed where the host's camera shows it in the very frame the bar appeared"
    );
}

test_editor!(MovingRoot);
