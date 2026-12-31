use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::material::{Material, Pane, PanelCover, SEEN, provide_panel, within_panel};
use crate::place::Place;

use crate::backdrop::Backdrop;
use crate::focus_ring::FocusRing;
use crate::list::List;
use crate::overscroll::band;
use crate::scroll::{AutoscrollMarker, ScrollbarLane, fade_edges};
use crate::text::{TextColor, use_ink};
use crate::tokens::{CornerSet, Movement, Padding, Size, Space, Stroke};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ModalSheetHandle, PopupHandle, ScrollHandle, ScrollOverscrollHandle, SheetGripHandle, SheetRoom,
};
use beui_view::primitives::{self, Layers};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Direction, ScrollPosition, vec2};

/// Where a sheet rests as it opens, and whether a person can move it to others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detent {
    /// At its own height, up to the middle of the screen. One holding more moves to the high stop
    /// too.
    Fit,
    /// Half the screen. It moves to the low and the high stop too.
    Middle,
    /// Nearly the whole screen. It moves to the middle and the low stop too.
    High,
    /// As much of the screen as it needs, which nothing but closing it changes.
    Full,
}

const LOW: f32 = 0.3;

impl Detent {
    /// The share of the screen the sheet rests at, at most.
    pub const fn share(self) -> f32 {
        match self {
            Detent::Fit | Detent::Middle => 0.5,
            Detent::High => 0.9,
            Detent::Full => 1.0,
        }
    }

    fn stops(self) -> Vec<f32> {
        match self {
            Detent::Fit => vec![Detent::Middle.share(), Detent::High.share()],
            Detent::Full => vec![self.share()],
            Detent::Middle | Detent::High => {
                vec![LOW, Detent::Middle.share(), Detent::High.share()]
            }
        }
    }
}

/// How far a sheet floats in from the window's sides and foot, and its corners.
const MARGIN: Space = Space::Md;
const RADIUS: Radius = Radius::Custom(22.0);
const HANDLE_HEIGHT: Size = Size::Md;
const GRIP_WIDTH: Size = Size::Custom(36.0);
const GRIP_HEIGHT: Size = Size::Custom(4.0);

#[component]
pub fn ModalSheet(
    open: Prop<bool>,
    #[prop(default = Detent::High)] detent: Detent,
    /// Told the room it has (see `unstyled::ModalSheet`).
    #[prop(default = SheetRoom::new())]
    room: SheetRoom,
    on_dismiss: Callback<()>,
    /// A press on the scrim, in place of `on_dismiss` (see `unstyled::ModalSheet`).
    on_outside: Option<Callback<()>>,
    /// Whether it is filled though its window has glass, as one that opens from another panel is.
    #[prop(default = within_panel())]
    solid: bool,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    Place::Page.provide();
    unstyled::provide_settle(Movement::Sheet.spring());
    view! {
        <unstyled::ModalSheet
            open
            rest={detent.share()}
            stops={detent.stops()}
            room
            margin={MARGIN.px()}
            on_dismiss={on_dismiss}
            on_outside={on_outside}
        >|handle: ModalSheetHandle|
            <Backdrop presence={handle.presence}>
                <unstyled::ModalSheetContent>|scroll: ScrollHandle|
                    <SheetFace scroll solid>{content.call()}</SheetFace>
                </unstyled::ModalSheetContent>
            </Backdrop>
        </unstyled::ModalSheet>
    }
}

/// The sheet a popup's face builds where `PopupHandle::sheet` says so.
#[component]
pub(crate) fn AnchoredSheet(
    popup: PopupHandle,
    padding: Space,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    view! {
        <ModalSheet open={popup.open} detent=Detent::Fit on_dismiss={popup.close}>||
            <Frame padding>{content.call()}</Frame>
        </ModalSheet>
    }
}

/// The parts of an `unstyled::Sheet`: one panel in from the window's sides and foot, and over it,
/// cut off at the panel's own corners, what the sheet's scroll raises, with its grip and its bar.
/// What it holds lies on a cover of the panel, as a browser scrolls it ahead of the frame that
/// moves the panel, and its grip is one over what scrolls under it. Pulled past its end, what it
/// holds gives, its grip with it, and the panel reaches from there to where it was.
#[component]
fn SheetFace(
    scroll: ScrollHandle,
    solid: bool,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    provide_panel(solid);
    let ScrollHandle {
        position,
        direction,
        ..
    } = scroll;
    let lowered = unstyled::sheet_lowered();
    // Lowered past its lowest stop, the panel is as high as there, with no more past its edge.
    let shown = create_memo(move || {
        let position = position.get();
        ScrollPosition {
            offset: position.offset + lowered.get(),
            ..position
        }
    });
    let faded = fade_edges(direction, shown);
    // The grip sticks at the top, so only the bottom fades.
    let edges = create_memo(move || faded.get().top(0.0));
    view! {
        <unstyled::ScrollOverscroll>|overscroll: ScrollOverscrollHandle| {
            let band = band(overscroll, position);
            view! {
                <Layers>
                    <unstyled::SheetSurface pulled={band}>
                        <Pane
                            material=Material::Panel
                            border={Border::DEFAULT}
                            radius=RADIUS
                            corners=CornerSet::ALL
                            solid
                        />
                    </unstyled::SheetSurface>
                    // Lowered past its lowest stop, the panel goes down whole, and the cut with it.
                    <primitives::Frame translate={move || vec2(0.0, lowered.get() - band.get())}>
                        <Frame padding={Padding::ZERO.bottom(MARGIN)}>
                            <Frame radius=RADIUS clip=true fade_edges={edges}>
                                <primitives::Frame translate={move || vec2(0.0, -lowered.get())}>
                                    <unstyled::SheetWhole>
                                        <SheetParts direction>{content.call()}</SheetParts>
                                    </unstyled::SheetWhole>
                                </primitives::Frame>
                            </Frame>
                        </Frame>
                    </primitives::Frame>
                    // Over what it holds, whose cover would hide the panel's own.
                    <unstyled::SheetSurface pulled={band}>
                        <PanelCover solid=false border={Border::DEFAULT} radius=RADIUS />
                    </unstyled::SheetSurface>
                </Layers>
            }
        }</unstyled::ScrollOverscroll>
    }
}

#[component]
fn SheetParts(direction: Prop<Direction>, children: Child) -> NodeId {
    view! {
        <Layers>
            <unstyled::SheetPanel>
                <PanelCover radius=RADIUS corners=CornerSet::TOP clip=true>
                    <List spacing=Space::None>
                        <unstyled::SheetGrip>|grip: SheetGripHandle|
                            <SheetGripFace focused={grip.focused} />
                        </unstyled::SheetGrip>
                        <unstyled::SheetContent>{children}</unstyled::SheetContent>
                    </List>
                </PanelCover>
            </unstyled::SheetPanel>
            // Clear of the corners, which would cut its ends off.
            <Frame padding={Padding::vertical(Space::Custom(RADIUS.px()))}>
                <ScrollbarLane direction={direction.clone()} />
            </Frame>
            <AutoscrollMarker direction />
        </Layers>
    }
}

#[component]
fn SheetGripFace(focused: ReadSignal<bool>) -> NodeId {
    let ink = use_ink(SEEN);
    view! {
        <PanelCover>
            <Frame height=HANDLE_HEIGHT align=Align::Center>
                <FocusRing focused offset=Stroke::Focus>
                    <Frame
                        width=GRIP_WIDTH
                        height=GRIP_HEIGHT
                        radius=Radius::Xs
                        fill={ColorRole::custom(move || ink(TextColor::Muted))}
                    />
                </FocusRing>
            </Frame>
        </PanelCover>
    }
}
