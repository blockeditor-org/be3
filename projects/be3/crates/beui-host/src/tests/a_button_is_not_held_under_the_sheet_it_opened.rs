use super::*;
use crate::reactive::*;
use crate::styled::*;
use beui_components_styled::place::{AtPlace, Place};

/// What fills a control, frame by frame.
type Fills = Vec<Vec<Color32>>;

fn fills(output: &crate::native::FrameOutput, bounds: Rect) -> Vec<Color32> {
    let shapes = output.main().shapes();
    shapes
        .iter()
        .filter_map(|shape| match shape {
            crate::native::Shape::Rect {
                rect,
                stroke_width,
                color,
                ..
            } if bounds.contains_rect(*rect) && *stroke_width == 0.0 => Some(*color),
            _ => None,
        })
        .collect()
}

fn until_settled(harness: &mut Harness, bounds: Rect) -> Fills {
    let mut seen = Vec::new();
    for _ in 0..1200 {
        let output = harness.frame(Vec::new());
        seen.push(fills(&output, bounds));
        if !output.repaint && output.repaint_after > Duration::ZERO {
            return seen;
        }
    }
    panic!("still animating");
}

/// The fills of the control `built` puts in the document: at rest, in each frame from the tap that
/// opens its sheet until the sheet has closed, and once a mouse has opened the same beside it and
/// gone.
fn opened(built: impl FnOnce() -> NodeId) -> (Vec<Color32>, Fills, Vec<Color32>) {
    let _root = crate::reactive::RootScope::new();
    let (document, [control]) = toolbar_of(|| [built()]);
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    harness.settle();
    // The last is a split button's arrow.
    let presses = harness.document().focusables_within(control);
    let bounds = harness.rect(*presses.last().expect("the control can take the focus"));
    let at = bounds.center();
    let sheet = |harness: &Harness| harness.document().find_test_id("sheet.handle").is_some();
    let rest = fills(&harness.frame(Vec::new()), bounds);

    harness.touch(TouchPhase::Start, at);
    let mut seen = vec![fills(&harness.touch(TouchPhase::End, at), bounds)];
    seen.extend(until_settled(&mut harness, bounds));
    assert!(sheet(&harness), "a tap opens a sheet");
    harness.key(Key::Escape, Modifiers::NONE);
    seen.extend(until_settled(&mut harness, bounds));
    assert!(!sheet(&harness), "Escape closes it");

    harness.click(at);
    harness.hover(pos2(5.0, TALL_VIEWPORT.y - 5.0));
    harness.settle();
    assert!(!sheet(&harness), "a click opens it beside the control");
    (rest, seen, fills(&harness.frame(Vec::new()), bounds))
}

fn items() -> Children<unstyled::MenuItem> {
    view! {
        <unstyled::MenuItem label="Copy" />
        <unstyled::MenuItem label="Paste" />
    }
}

#[test]
fn a_button_is_not_held_under_the_sheet_it_opened() {
    let buttons: [(&str, fn() -> NodeId); 4] = [
        ("a menu's", || {
            view! {
                <Button label="Actions" menu={items()} />
            }
        }),
        ("a popover's", || {
            view! {
                <Button label="About">
                    <styled::Text>"All about it"</styled::Text>
                </Button>
            }
        }),
        ("a split one's", || {
            view! {
                <Button label="Run" menu={items()} on_click={|| {}} />
            }
        }),
        ("one in a bar in pieces", || {
            view! {
                <AtPlace place=Place::Title>||
                    <Button label="Actions" menu={items()} />
                </AtPlace>
            }
        }),
    ];
    for (which, button) in buttons {
        let (rest, seen, beside) = opened(button);
        for (frame, fills) in seen.iter().enumerate() {
            assert_eq!(*fills, rest, "{which} button, frame {frame} from the tap");
        }
        assert_ne!(beside, rest, "{which} button is held beside what it opened");
    }

    let (rest, seen, _) = opened(|| {
        view! {
            <Select
                options={view! {
                    <unstyled::ChoiceItem value="One" label="One" />
                    <unstyled::ChoiceItem value="Two" label="Two" />
                }}
                selected={Some("One")}
            />
        }
    });
    assert!(
        seen.iter().all(|fills| *fills == rest),
        "a select: {seen:?}"
    );
}
