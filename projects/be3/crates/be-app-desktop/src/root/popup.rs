use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::Glyph;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::popover::{PANEL_MAX_WIDTH, PANEL_PADDING};
use be_sdk_beui::beui::styled::*;
use beui::{Direction, Placement};

use super::bar::bar_direction;

#[component]
pub(crate) fn BarPopup(
    label: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = false)] icon_only: Prop<bool>,
    #[prop(default = PANEL_MAX_WIDTH)] width: Prop<Size>,
    #[prop(default = false)] open: Binding<bool>,
    leading: Option<Child>,
    #[prop(children)] content: RenderFn<PopupHandle, NodeId>,
) -> NodeId {
    let direction = bar_direction();
    let area = use_context::<PopupArea>();
    let max_length = create_memo(move || {
        let inset = 2.0 * (PANEL_PADDING.px() + Border::DEFAULT.width.px());
        area.and_then(|PopupArea(area)| area.get())
            .map(|area| Size::Custom((area.height() - inset).max(0.0)))
    });
    view! {
        <Popover
            label
            glyph
            icon_only
            variant=ButtonVariant::Ghost
            max_width=width
            open
            placement={move || match direction.get() {
                Direction::Horizontal => Placement::BELOW_START,
                Direction::Vertical => Placement::RIGHT_START,
            }}
            leading
        >|handle: PopupHandle|
            <Scroll max_length bleed=Bleed::POPOVER>{content.call(handle)}</Scroll>
        </Popover>
    }
}
