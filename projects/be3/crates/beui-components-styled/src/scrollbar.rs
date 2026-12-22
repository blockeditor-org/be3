use crate::frame::{ColorRole, Frame, Radius};

use beui_view::types::Color;

use crate::theme::{ThemeStore, use_theme};
use crate::tokens::{Padding, Size, Space};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::ScrollbarHandle;
use beui_view::reactive::Draw;
use beui_view::reactive::NodeId;
use beui_view::reactive::Painter;
use beui_view::reactive::*;
use beui_view::types::Rect;
use beui_view::types::{Direction, ScrollPosition};
use std::rc::Rc;

const INSET: Space = Space::Xs2;

/// The bar of the `unstyled::Scroll` around it.
#[component]
pub(crate) fn Scrollbar(direction: Prop<Direction>) -> NodeId {
    let ends_horizontal = inset_when(&direction, Direction::Horizontal);
    let ends_vertical = inset_when(&direction, Direction::Vertical);
    view! {
        <Frame padding={move || Padding::symmetric(ends_horizontal.get(), ends_vertical.get())}>
            <unstyled::Scrollbar>|handle: ScrollbarHandle|
                <ScrollbarTrack handle />
            </unstyled::Scrollbar>
        </Frame>
    }
}

fn inset_when(direction: &Prop<Direction>, along: Direction) -> Memo<Space> {
    let direction = *direction;
    create_memo(move || match direction.get() == along {
        true => INSET,
        false => Space::None,
    })
}

#[component]
fn ScrollbarTrack(handle: ScrollbarHandle) -> NodeId {
    let ScrollbarHandle {
        position,
        direction,
        hovered,
        dragging,
        engaged,
        visibility,
    } = handle;
    let theme = use_theme();

    let color = create_memo(move || {
        thumb_color(&theme, position.get(), hovered.get(), dragging.get())
            .scale_alpha(visibility.get())
    });
    let track = create_memo(move || {
        track_color(&theme, position.get(), engaged.get()).scale_alpha(visibility.get())
    });
    let right = inset_when(&direction, Direction::Vertical);
    let bottom = inset_when(&direction, Direction::Horizontal);

    let opacity = create_memo(move || match color.get().is_clear() {
        true => 0.0,
        false => 1.0,
    });
    let draw = Prop::dynamic(move || {
        let color = color.get();
        Rc::new(move |painter: &Painter, thumb: Rect| {
            painter.rect_filled(thumb, Size::Track.px() / 2.0, painter.resolve_color(color));
        }) as Draw
    });

    view! {
        <Frame padding={move || Padding::ZERO.right(right.get()).bottom(bottom.get())}>
            <Frame fill={ColorRole::custom(track)} radius=Radius::Full>
                <Frame opacity>
                    <unstyled::ScrollThumb draw />
                </Frame>
            </Frame>
        </Frame>
    }
}

fn thumb_color(
    theme: &ThemeStore,
    position: ScrollPosition,
    hovered: bool,
    dragging: bool,
) -> Color {
    if position.max_offset() <= 0.0 {
        return Color::TRANSPARENT;
    }
    match (dragging, hovered) {
        (true, _) => theme.scroll_thumb_active.get(),
        (false, true) => theme.scroll_thumb_hover.get(),
        (false, false) => theme.scroll_thumb.get(),
    }
}

fn track_color(theme: &ThemeStore, position: ScrollPosition, engaged: bool) -> Color {
    if engaged && position.max_offset() > 0.0 {
        theme.control.get()
    } else {
        Color::TRANSPARENT
    }
}
