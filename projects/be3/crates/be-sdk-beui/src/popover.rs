use be_sdk_api::{ChildLayer, ChildMode};
use beui::reactive::*;
use beui::styled::*;
use beui::unstyled;
use beui::unstyled::{LayerPolicy, use_overlay_presence};
use beui::{Dismiss, NodeId, OverlayAnchor, Placement, Pos2, Rect, Vec2};

use crate::editor::state;
use crate::{ChildState, Editor, PickAnchor, Subregion, SubregionContent};

#[derive(Clone, Copy)]
pub(crate) struct PopoverWindow {
    pub(crate) shown_in: Memo<Option<beui::WindowId>>,
    pub(crate) in_sight: Memo<Vec<beui::WindowId>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Face {
    Bare,
    Card,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    Anchored,
    Sheet,
}

#[component]
pub(crate) fn ChildPopover(
    editor: Editor,
    content: SubregionContent,
    anchor: PickAnchor,
    shown: Shown,
    face: Memo<Face>,
    size: Memo<Vec2>,
    sized: Prop<bool>,
    /// Closed, it is out of sight and holds neither the focus nor keys, and its child goes on until
    /// what placed it takes it away.
    #[prop(default = true)]
    open: Prop<bool>,
    testing: &'static str,
    on_state: Callback<ChildState>,
    on_dismiss: Callback<()>,
) -> NodeId {
    // The sheet it was asked in stands until its own shows in that one's place.
    let standing = StoredCell::new(match shown {
        Shown::Sheet => stand_sheet(),
        Shown::Anchored => None,
    });
    // The two change places in one painting of this document's, or the higher of them would show
    // behind the other.
    let waits = create_signal(standing.get().is_some());
    let stood = Callback::new(move |()| {
        if let Some(standing) = standing.take() {
            standing.vanish.call(());
        }
    });
    on_cleanup(move || stood.call(()));
    let stands = standing
        .get()
        .map_or(0, |standing| standing.height.round() as u32);
    let ready = create_memo(move || match shown {
        Shown::Sheet => !waits.get(),
        Shown::Anchored => sized.get(),
    });
    let asked_in = match anchor {
        PickAnchor::Node(node) => node.try_get().map(window_of),
        PickAnchor::Control(control) => Some(control.window),
        PickAnchor::Centre | PickAnchor::Rect(_) | PickAnchor::Point(_) => None,
    };
    // An editor whose dock is joined in another is in sight only in its tabs, and what it opens
    // itself is centred over them all.
    let tabs = use_context::<PopoverWindow>();
    let tab = match asked_in {
        Some(_) => None,
        None => tabs.and_then(|tabs| tabs.shown_in.get_untracked()),
    };
    let over_all = tab.is_some();
    let window = asked_in.or(tab).or_else(|| state(editor).content_window());
    // Nobody sees it once its page is out of sight, as when what was picked in it opens over
    // that on a phone. The page hears nothing of its children then, not that this one is done, and
    // would show it open again as it comes back, keeping the keyboard to itself meanwhile. A picker
    // that is making a block then answers only as the page comes back; if the page closes first, the
    // block stays where it was made.
    let paused = paused();
    let in_sight = move || {
        tabs.zip(window)
            .is_some_and(|(tabs, window)| tabs.in_sight.with(|seen| seen.contains(&window)))
    };
    let in_tab = untrack(in_sight);
    create_effect(move || {
        if (in_tab && !in_sight()) || paused.is_some_and(|paused| paused.get()) {
            on_dismiss.call(());
        }
    });
    let open = open.memo();
    let lingers = Callback::new(move |()| {
        if let Some(presence) = use_overlay_presence() {
            presence.linger_while(create_memo(|| true), NodeRef::new());
        }
    });
    let room = create_signal(None::<Vec2>);
    // Shown, the child's own sheet takes what closes it, and nothing once that slides out.
    let answers_itself = create_signal(false);
    let child = view! {
        <Subregion
            editor
            placed={Some(content)}
            fit={room}
            mode=ChildMode::Live
            layer=ChildLayer::Below
            opacity={move || match ready.get() {
                true => 1.0,
                false => 0.0,
            }}
            radius={move || match (shown, face.get()) {
                (Shown::Anchored, Face::Card) => Radius::Panel.px(),
                _ => 0.0,
            }}
            @test_id={testing}
            stands
            on_state={move |state: ChildState| {
                if state.said.intrinsic.is_some() || state.error.is_some() {
                    stood.call(());
                    waits.set(false);
                }
                answers_itself.set(state.said.intrinsic.is_some() && state.error.is_none());
                on_state.call(state)
            }}
        />
    };
    let inner = match shown {
        Shown::Anchored => view! {
            <AnchoredPopover
                window
                over_all
                anchor
                face
                child
                size
                ready
                room_out={room}
                open
                lingers
                on_dismiss
            />
        },
        Shown::Sheet => view! {
            <beui::unstyled::Overlay
                anchor={OverlayAnchor::Point(Pos2::ZERO)}
                placement={Placement::Edge(beui::layer::LayerEdge::Bottom)}
                policy=LayerPolicy::Pass
                dismissable={move || !answers_itself.get()}
                open
                on_dismiss={move |why: Dismiss| {
                    if matches!(why, Dismiss::Escape | Dismiss::Back) {
                        on_dismiss.call(());
                    }
                }}
            >|| {
                lingers.call(());
                view! {
                    <Frame width=Length::FILL height=Length::FILL>{child}</Frame>
                }
            }</beui::unstyled::Overlay>
        },
    };
    view! {
        <beui::unstyled::Overlay
            anchor={OverlayAnchor::Point(Pos2::ZERO)}
            placement=Placement::At
            policy=LayerPolicy::Inert
            contains_focus=false
            dismissable=false
            shown_in={window}
            open=true
            on_dismiss={|_: Dismiss| {}}
        >
            {inner}
        </beui::unstyled::Overlay>
    }
}

#[component]
fn AnchoredPopover(
    window: Option<beui::WindowId>,
    /// Whether its centre is that of all it may reach, not of its window alone.
    over_all: bool,
    anchor: PickAnchor,
    face: Memo<Face>,
    child: NodeId,
    size: Memo<Vec2>,
    ready: Memo<bool>,
    room_out: Signal<Option<Vec2>>,
    open: Memo<bool>,
    /// Has what it is placed in stay as it closes.
    lingers: Callback<()>,
    on_dismiss: Callback<()>,
) -> NodeId {
    let viewport = create_memo(move || {
        beui::native::try_with_document(|document| {
            window
                .and_then(|window| document.window_rect(window))
                .unwrap_or_else(|| document.viewport_rect())
        })
        .map_or(Rect::ZERO, |rect| {
            Rect::from_min_size(Pos2::ZERO, rect.size())
        })
    });
    let area = create_memo(move || {
        beui::native::try_with_document(|document| {
            document
                .layer_space(window.unwrap_or(beui::WindowId::MAIN))
                .map(|space| space.area())
        })
        .flatten()
        .unwrap_or_else(|| viewport.get())
    });
    let carded = create_memo(move || face.get() == Face::Card);
    let drawn = create_memo(move || carded.get() && ready.get());
    let placed = create_memo(move || {
        let placement = match carded.get() {
            true => Placement::CARD,
            false => Placement::BELOW_START,
        };
        match anchor {
            PickAnchor::Node(node) => (OverlayAnchor::Node(node), placement, carded.get()),
            PickAnchor::Rect(rect) => (OverlayAnchor::Rect(rect), placement, carded.get()),
            PickAnchor::Control(control) => (
                OverlayAnchor::Control(control.rect),
                placement,
                carded.get(),
            ),
            PickAnchor::Point(point) => {
                (OverlayAnchor::Point(point.get()), placement, carded.get())
            }
            PickAnchor::Centre => (
                OverlayAnchor::Rect(match over_all {
                    true => area.get(),
                    false => viewport.get(),
                }),
                Placement::CenterOn,
                false,
            ),
        }
    });
    let room = create_memo(move || {
        let area = area.get();
        let anchored = match anchor {
            PickAnchor::Node(node) => crate::editor::node_anchor(&node),
            PickAnchor::Rect(rect) => Some(rect),
            PickAnchor::Control(control) => Some(control.rect),
            PickAnchor::Point(point) => Some(Rect::from_min_size(point.get(), Vec2::ZERO)),
            PickAnchor::Centre => None,
        };
        // The card's room whichever face shows, so a child that turns into a card or back
        // keeps the size it was asked to fit.
        match anchored {
            Some(anchored) => beui::layer::room(area, anchored, Placement::CARD),
            None => area
                .shrink(f32::from(Placement::CARD.edge_margin()))
                .size()
                .max(Vec2::ZERO),
        }
    });
    create_effect(move || {
        let room = room.get();
        room_out.set(Some(room));
    });
    let shown = create_memo(move || size.get().min(room.get()).max(Vec2::ZERO));
    let width = create_memo(move || Size::Custom(shown.get().x));
    let height = create_memo(move || Size::Custom(shown.get().y));
    let at = create_memo(move || placed.get().0);
    let placement = create_memo(move || placed.get().1);
    let beak = create_memo(move || placed.get().2 && ready.get());
    let fill = move || match drawn.get() {
        true => ColorRole::Surface,
        false => ColorRole::None,
    };
    let border = move || drawn.get().then_some(Border::EDGE);
    // Every dismissal asks for it to close, and it goes away with what asked for it.
    // `Dismiss::WithParent` cannot come: the layer it hangs in
    // (`ChildPopover`'s inert holder) is never dismissed and closes only by going away.
    let open = Binding::new(
        move || open.get(),
        move |open: bool| {
            if !open {
                on_dismiss.call(());
            }
        },
    );
    view! {
        <unstyled::Popover open>||
            <List spacing=Space::None>
                <unstyled::PopoverPopup anchor={at} placement beak>|popup: PopupHandle| {
                    lingers.call(());
                    let pointer = popup.pointer;
                    view! {
                        <Frame @node_ref={&pointer.frame(BEAK)} fill border radius=Radius::Panel>
                            <unstyled::PopoverContent>
                                <Frame width height>{child}</Frame>
                            </unstyled::PopoverContent>
                        </Frame>
                    }
                }</unstyled::PopoverPopup>
            </List>
        </unstyled::Popover>
    }
}

const RENAME_SIZE: Vec2 = Vec2::new(392.0, 560.0);
const MENU_SIZE: Vec2 = Vec2::new(256.0, 320.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Rename(uuid::Uuid),
    HostMenu,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Popped {
    pub(crate) serial: u64,
    pub(crate) asked: Asked,
    pub(crate) anchor: PickAnchor,
    pub(crate) touch: bool,
}

#[component]
pub(crate) fn Popovers(editor: Editor) -> NodeId {
    let popped = state(editor).popped.read_only();
    view! {
        <Layers>
            <Keyed
                value={popped}
                key={|popped: &Popped| popped.serial}
                fallback=()
            >|popped: ReadSignal<Popped>|
                <PoppedChild editor popped={popped.get_untracked()} />
            </Keyed>
        </Layers>
    }
}

#[component]
fn PoppedChild(editor: Editor, popped: Popped) -> NodeId {
    let touch = popped.touch || crate::phone_layout().get_untracked();
    let (content, face, first, testing) = match popped.asked {
        Asked::Rename(block) => (
            SubregionContent::Rename(block),
            Face::Card,
            RENAME_SIZE,
            "rename.child",
        ),
        Asked::HostMenu => (
            SubregionContent::Host(be_sdk_api::HostPanel::Menu),
            Face::Bare,
            MENU_SIZE,
            "host-menu.child",
        ),
    };
    let size = create_signal(first);
    let serial = popped.serial;
    let on_state = Callback::new(move |child: ChildState| {
        if let Some(wanted) = child
            .said
            .intrinsic
            .filter(|size| size.x > 0.0 && size.y > 0.0)
        {
            size.set(wanted);
        }
        if child.answer.is_some() {
            state(editor).close_popped(serial);
        }
    });
    view! {
        <ChildPopover
            editor
            content
            anchor={popped.anchor}
            shown={match touch {
                true => Shown::Sheet,
                false => Shown::Anchored,
            }}
            face={create_memo(move || face)}
            size={create_memo(move || size.get())}
            sized=true
            testing
            on_state
            on_dismiss={move || state(editor).close_popped(serial)}
        />
    }
}
