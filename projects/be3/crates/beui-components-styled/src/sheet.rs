use crate::frame::{ColorRole, Frame, Radius};

use crate::backdrop::Backdrop;
use crate::border::Separator;
use crate::focus_ring::FocusRing;
use crate::list::List;
use crate::overscroll::band;
use crate::scroll::{AutoscrollMarker, ScrollbarLane, fade_edges};
use crate::tokens::{Size, Space, Stroke};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ModalSheetHandle, OverscrollHandle, PopupHandle, ScrollHandle, SheetGripHandle, SheetHandle,
    SheetRoom,
};
use beui_view::primitives::{self, Layers};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Vec2, vec2};

/// Where a sheet stops, as shares of the screen: low, middle and high. A sheet fitted to what
/// it holds rises at most to the middle stop, and past that what it holds scrolls.
pub const SHEET_STOPS: [f32; 3] = [0.3, 0.5, 0.9];
/// The highest a fitted sheet rises: the middle stop.
const FITTED: f32 = SHEET_STOPS[1];

const HANDLE_HEIGHT: Size = Size::Md;
const GRIP_WIDTH: Size = Size::Custom(36.0);
const GRIP_HEIGHT: Size = Size::Custom(4.0);

#[component]
pub fn Sheet(
    extent: Prop<f32>,
    #[prop(default = true)] open: Prop<bool>,
    #[prop(default = SHEET_STOPS[1])] rest: f32,
    #[prop(default = SHEET_STOPS.to_vec())] stops: Vec<f32>,
    /// Rests at its own height, never above the middle stop: past that what it holds scrolls.
    /// It then takes no `rest` or `stops` of its own.
    #[prop(default = false)]
    fit: bool,
    on_close: Callback<()>,
    children: NodeId,
) -> NodeId {
    let rest = match fit {
        true => FITTED,
        false => rest,
    };
    view! {
        <unstyled::Sheet extent open rest stops fit on_close={on_close}>|sheet: SheetHandle|
            <SheetFace sheet>{children}</SheetFace>
        </unstyled::Sheet>
    }
}

#[component]
pub fn ModalSheet(
    open: Prop<bool>,
    #[prop(default = SHEET_STOPS[2])] rest: f32,
    #[prop(default = SHEET_STOPS.to_vec())] stops: Vec<f32>,
    /// Rests at its own height, never above the middle stop: past that what it holds scrolls.
    /// It then takes no `rest` or `stops` of its own.
    #[prop(default = false)]
    fit: bool,
    /// A `fit` sheet holding more than the middle stop rises to the top stop before what it
    /// holds scrolls: a large form.
    #[prop(default = false)]
    grows: bool,
    /// Told the room it has (see `unstyled::ModalSheet`).
    #[prop(default = SheetRoom::new())]
    room: SheetRoom,
    on_close: Callback<()>,
    /// A press on the scrim, in place of `on_close` (see `unstyled::ModalSheet`).
    on_outside: Option<Callback<()>>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    let rest = match fit {
        true => FITTED,
        false => rest,
    };
    view! {
        <unstyled::ModalSheet
            open
            rest
            stops
            fit
            grows
            room
            on_close={on_close}
            on_outside={on_outside}
        >|handle: ModalSheetHandle|
            <Backdrop presence={handle.presence}>
                <unstyled::ModalSheetBody>|sheet: SheetHandle|
                    <SheetFace sheet>{content.call()}</SheetFace>
                </unstyled::ModalSheetBody>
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
        <ModalSheet open={popup.shown} fit=true on_close={popup.close}>||
            <Frame padding>{content.call()}</Frame>
        </ModalSheet>
    }
}

/// The parts of an `unstyled::Sheet`: its surface, with its grip over what it holds, and its bar.
/// Pulled past its end it gives as a scroll does.
#[component]
fn SheetFace(sheet: SheetHandle, children: Child) -> NodeId {
    let SheetHandle { scroll, scrolls } = sheet;
    let ScrollHandle {
        position,
        direction,
        ..
    } = scroll;
    // The grip sticks at the top, so only the bottom fades.
    let edges = create_memo(move || fade_edges(direction.get(), position.get()).top(0.0));
    view! {
        <Frame fade_edges={edges}>
            <Layers>
                <unstyled::SheetPanel>
                    <unstyled::ScrollOverscroll>|overscroll: OverscrollHandle| {
                        let band = band(overscroll);
                        let given = move |by_the_sheet: bool| move || match by_the_sheet != scrolls.get() {
                            true => vec2(0.0, -band.get()),
                            false => Vec2::ZERO,
                        };
                        view! {
                            <Layers>
                                <Show value={move || !scrolls.get() && band.get() > 0.0}>
                                    <Frame fill=ColorRole::Surface />
                                </Show>
                                <primitives::Frame translate={given(true)}>
                                    <Frame fill=ColorRole::Surface>
                                        <List spacing=Space::None>
                                            <unstyled::SheetGrip>|grip: SheetGripHandle|
                                                <SheetGripFace focused={grip.focused} />
                                            </unstyled::SheetGrip>
                                            <unstyled::SheetContent>
                                                <primitives::Frame translate={given(false)}>
                                                    {children}
                                                </primitives::Frame>
                                            </unstyled::SheetContent>
                                        </List>
                                    </Frame>
                                </primitives::Frame>
                            </Layers>
                        }
                    }</unstyled::ScrollOverscroll>
                </unstyled::SheetPanel>
                <ScrollbarLane direction />
                <AutoscrollMarker direction />
            </Layers>
        </Frame>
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
