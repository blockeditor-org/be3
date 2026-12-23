use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::Glyph;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::popover::{PANEL_MAX_WIDTH, PANEL_PADDING};
use be_sdk_beui::beui::styled::*;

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
    let area = use_context::<PopupArea>();
    let max_length = create_memo(move || {
        let inset = 2.0 * (PANEL_PADDING.px() + Border::DEFAULT.width.px());
        area.and_then(|place| place.area.get())
            .map(|area| Size::Custom((area.height() - inset).max(0.0)))
    });
    view! {
        <Button
            label
            glyph
            icon_only
            role=ButtonRole::Quiet
            popover_width=width
            open
            leading
        >|handle: PopupHandle|
            <Scroll max_length>{content.call(handle)}</Scroll>
        </Button>
    }
}
