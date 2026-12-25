use super::*;

/// What another editor drags over one that closes meanwhile is over nothing here from then on,
/// and the next thing dragged in is carried as the first was.
#[test]
fn a_carry_over_an_editor_that_closes_is_put_down() {
    let mut document = be_sdk_beui_platform_api::runtime().build(Box::new(|| {
        view! {
            <Root>
                <Frame />
            </Root>
        }
    }));
    let mut drags = Drags::of(&mut document, Views::default(), |_| None);
    let (closing, open) = (EditorInstanceId(1), EditorInstanceId(2));
    let over = DragOver {
        view: ViewId::MAIN,
        pos: Pos2::ZERO,
        items: Some(Vec::new()),
        action: DropAction::Move,
        dropped: false,
        own: false,
    };
    let at = DragPoint::at(Pos2::ZERO, Modifiers::NONE).in_window(WindowId::NOWHERE);
    let arrive = |drags: &mut Drags, document: &mut Document, instance| {
        beui::native::with_reactive_scope(document, || {
            drags.over(instance, &over, at);
        });
        let (_, carry, _) = drags.arrived.as_ref().expect("it is carried here");
        *carry
    };
    let carried = arrive(&mut drags, &mut document, closing);
    drags.let_go_of_closed(&mut document, |_| true);
    let holds = |document: &mut Document, carry| {
        beui::native::with_reactive_scope(document, || drag_board().holds(carry))
    };
    assert!(holds(&mut document, carried));

    drags.let_go_of_closed(&mut document, |instance| instance == open);
    assert!(drags.arrived.is_none());
    assert!(!holds(&mut document, carried));
    let next = arrive(&mut drags, &mut document, open);
    assert!(holds(&mut document, next));
}
