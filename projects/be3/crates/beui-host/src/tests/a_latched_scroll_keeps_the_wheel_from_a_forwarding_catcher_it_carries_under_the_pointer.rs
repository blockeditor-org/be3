use super::*;
use crate::ForwardedInput;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::Scroll;

#[test]
fn a_latched_scroll_keeps_the_wheel_from_a_forwarding_catcher_it_carries_under_the_pointer() {
    use beui::input::PointerPhase;
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let forwarded = create_signal(0_usize);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <Scroll @node_ref=&scroll style={plain_scroll()}>
                        <Frame height=60.0 />
                        <Interactive
                            on_forward={move |input: ForwardedInput| {
                                let wheels = input
                                    .events
                                    .iter()
                                    .filter(|forwarded| matches!(
                                        forwarded,
                                        crate::Forwarded::Pointer { event, .. }
                                            if matches!(event.phase, PointerPhase::Scroll { .. })
                                    ))
                                    .count();
                                forwarded.update(|count| *count += wheels);
                            }}
                        >
                            <Frame height=200.0 />
                        </Interactive>
                        <Rows count=40 />
                    </Scroll>
                </ListItem>
            </List>
        }
    });
    let scroll = scroll.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let at = pos2(200.0, 50.0);

    harness.scroll_at(at, vec2(0.0, -20.0), Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(harness.document().scroll_offset(scroll), 20.0);
    assert_eq!(forwarded.get_untracked(), 0);

    harness.scroll_at(at, vec2(0.0, -20.0), Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(
        harness.document().scroll_offset(scroll),
        40.0,
        "the latched scroll takes the wheel over the catcher it carried under the pointer"
    );
    assert_eq!(
        forwarded.get_untracked(),
        0,
        "and the catcher is forwarded none of it"
    );

    harness.advance(WHEEL_LATCH_TIMEOUT);
    harness.scroll_at(at, vec2(0.0, -20.0), Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(harness.document().scroll_offset(scroll), 40.0);
    assert_eq!(
        forwarded.get_untracked(),
        1,
        "once the gesture rests, the catcher is forwarded the wheel"
    );
}
