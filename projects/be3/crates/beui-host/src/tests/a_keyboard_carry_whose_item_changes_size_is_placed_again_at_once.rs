use super::*;
use crate::drag::{Carry, free};
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::use_drop_site;

#[test]
fn a_keyboard_carry_whose_item_changes_size_is_placed_again_at_once() {
    let _root = RootScope::new();
    let wide = create_signal(100.0_f32);
    let document = build_node(move || {
        let area = NodeRef::new();
        use_drop_site(
            Func::new(|_: u32| true),
            Func::new(move |_: u32| free(area, |_| ())),
            Callback::new(|_: (u32, ())| {}),
        );
        let drag_source =
            beui::styled::DragSource::new(Func::new(|_: PointerPress| Some(Carry::new(7_u32))))
                .drag(beui::styled::Drag::new())
                .focusable(true)
                .build();
        view! {
            <Frame @node_ref=&area>
                <List spacing=0.0 align=Align::Start>
                    <Frame height=100.0 />
                    <Interactive
                        @node_ref={&drag_source.node()}
                        presses={drag_source.presses()}
                        every_sample={drag_source.every_sample()}
                        on_pointer={drag_source.on_pointer()}
                        takes={drag_source.takes_none()}
                        on_key={drag_source.keys()}
                        focusable=true
                    >
                        <beui::styled::CarryFace carried={drag_source.clone()}>
                            <Frame
                                width={wide}
                                height=40.0
                                fill=Color32::from_rgb(200, 30, 30)
                            />
                        </beui::styled::CarryFace>
                    </Interactive>
                </List>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Space, Modifiers::NONE);
    harness.key(Key::ArrowRight, Modifiers::SHIFT);
    harness.settle();
    let drawn = |harness: &mut Harness| -> Rect {
        let red = Color32::from_rgb(200, 30, 30);
        harness
            .frame(Vec::new())
            .main()
            .shapes()
            .iter()
            .find_map(|shape| match shape {
                crate::painter::Shape::Rect { rect, fill, .. } if *fill == red => Some(*rect),
                _ => None,
            })
            .expect("the carried item is drawn")
    };
    let before = drawn(&mut harness);
    assert_eq!(before.width(), 100.0);
    assert!(before.left() > 0.0, "it is carried: {before:?}");

    wide.set(60.0);
    harness.settle();
    let after = drawn(&mut harness);
    assert_eq!(after.width(), 60.0);
    assert_eq!(
        after.center(),
        before.center(),
        "held by its middle, with no key or pointer moved since"
    );
}
