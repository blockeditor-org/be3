use beui_components_styled::button::{Button, slab_row};
use beui_components_styled::frame::{Border, ColorRole, Frame as PanelFrame, Radius};
use beui_components_styled::list::List as PanelList;
use beui_components_styled::material::{Material, Pane, provide_over_page};
use beui_components_styled::place::{AtPlace, Place};
use beui_components_styled::scroll::Scroll;
use beui_components_styled::text::provide_on_glass;
use beui_components_styled::tokens::{CornerSet, Padding, Space};
use beui_components_styled::toolbar::Toolbar;
use beui_components_unstyled::menu::MenuNodes;
use beui_view::measure::window_rect;
use beui_view::nodes::TreeNode;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::{ICON_GRIP_HORIZONTAL, ICON_GRIP_VERTICAL};
use beui_view::types::{
    Align, Align2, Direction, FingerClaim, PointerInput, PointerPress, PointerStage, Pos2, Rect,
    pos2, vec2,
};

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
/// How far from a bar's rounded ends what is no piece of it stands, clear of the curve.
const BAR_END: Space = Space::Md;
/// How far from the pieces beside it, or a bar's round end, what is no piece of the bar stands: a
/// field's corners would meet the curve where a tool's icon is well clear of it.
const INSET: Space = Space::Lg;

/// What lies between the tools of the bar around, for those in a line of their own.
#[derive(Clone, Copy)]
struct Spacing(Memo<Space>);

/// The surface of a dock's bar, around a [`Toolbar`] of its `children`: raised and rounded where
/// it floats over its page, flat in a band beside it. Over the page of a dock that shows one tab at
/// a time it is made as that dock's own bar is: of pieces, one for each of its buttons, that it cuts to its round ends. What is no button
/// is in a [`DockBarInset`]. Offered less than it needs, it lets `.shrink(..)`
/// children narrow (through `least_length`) before it scrolls, with no scroll bar: that would lie over
/// its tools, the last of which is cut where there is more. Pressing that one brings it in whole.
#[component]
pub fn DockBarSurface(
    /// What its tools are for.
    label: Prop<String>,
    #[prop(default = Space::Xs2)] spacing: Prop<Space>,
    #[prop(children)] children: Build<Children<ListItem>>,
) -> NodeId {
    let slab = slab_row();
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
    let place = create_memo(move || match pieces.get() {
        true => Place::Slab(direction.get()),
        false => Place::Page,
    });
    let fill = create_memo(move || match band.get() {
        true => BAND_FILL,
        false => ColorRole::Control,
    });
    let border = create_memo(move || (!band.get()).then_some(Border::DEFAULT));
    // Its ends keep the curve of a bar as wide as one tool where it holds something wider.
    let radius = create_memo(move || match (band.get(), pieces.get()) {
        (true, _) => Radius::None,
        (false, true) => Radius::Custom(slab.get().px() / 2.0),
        (false, false) => Radius::Full,
    });
    // The first and last tools stand further in than the rest of the bar's edge, clear of the
    // curve its ends are cut to. Pieces fill it.
    let padding = create_memo(move || match (band.get(), direction.get()) {
        _ if pieces.get() => Padding::ZERO,
        (true, _) => Padding::all(Space::Xs),
        (false, Direction::Horizontal) => Padding::symmetric(BAR_END, Space::Xs),
        (false, Direction::Vertical) => Padding::symmetric(Space::Xs, BAR_END),
    });
    // Nothing, where they are pieces of it.
    let spacing = create_memo(move || match pieces.get() {
        true => Space::None,
        false => spacing.get(),
    });
    provide_context(Spacing(spacing));
    view! {
        <Interactive
            @node_ref=&surface
            press_focus=false
            on_pointer={reveal_cut(surface, direction)}
        >
            <Pane material fill border radius corners=CornerSet::ALL clip={pieces}>
                <PanelList direction={direction} spacing=Space::None>
                    <ListItem shrink=1.0>
                        <Scroll direction={direction} fit=true bar=false>
                            <ListItem shrink=1.0>
                                <PanelFrame padding={padding}>
                                    <AtPlace place pieces=true>||
                                        <Toolbar label direction={direction} spacing children />
                                    </AtPlace>
                                </PanelFrame>
                            </ListItem>
                        </Scroll>
                    </ListItem>
                </PanelList>
            </Pane>
        </Interactive>
    }
}

/// Brings a tool that the bar cuts off into it whole once it has been pressed, and some of the one
/// after it, so a mouse that has no wheel gets to them all. A finger scrolls the bar.
fn reveal_cut(bar: NodeRef, direction: Memo<Direction>) -> Callback<PointerInput, bool> {
    let pressed = StoredCell::new(None::<NodeId>);
    let at = move |pos: Pos2| {
        let tools = bar.try_get()?.focusables_within();
        // The innermost: the scroll they are in takes the focus as well, as it overflows.
        tools
            .into_iter()
            .rfind(|tool| window_rect(*tool).is_some_and(|rect| rect.contains(pos)))
    };
    Callback::new(move |input: PointerInput| {
        match input.stage {
            PointerStage::Down if !input.pointer.is_touch() => pressed.set(at(input.pos)),
            PointerStage::Up => {
                let tool = pressed.replace(None).filter(|_| input.inside);
                let direction = direction.get_untracked();
                let part = tool.and_then(|tool| {
                    let shown = window_rect(bar.try_get()?)?;
                    Some((tool, whole(window_rect(tool)?, shown, direction)?))
                });
                if let Some((tool, part)) = part {
                    tool.reveal_part(part);
                }
            }
            PointerStage::Cancel => pressed.set(None),
            _ => {}
        }
        false
    })
}

/// The part of a tool to show, in fractions of its size, where `shown` cuts it: all of it, and as
/// much beside it as shows that the bar goes on.
fn whole(tool: Rect, shown: Rect, direction: Direction) -> Option<Rect> {
    let (before, after) = (shown.min - tool.min, tool.max - shown.max);
    let cut = direction.main(before) > 0.5 || direction.main(after) > 0.5;
    let more = vec2(0.5, 0.5);
    cut.then(|| Rect::from_min_max(Pos2::ZERO - more, pos2(1.0, 1.0) + more))
}

/// Tools of a [`DockBarSurface`] that come and go together, in a line of their own that goes the way
/// the bar does. Where its tools are pieces these are too, from one side of it to the other.
#[component]
pub fn DockBarTools(#[prop(children)] children: Build<Children<ListItem>>) -> NodeId {
    let bar = use_dock_bar();
    let direction = create_memo(move || bar.map_or(Direction::Horizontal, |bar| bar.direction()));
    let align = create_memo(move || match bar.is_some_and(|bar| bar.over_stacked()) {
        true => Align::Stretch,
        false => Align::Center,
    });
    let spacing = use_context::<Spacing>().map_or(Prop::Static(Space::Xs2), |Spacing(spacing)| {
        spacing.into_prop()
    });
    view! {
        <PanelList direction align spacing>{children.call()}</PanelList>
    }
}

/// What is no button in a [`DockBarSurface`], such as a text or a field: clear of the buttons beside it
/// where they are pieces of that bar, and of an upright one's sides.
#[component]
pub fn DockBarInset(children: Child) -> NodeId {
    let bar = use_dock_bar();
    let padding = create_memo(move || {
        let Some(bar) = bar.filter(|bar| bar.over_stacked()) else {
            return Padding::ZERO;
        };
        match bar.direction() {
            Direction::Horizontal => Padding::horizontal(INSET),
            Direction::Vertical => Padding::symmetric(Space::Xs, INSET),
        }
    });
    view! {
        <PanelFrame padding align={Align2::new(Align::Stretch, Align::Center)}>
            {children}
        </PanelFrame>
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
    view! {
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
    }
}
