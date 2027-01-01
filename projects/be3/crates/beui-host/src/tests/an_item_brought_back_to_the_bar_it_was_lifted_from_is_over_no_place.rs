use super::*;
use crate::drag::{self, Carry};
use crate::reactive::*;
use crate::unstyled::use_drop_site;
use crate::{HostPlacement, WindowId, WindowPlacement};

/// Brought back over the palette it came from, an item is not dropped on the page beneath that, while
/// over another bar there it is.
#[test]
fn an_item_brought_back_to_the_bar_it_was_lifted_from_is_over_no_place() {
    let _root = RootScope::new();
    let windows = [(); 3].map(|()| WindowId::next());
    let [page, palette, bar] = windows;
    let dropped = create_signal(Vec::new());
    let document = build_node(move || {
        let inside = NodeRef::new();
        use_drop_site(
            Func::new(|_: u32| true),
            Func::new(move |_: u32| drag::custom(inside, |at: Pos2, _| Some(at))),
            Callback::new(move |(_, at): (u32, Pos2)| dropped.update(|held| held.push(at))),
        );
        let source = DragSource::new(Func::new(|_: PointerPress| Some(Carry::new(7_u32))))
            .drag(Drag::new())
            .build();
        let placed = |name: &str| WindowPlacement::Host(HostPlacement(name.to_owned()));
        let size = vec2(40.0, 40.0);
        view! {
            <Layers>
                <Window
                    id={Some(page)}
                    size={vec2(400.0, 400.0)}
                    placement={placed("page")}
                >|_: WindowHandle|
                    <Frame @node_ref=&inside />
                </Window>
                <Window id={Some(palette)} size placement={placed("palette")}>|_: WindowHandle|
                    <Interactive
                        @node_ref={&source.node()}
                        presses={source.presses()}
                        every_sample={source.every_sample()}
                        on_pointer={source.on_pointer()}
                        takes={source.takes_none()}
                    >
                        <CarryFace carried={source}>
                            <Frame width=40.0 height=40.0 />
                        </CarryFace>
                    </Interactive>
                </Window>
                <Window id={Some(bar)} size placement={placed("bar")}>|_: WindowHandle|
                    <Frame />
                </Window>
            </Layers>
        }
    });
    let mut harness = Harness::hosting_windows(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    harness.place_window(page, Pos2::ZERO);
    harness.place_window(palette, pos2(100.0, 100.0));
    harness.place_window(bar, pos2(200.0, 100.0));
    harness.frame(Vec::new());

    let middle = pos2(20.0, 20.0);
    let button = |pressed| Input::PointerButton {
        pos: middle,
        button: PointerButton::Primary,
        pressed,
    };
    for end in [palette, bar] {
        harness.frame_in(palette, vec![button(true)]);
        harness.frame_in(page, vec![Input::PointerMoved(pos2(300.0, 300.0))]);
        harness.frame_in(page, vec![Input::PointerMoved(pos2(310.0, 300.0))]);
        harness.frame_in(end, vec![Input::PointerMoved(middle)]);
        harness.frame_in(end, vec![button(false)]);
        harness.settle();
    }
    assert_eq!(dropped.get_untracked(), [pos2(220.0, 120.0)]);
}
