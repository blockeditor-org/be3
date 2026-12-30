use super::*;
use crate::EditorExt;
use be_sdk_api::{AnchorSpace, HostTransform};
use beui::reactive::*;

#[beui::reactive::component]
fn PickBody(editor: crate::Editor) -> beui::NodeId {
    use beui::styled::*;
    let new = Action::new("new", "New", move || {
        let filter = be_sdk::BlockFilter::default();
        editor.pick_block(filter, crate::PickAnchor::of_action(editor), |_| ());
    })
    .pin(Pin::Icon)
    .detached();
    beui::dock::dock_menu(create_memo(move || vec![MenuNode::action(&new)]));
    view! {
        <Text>"What there is."</Text>
    }
}

struct PickRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for PickRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use beui::dock::{DockPane, DockTab, Docking, DockingLayout};
        let layout = DockingLayout::<u64>::new();
        view! {
            <beui::styled::Root>
                <Docking layout>
                    <DockPane id="tabs">
                        <DockTab id=2u64 title="Two">
                            <PickBody editor />
                        </DockTab>
                    </DockPane>
                </Docking>
            </beui::styled::Root>
        }
    }
}

/// A picker opened by a tool of its tab's bar, which the host draws, hangs from that tool, which it
/// says is what opens and closes it, and the tool pressed again closes it.
#[test]
fn what_a_control_of_the_host_opens_hangs_from_it_and_closes_as_it_is_pressed_again() {
    let mut session = session::<PickRoot>(Uuid::new_v4());
    let space = AnchorSpace {
        to_host: HostTransform {
            origin: be_sdk_api::Pos2::new(100.0, 60.0),
            scale: be_sdk_api::Vec2::new(1.0, 1.0),
        },
        bounds: Rect::from_min_max(be_sdk_api::Pos2::ZERO, be_sdk_api::Pos2::new(1200.0, 800.0)),
        insets: Default::default(),
    };
    let place = |session: &mut EditorSession, shown: &[(View, u64)]| {
        let (placements, requests): (Vec<_>, Vec<_>) = shown
            .iter()
            .map(|(view, screen)| {
                let (placement, mut request) = dock_screen(*view, *screen, true);
                request.anchor_space = Some(space);
                (placement, request)
            })
            .unzip();
        session.place(&placements, &requests);
    };
    place(&mut session, &[(View::MAIN, 0)]);
    session.frame(&[ViewId::MAIN]);
    session
        .host()
        .receive_dock_updates(vec![hosted_tabs(&[2], &[2], Some(2))]);
    let shown = [(View::MAIN, 0), (View::dock(ViewId(2)), 1)];
    place(&mut session, &shown);
    session.frame(&[ViewId::MAIN, ViewId(2)]);
    session.frame(&[ViewId::MAIN, ViewId(2)]);

    let views = [ViewId::MAIN, ViewId(2)];
    let triggers = |session: &mut EditorSession| {
        session.frame(&views);
        let frames = session.frame(&views);
        let hung = frames[1].anchored.iter();
        hung.map(|hung| hung.placement.trigger).collect::<Vec<_>>()
    };
    let tool = Rect::from_min_size(
        be_sdk_api::Pos2::new(300.0, 30.0),
        be_sdk_api::Vec2::new(28.0, 28.0),
    );
    session.run_action(ViewId(2), "new".to_owned(), Some(tool));
    assert_eq!(triggers(&mut session), [Some(tool)]);
    let moved = tool.translate(be_sdk_api::Vec2::new(-20.0, 0.0));
    session.run_action(ViewId(2), "new".to_owned(), Some(moved));
    assert_eq!(
        triggers(&mut session),
        [],
        "also as the bar has moved it meanwhile"
    );

    session.run_action(ViewId(2), "new".to_owned(), None);
    assert_eq!(
        triggers(&mut session),
        [None],
        "run by its keys, from no control"
    );
}
