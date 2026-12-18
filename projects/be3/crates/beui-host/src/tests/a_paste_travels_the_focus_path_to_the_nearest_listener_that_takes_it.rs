use super::*;
use crate::clipboard::formats;
use crate::primitives::*;
use crate::reactive::*;
use crate::ClipItem;
use be_lib_window_system::clipboard::PasteRequest;

/// A paste travels the focus path as a key does: a listener on any node around the focus
/// hears it, the nearest one that takes the clip's format first, and the formats asked of the
/// clipboard are those of every listener on the path, nearest first.
#[test]
fn a_paste_travels_the_focus_path_to_the_nearest_listener_that_takes_it() {
    let _root = crate::reactive::RootScope::new();
    let heard = create_signal(Vec::<(&'static str, String)>::new());
    let document = build_node(move || {
        let (outer, inner) = (NodeRef::new(), NodeRef::new());
        on_paste(
            outer,
            vec![formats::BLOCKS.to_owned(), formats::TEXT.to_owned()],
            move |paste: ClipItem| heard.update(|heard| heard.push(("outer", paste.format))),
        );
        on_paste(
            inner,
            vec![formats::TEXT.to_owned()],
            move |paste: ClipItem| heard.update(|heard| heard.push(("inner", paste.format))),
        );
        view! {
            <Frame @node_ref=&outer>
                <Canvas>
                    <CanvasItem x=0.0 y=0.0 width=100.0 height=100.0>
                        <Frame @node_ref=&inner>
                            <Interactive focusable=true>
                                <Frame />
                            </Interactive>
                        </Frame>
                    </CanvasItem>
                    <CanvasItem x=200.0 y=0.0 width=100.0 height=100.0>
                        <Interactive focusable=true>
                            <Frame />
                        </Interactive>
                    </CanvasItem>
                </Canvas>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());

    harness.click(pos2(50.0, 50.0));
    let output = harness.frame(pressed_with(Key::V, Modifiers::CTRL));
    assert_eq!(output.paste, Some(PasteRequest::Shortcut { plain: false }));
    assert_eq!(
        output.main().window.requests.pastes,
        [formats::TEXT, formats::BLOCKS],
        "the formats of every listener around the focus, nearest first and once each"
    );
    harness.frame(vec![
        Input::Paste(ClipItem::text("typed")),
        Input::Paste(ClipItem::new(formats::BLOCKS.to_owned(), vec![1])),
    ]);
    assert_eq!(
        heard.get_untracked(),
        [
            ("inner", formats::TEXT.to_owned()),
            ("outer", formats::BLOCKS.to_owned())
        ],
        "the nearest listener that takes a format hears it; one it does not take goes further out"
    );

    heard.set(Vec::new());
    harness.click(pos2(250.0, 50.0));
    let output = harness.frame(pressed_with(Key::V, Modifiers::CTRL));
    assert_eq!(
        output.main().window.requests.pastes,
        [formats::BLOCKS, formats::TEXT],
        "a focus with no listener of its own pastes into one around it"
    );
    harness.frame(vec![Input::Paste(ClipItem::text("typed"))]);
    assert_eq!(heard.get_untracked(), [("outer", formats::TEXT.to_owned())]);
}
