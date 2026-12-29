use super::*;
use be_sdk_api::{DockAlign, DockBarEdge, DockBarPlacement, DockEdge, DockMessage};
use beui::Direction;

/// Shows the editor and its bar's view `bar`, that `size` big.
fn show(session: &mut EditorSession, bar: u64, size: (u32, u32)) {
    let (main, main_request) = dock_screen(View::MAIN, 0, true);
    let (mut placement, mut request) = dock_screen(View::dock(ViewId(bar)), 1, true);
    (placement.width, placement.height) = size;
    let metrics = &mut request.metrics;
    metrics.logical = be_sdk_api::Vec2::new(size.0 as f32, size.1 as f32);
    (metrics.pixel_width, metrics.pixel_height) = size;
    session.place(&[main, placement], &[main_request, request]);
    let views = [ViewId::MAIN, ViewId(bar)];
    session.frame(&views);
    session.frame(&views);
}

fn declared_bar(session: &mut EditorSession) -> be_sdk_api::DockBar {
    let declared = dock_messages(session)
        .into_iter()
        .filter_map(|message| match message {
            DockMessage::Declare(declare) => declare.declaration,
            _ => None,
        });
    let last = declared.last().expect("the editor declares its dock");
    last.bars.into_iter().next().expect("it has a bar")
}

/// The root gives a bar's view its turned size once the editor says how large that is, and shows the
/// view as it was until it is drawn so: the editor says it at once, and turns the bar with its view.
#[test]
fn a_docked_editors_bar_is_laid_out_turned_once_its_view_is() {
    let mut session = barred_session();
    show_docked(&mut session, &[(View::MAIN, 0)], true);
    let bar = declared_bar(&mut session).tab.tab;
    let put = |session: &mut EditorSession, edge| {
        let align = DockAlign::Center;
        let placement = DockBarPlacement::Over(DockBarEdge { edge, align });
        let update = hosted_stage(bar, Some(1), placement);
        session.host().receive_dock_updates(vec![update]);
    };
    put(&mut session, DockEdge::Top);
    show(&mut session, bar, (120, 24));
    show(&mut session, bar, (120, 24));
    let control = BAR.get().expect("the bar's body is built");
    assert_eq!(control.direction(), Direction::Horizontal);

    put(&mut session, DockEdge::Right);
    show(&mut session, bar, (120, 24));
    assert_eq!(control.direction(), Direction::Horizontal);
    let declared = declared_bar(&mut session);
    assert!(declared.vertical);
    assert_eq!((declared.size.x, declared.size.y), (24.0, 120.0));

    show(&mut session, bar, (24, 120));
    assert_eq!(control.direction(), Direction::Vertical);
}
