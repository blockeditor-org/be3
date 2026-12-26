use crate::frame::{ColorRole, Frame, Radius};
use crate::place::Place;

use crate::backdrop::Backdrop;
use crate::border::Separator;
use crate::focus_ring::FocusRing;
use crate::list::List;
use crate::overscroll::band;
use crate::scroll::{AutoscrollMarker, ScrollbarLane, fade_edges};
use crate::theme::{Density, provide_density};
use crate::tokens::{Movement, Size, Space, Stroke};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ModalSheetHandle, PopupHandle, ScrollHandle, ScrollOverscrollHandle, SheetGripHandle, SheetRoom,
};
use beui_view::primitives::{self, Layers};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, vec2};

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
    on_close: Callback<()>,
    /// A press on the scrim, in place of `on_close` (see `unstyled::ModalSheet`).
    on_outside: Option<Callback<()>>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    Place::Page.provide();
    unstyled::provide_settle(Movement::Sheet.spring());
    // A sheet is what a finger gets in place of a window or a popup.
    provide_density(create_memo(|| Density::Comfortable));
    view! {
        <unstyled::ModalSheet
            open
            rest={detent.share()}
            stops={detent.stops()}
            room
            on_close={on_close}
            on_outside={on_outside}
        >|handle: ModalSheetHandle|
            <Backdrop presence={handle.presence}>
                <unstyled::ModalSheetContent>|scroll: ScrollHandle|
                    <SheetFace scroll>{content.call()}</SheetFace>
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
        <ModalSheet open={popup.open} detent=Detent::Fit on_close={popup.close}>||
            <Frame padding>{content.call()}</Frame>
        </ModalSheet>
    }
}

/// The parts of an `unstyled::Sheet`: its surface, with its grip over what it holds, and its bar.
/// Its surface lies beneath what fades at its foot too, one opaque colour to fade into, which a
/// renderer draws without a layer; pulled past its end, what it holds gives, its grip with it, and
/// that stays. The panel has a surface of its own as a browser scrolls it ahead of the frame that
/// moves the one beneath.
#[component]
fn SheetFace(scroll: ScrollHandle, children: Child) -> NodeId {
    let ScrollHandle {
        position,
        direction,
        ..
    } = scroll;
    // The grip sticks at the top, so only the bottom fades.
    let faded = fade_edges(direction, position);
    let edges = create_memo(move || faded.get().top(0.0));
    // As far down as the sheet is short of its viewport's top, so on its foot still once it is up.
    let below = create_memo(move || {
        let position = position.get();
        vec2(0.0, (position.viewport - position.offset).max(0.0))
    });
    view! {
        <Layers>
            <primitives::Frame translate={below}>
                <Frame fill=ColorRole::Surface />
            </primitives::Frame>
            <Frame fade_edges={edges}>
                <Layers>
                    <unstyled::ScrollOverscroll>|overscroll: ScrollOverscrollHandle| {
                        let band = band(overscroll, position);
                        view! {
                            <primitives::Frame translate={move || vec2(0.0, -band.get())}>
                                <unstyled::SheetPanel>
                                    <Frame fill=ColorRole::Surface>
                                        <List spacing=Space::None>
                                            <unstyled::SheetGrip>|grip: SheetGripHandle|
                                                <SheetGripFace focused={grip.focused} />
                                            </unstyled::SheetGrip>
                                            <unstyled::SheetContent>
                                                {children}
                                            </unstyled::SheetContent>
                                        </List>
                                    </Frame>
                                </unstyled::SheetPanel>
                            </primitives::Frame>
                        }
                    }</unstyled::ScrollOverscroll>
                    <ScrollbarLane direction />
                    <AutoscrollMarker direction />
                </Layers>
            </Frame>
        </Layers>
    }
}

#[component]
fn SheetGripFace(focused: ReadSignal<bool>) -> NodeId {
    // Filled, as it stays over what the sheet holds while that scrolls under it.
    view! {
        <Frame fill=ColorRole::Surface>
            <List spacing=Space::None>
                <Separator />
                <Frame height=HANDLE_HEIGHT align=Align::Center>
                    <FocusRing focused offset=Stroke::Focus>
                        <Frame
                            width=GRIP_WIDTH
                            height=GRIP_HEIGHT
                            radius=Radius::Xs
                            fill=ColorRole::TextMuted
                        />
                    </FocusRing>
                </Frame>
            </List>
        </Frame>
    }
}
