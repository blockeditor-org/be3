use beui_components_styled::button::Button;
use beui_components_styled::frame::{Border, ColorRole, Frame as PanelFrame, Radius};
use beui_components_styled::list::List as PanelList;
use beui_components_styled::material::{BarCorners, BarEnds, Material, Pane, provide_over_page};
use beui_components_styled::place::{AtPlace, Place, TOOL_GAP, TOOLS_END};
use beui_components_styled::scroll::Scroll;
use beui_components_styled::text::provide_on_glass;
use beui_components_styled::tokens::{CornerSet, Padding, Space};
use beui_components_styled::toolbar::Toolbar;
use beui_components_unstyled::menu::MenuNodes;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::{ICON_GRIP_HORIZONTAL, ICON_GRIP_VERTICAL};
use beui_view::types::{Direction, FingerClaim, PointerPress};

use crate::{DockBarControl, use_dock_bar};

/// The standard panel a tab's body is in a dock with a stage: a `Scroll` filling it, and padding
/// inside that, around the content. Its colour is the dock's, one with its tab's.
#[component]
pub(crate) fn DockPanel(content: BuildFn<NodeId>) -> NodeId {
    view! {
        <Scroll>
            <PanelFrame padding=Space::Lg>{content.call()}</PanelFrame>
        </Scroll>
    }
}

/// The fill of a bar beside its dock, and of the band beui-dock-host lays such bars in.
pub const BAND_FILL: ColorRole = ColorRole::Surface;
/// How far inside its pane's edges a tab's content lies, but along the dock's own.
pub const PLATE_EDGE: Space = Space::Xs2;

/// The surface of a dock's bar, around a [`Toolbar`] of its `children`: raised and rounded where
/// it floats over its page, flat in a band beside it. Over the page of a dock that shows one tab at
/// a time it is made as that dock's own bar is: of pieces, one for each of its buttons. Offered less than it needs, it lets `.shrink(..)`
/// children narrow (through `least_length`) before it scrolls.
#[component]
pub fn DockBarSurface(
    /// What its tools are for.
    label: Prop<String>,
    #[prop(default = Space::Xs2)] spacing: Prop<Space>,
    #[prop(children)] children: Build<Children<ListItem>>,
) -> NodeId {
    let bar = use_dock_bar();
    let surface = bar.map_or_else(NodeRef::new, |bar| bar.surface());
    let direction = create_memo(move || bar.map_or(Direction::Horizontal, |bar| bar.direction()));
    let band = create_memo(move || bar.is_some_and(|bar| !bar.floats()));
    let pieces = create_memo(move || bar.is_some_and(|bar| bar.over_stacked()));
    let material = create_memo(move || match pieces.get() {
        true => Material::Chrome,
        false => Material::None,
    });
    provide_on_glass(move || pieces.get());
    provide_over_page(move || pieces.get());
    let ends = BarEnds::new(direction, pieces);
    provide_context(ends);
    let place = create_memo(move || match pieces.get() {
        true => Place::Tools(direction.get()),
        false => Place::Page,
    });
    let fill = create_memo(move || match band.get() {
        true => BAND_FILL,
        false => ColorRole::Control,
    });
    let border = create_memo(move || (!band.get()).then_some(Border::DEFAULT));
    let radius = create_memo(move || match band.get() {
        true => Radius::None,
        false => Radius::Full,
    });
    // The first and last tools stand further in than the rest of the bar's edge, clear of the
    // curve its ends are cut to. A piece goes from edge to edge, and to the end it is at.
    let taken = ends.taken();
    let padding = create_memo(move || {
        let across = match pieces.get() {
            true => Space::None,
            false => Space::Xs,
        };
        let end = |taken: bool| if taken { Space::None } else { TOOLS_END };
        let taken = taken.get();
        match (band.get(), direction.get()) {
            (true, _) => Padding::all(Space::Xs),
            (false, Direction::Horizontal) => {
                Padding::new(end(taken.top_left), across, end(taken.top_right), across)
            }
            (false, Direction::Vertical) => {
                Padding::new(across, end(taken.top_left), across, end(taken.bottom_left))
            }
        }
    });
    let spacing = create_memo(move || match pieces.get() {
        true => Space::Custom((spacing.get().px() - TOOL_GAP.px()).max(0.0)),
        false => spacing.get(),
    });
    view! {
        <Interactive @node_ref=&surface press_focus=false>
            <Pane material fill border radius corners=CornerSet::ALL>
                <PanelList direction={direction} spacing=Space::None>
                    <ListItem shrink=1.0>
                        <Scroll direction={direction} fit=true>
                            <ListItem shrink=1.0>
                                <PanelFrame padding={padding}>
                                    <AtPlace place pieces=true>|| {
                                        let tools = view! {
                                            <Toolbar
                                                label
                                                direction={direction}
                                                spacing
                                                children
                                            />
                                        };
                                        ends.around(tools);
                                        tools
                                    }</AtPlace>
                                </PanelFrame>
                            </ListItem>
                        </Scroll>
                    </ListItem>
                </PanelList>
            </Pane>
        </Interactive>
    }
}

/// What a bar is carried by, a finger's drag of it too, which scrolls the bar anywhere else on it.
/// A press opens the bar's menu.
#[component]
pub fn DockBarGrip(control: Option<DockBarControl>) -> NodeId {
    let Some(control) = control.or_else(use_dock_bar) else {
        return view! {
            <Frame />
        };
    };
    let pressed = StoredCell::new(None::<PointerPress>);
    let moved = StoredCell::new(false);
    let menu = control.menu();
    let open = create_signal(false);
    // A bar that empties in the hand takes its grip away, which then never hears the release.
    on_cleanup(move || control.end_move(true));
    // A local bar lifts onto the drag board, so the dock's bands and the keys reach it; a
    // hosted one, or one the dock moves another way, goes on as `on_drag`.
    let drag = Func::new(move |press: PointerPress| {
        let carry = control.carry(pressed.get().unwrap_or(press));
        if carry.is_some() {
            moved.set(true);
        }
        carry
    });
    let press = beui_components_unstyled::Press::new().on_press(move |press: PointerPress| {
        pressed.set(Some(press));
        moved.set(false);
    });
    let drag_source = beui_components_unstyled::DragSource::new(drag)
        .drag(
            beui_components_unstyled::Drag::new()
                .on_drag(move |press: PointerPress| {
                    let Some(down) = pressed.get() else {
                        return;
                    };
                    // The core drags a press only once it has moved the drag threshold: the
                    // move begins where it was pressed.
                    if !moved.replace(true) {
                        control.begin_move(down);
                    }
                    control.begin_move(press);
                })
                .on_drag_end(move |end: beui_components_unstyled::DragEnd| {
                    control.end_move(end.cancelled);
                })
                .press(press.on_pressed_change(move |active: bool| {
                    if !active {
                        pressed.set(None);
                        moved.set(false);
                    }
                })),
        )
        .build();
    // Inside what lifts it, it can't tell where in the bar it is.
    let piece = create_signal(None::<NodeId>);
    if let Some(ends) = use_context::<BarEnds>() {
        provide_context(BarCorners(Radius::Full, ends.corners(piece.read_only())));
    }
    let grip = view! {
        <Interactive
            @node_ref={&drag_source.node()}
            presses={drag_source.presses()}
            every_sample={drag_source.every_sample()}
            on_pointer={drag_source.on_pointer()}
            takes={drag_source.takes(FingerClaim::all())}
            cursor=beui_view::types::CursorIcon::Grab
        >
            <beui_components_unstyled::CarryFace carried={drag_source.clone()}>
                <Button
                    @test_id={format!("dock.bar.{}.grip", control.bar().value())}
                    label="Move toolbar"
                    glyph={move || {
                        Some(match control.direction() {
                            Direction::Horizontal => ICON_GRIP_VERTICAL,
                            Direction::Vertical => ICON_GRIP_HORIZONTAL,
                        })
                    }}
                    icon_only=true
                    open
                    on_click={move || {
                        if !moved.get() {
                            open.update(|open| *open = !*open);
                        }
                    }}
                    menu={view! {
                        <MenuNodes nodes={menu} test_prefix={"grip".to_owned()} />
                    }}
                />
            </beui_components_unstyled::CarryFace>
        </Interactive>
    };
    piece.set(Some(grip));
    grip
}
