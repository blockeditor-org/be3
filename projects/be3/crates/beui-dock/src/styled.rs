use beui_components_styled::button::Button;
use beui_components_styled::frame::{Border, ColorRole, Frame as PanelFrame, Radius};
use beui_components_styled::list::List as PanelList;
use beui_components_styled::scroll::Scroll;
use beui_components_styled::tokens::{Padding, Space};
use beui_components_styled::toolbar::Toolbar;
use beui_components_unstyled::menu::MenuNodes;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::{ICON_GRIP_HORIZONTAL, ICON_GRIP_VERTICAL};
use beui_view::types::{Direction, Extent, FingerClaim, PointerPress};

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

/// How round the ends of a floating bar that fills its edge are: half of what it is high around one
/// row of controls by touch, and no more where it holds several.
const FILLING_RADIUS: Radius = Radius::Custom(28.0);

/// Longer than any edge, which the edge a bar is at squeezes it to.
const LONGEST: f32 = 4096.0;

/// The face of a dock's bar around `children`: raised and rounded where it floats over its page, flat
/// in a band beside it.
#[component]
pub fn DockBarFrame(
    /// What it leaves around its content in a band.
    #[prop(default = Padding::all(Space::Xs))]
    padding: Padding,
    /// Whether what it holds is cut to it as it scrolls, and brings its own padding.
    #[prop(default = false)]
    bare: bool,
    /// Whether it is as long as the edge it is at, whatever it holds.
    #[prop(default = false)]
    fill: bool,
    children: Child,
) -> NodeId {
    let bar = use_dock_bar();
    let surface = bar.map_or_else(NodeRef::new, |bar| bar.surface());
    let band = create_memo(move || in_band(bar));
    let colour = create_memo(move || match band.get() {
        true => BAND_FILL,
        false => ColorRole::Control,
    });
    let border = create_memo(move || (!band.get()).then_some(Border::DEFAULT));
    let radius = create_memo(move || match (band.get(), fill) {
        (true, _) => Radius::None,
        (false, true) => FILLING_RADIUS,
        (false, false) => Radius::Full,
    });
    let around = bar_padding(bar, padding);
    let padding = create_memo(move || match bare {
        true => Padding::ZERO,
        false => around.get(),
    });
    let along = move |direction: Direction| {
        create_memo(move || {
            let runs = bar.map_or(Direction::Horizontal, |bar| bar.direction()) == direction;
            match fill && runs {
                true => Extent::at_most(LONGEST),
                false => Extent::INTRINSIC,
            }
        })
    };
    let (width, height) = (along(Direction::Horizontal), along(Direction::Vertical));
    view! {
        <Interactive @node_ref=&surface press_focus=false>
            <PanelFrame
                width={width}
                height={height}
                fill={colour}
                border={border}
                radius={radius}
                padding={padding}
            >
                {children}
            </PanelFrame>
        </Interactive>
    }
}

fn in_band(bar: Option<DockBarControl>) -> bool {
    bar.is_some_and(|bar| !bar.floats())
}

/// What `bar` leaves around its content, `band` in a band. Floating, the first and last tools stand
/// further in than the rest of its edge, clear of the curve its ends are cut to.
fn bar_padding(bar: Option<DockBarControl>, band: Padding) -> Memo<Padding> {
    create_memo(move || {
        let direction = bar.map_or(Direction::Horizontal, |bar| bar.direction());
        match (in_band(bar), direction) {
            (true, _) => band,
            (false, Direction::Horizontal) => Padding::symmetric(Space::Md, Space::Xs),
            (false, Direction::Vertical) => Padding::symmetric(Space::Xs, Space::Md),
        }
    })
}

/// The surface of a dock's bar (`DockBarFrame`), around a [`Toolbar`] of its `children`. Offered less
/// than it needs, it lets `.shrink(..)` children narrow (through `least_length`) before it scrolls.
#[component]
pub fn DockBarSurface(
    /// What its tools are for.
    label: Prop<String>,
    #[prop(default = Space::Xs2)] spacing: Prop<Space>,
    #[prop(children)] children: Build<Children<ListItem>>,
) -> NodeId {
    let bar = use_dock_bar();
    let direction = create_memo(move || bar.map_or(Direction::Horizontal, |bar| bar.direction()));
    let padding = bar_padding(bar, Padding::all(Space::Xs));
    view! {
        <DockBarFrame bare=true>
            <PanelList direction={direction} spacing=Space::None>
                <ListItem shrink=1.0>
                    <Scroll direction={direction} fit=true>
                        <ListItem shrink=1.0>
                            <PanelFrame padding={padding}>
                                <Toolbar
                                    label
                                    direction={direction}
                                    spacing={spacing}
                                    children
                                />
                            </PanelFrame>
                        </ListItem>
                    </Scroll>
                </ListItem>
            </PanelList>
        </DockBarFrame>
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
