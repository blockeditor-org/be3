use super::*;
use crate::reactive::*;
use crate::styled::{BackSlide, Button};
use beui::BackGesture;

/// Neither it, nor through it what it still covers.
#[test]
fn a_page_on_its_way_out_is_not_pressed_nor_read() {
    let _root = RootScope::new();
    let (over, beneath) = (create_signal(0), create_signal(0));
    let document = build_node(move || {
        view! {
            <BackSlide
                behind={move || view! {
                    <Button label="Beneath" on_click={move || beneath.update(|n| *n += 1)} />
                }}
            >
                <Button label="Over" @test_id="over" on_click={move || over.update(|n| *n += 1)} />
            </BackSlide>
        }
    });
    let mut harness = Harness::sized(document, vec2(390.0, 600.0));
    harness.settle();
    harness.tap_on("over");
    assert_eq!(over.get_untracked(), 1, "at rest it is pressed");

    harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    harness.frame(Vec::new());
    assert!(harness.top_of("over").is_some(), "it slides");
    harness.tap_on("over");
    assert_eq!((over.get_untracked(), beneath.get_untracked()), (1, 0));
    let over = harness.find("over");
    assert!(harness.document().is_in_inert(over));
}
