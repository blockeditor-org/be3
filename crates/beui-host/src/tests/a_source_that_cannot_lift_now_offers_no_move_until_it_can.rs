use super::*;
use crate::drag::Carry;
use crate::primitives::List;
use crate::reactive::*;
use crate::styled::{CommandPalette, Frame, Size};
use crate::unstyled::CommandPaletteApi;
use crate::{KeyEvent, KeyPhase};

/// A source whose carry is none for now (`can_lift` off: a canvas with nothing selected)
/// offers no Move in the palette, and offers it once it can lift.
#[test]
fn a_source_that_cannot_lift_now_offers_no_move_until_it_can() {
    let _root = RootScope::new();
    let lifts = create_signal(false);
    let palette = NodeRef::new();
    let open = create_signal(false);
    let document = build_node(move || {
        on_key(
            KeyAt::Root,
            KeyPhase::Capture,
            KeyReveal::Focus,
            move |event: KeyEvent| {
                let wanted = event.press().is_some_and(|press| {
                    press.pressed
                        && press.key == Key::P
                        && press.modifiers.ctrl
                        && press.modifiers.shift
                });
                if wanted {
                    open.set(true);
                }
                wanted
            },
        );
        let drag_source = beui::styled::DragSource::new(Func::new(move |_: PointerPress| {
            lifts.get_untracked().then(|| Carry::new(7_u32))
        }))
        .drag(beui::styled::Drag::new())
        .focusable(true)
        .can_lift(lifts)
        .build();
        view! {
            <List spacing=0.0>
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
                        <Frame width={Size::Custom(60.0)} height={Size::Custom(40.0)} />
                    </beui::styled::CarryFace>
                </Interactive>
                <CommandPalette @node_ref=&palette open />
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.key(Key::Tab, Modifiers::NONE);
    harness.frame(Vec::new());
    let shift_ctrl = Modifiers {
        ctrl: true,
        shift: true,
        ..Modifiers::NONE
    };
    let shown = |harness: &mut Harness| {
        harness.key(Key::P, shift_ctrl);
        harness.frame(Vec::new());
        let shown = harness
            .document()
            .api::<CommandPaletteApi>(palette.get())
            .shown();
        open.set(false);
        harness.frame(Vec::new());
        shown
    };

    let before = shown(&mut harness);
    assert!(
        !before.iter().any(|action| action == "drag.move"),
        "while it cannot lift, the palette offers no Move: {before:?}"
    );

    lifts.set(true);
    harness.frame(Vec::new());
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(
        Key::Tab,
        Modifiers {
            shift: true,
            ..Modifiers::NONE
        },
    );
    harness.frame(Vec::new());
    let after = shown(&mut harness);
    assert!(
        after.iter().any(|action| action == "drag.move"),
        "once it can, the palette offers Move: {after:?}"
    );
}
