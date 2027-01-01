use super::*;
use crate::native::testing::{Showing, Stepped};
use crate::reactive::*;
use crate::unstyled::Window;
use crate::top_level_placement;
use crate::{WindowHandle, WindowId, WindowPlacement};
use be_lib_window_system::app::SafeArea;
use be_lib_window_system::window::WindowSize;

/// The system's bars and keyboard cover each of a phone's windows by its own lengths: what is in
/// one keeps clear of those, and the other is as it was.
#[test]
fn a_top_level_window_keeps_clear_of_what_covers_its_own_edges() {
    let _root = RootScope::new();
    let window = WindowId::next();
    let (main, other) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        let top_level = top_level_placement();
        view! {
            <Frame @node_ref=&main>
                <Window
                    id={window}
                    size={vec2(10.0, 10.0)}
                    placement={move || top_level.get().unwrap_or(WindowPlacement::AtPointer)}
                >|handle: WindowHandle|
                    <Frame
                        @node_ref=&other
                        width={move || Extent::px(handle.size.get().x)}
                        height={move || Extent::px(handle.size.get().y)}
                    />
                </Window>
            </Frame>
        }
    });
    let size = vec2(300.0, 200.0);
    let mut stepped = Stepped::with_top_levels(
        context(),
        Showing(document),
        WindowSize { size, scale: 2.0 },
    );
    let rects = |stepped: &mut Stepped| {
        for _ in 0..3 {
            stepped.frame(Vec::new());
        }
        [main, other].map(|node| {
            let document = &stepped.program().0;
            document.node_rect(node.get()).expect("it is laid out")
        })
    };
    let whole = Rect::from_min_size(Pos2::ZERO, size);
    assert_eq!(rects(&mut stepped), [whole, whole]);

    stepped.runner().windows()[1].reports.covered(SafeArea {
        top: 48.0,
        bottom: 120.0,
        ..SafeArea::default()
    });
    let clear = Rect::from_min_max(pos2(0.0, 24.0), pos2(300.0, 140.0));
    assert_eq!(rects(&mut stepped), [whole, clear]);

    stepped.runner().windows()[1]
        .reports
        .covered(SafeArea::default());
    assert_eq!(rects(&mut stepped), [whole, whole]);
}
