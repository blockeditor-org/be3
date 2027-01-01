use super::*;
use crate::reactive::*;
use crate::styled::Frame;
use crate::styled::*;
use crate::{Align, Align2};

/// A tool in a bar is drawn smaller than the bar, and pressed anywhere in the 48 points around it,
/// halfway to the next one along the bar.
#[test]
fn a_finger_presses_a_bars_tool_above_below_and_beside_what_is_drawn() {
    let _root = crate::reactive::RootScope::new();
    let pressed = create_signal(Vec::new());
    let shown: [NodeRef; 3] = std::array::from_fn(|_| NodeRef::new());
    let [bar, first, second] = shown.clone();
    let document = build_node(move || {
        view! {
            <Frame padding=Space::Xl2 align={Align2::new(Align::Start, Align::Start)}>
                <Toolbar @node_ref=&bar label="Tools">
                    <Button
                        @node_ref=&first
                        label="Pen"
                        glyph={crate::icons::ICON_X}
                        icon_only=true
                        on_click={move || pressed.update(|pressed| pressed.push(1))}
                    />
                    <Button
                        @node_ref=&second
                        label="Eraser"
                        glyph={crate::icons::ICON_X}
                        icon_only=true
                        on_click={move || pressed.update(|pressed| pressed.push(2))}
                    />
                </Toolbar>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.main_pointer(crate::MainPointer::Coarse);
    harness.settle();
    let [bar, first, second] = shown.each_ref().map(|node| harness.rect(node.get()));
    assert_eq!(bar.height(), 48.0);
    assert!(
        first.height() < bar.height(),
        "drawn smaller than it is pressed"
    );
    let between = (first.right() + second.left()) / 2.0;
    for at in [
        pos2(first.center().x, bar.top() + 1.0),
        pos2(first.center().x, bar.bottom() - 1.0),
        pos2(between - 0.5, first.center().y),
        pos2(between + 0.5, first.center().y),
    ] {
        harness.touch(TouchPhase::Start, at);
        harness.touch(TouchPhase::End, at);
    }
    assert_eq!(pressed.get_untracked(), [1, 1, 1, 2]);
}
