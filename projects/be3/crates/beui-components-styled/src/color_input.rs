use crate::frame::Radius;

use crate::color_picker::{ColorPicker, ColorSwatch};
use crate::focus_ring::FocusRing;
use crate::list::List;
use crate::popover::PopupFace;
use crate::text_input::TextInput;
use crate::tokens::{Size, Space, Stroke};
use crate::tooltip::Tooltip;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{ButtonHandle, HexText, Opens, PopupHandle, ValueDrag};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Color32;
use beui_view::types::{Align, Direction};

const SWATCH_WIDTH: Size = Size::Lg;
const SWATCH_HEIGHT: Size = Size::Md;
const SPACING: Space = Space::Md;

#[component]
pub fn ColorInput(
    value: Binding<Color32>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = true)] alpha: bool,
    on_drag_change: Callback<ValueDrag>,
) -> NodeId {
    let shown = create_memo(move || value.get());
    let hex = HexText::new(shown, alpha, Callback::from(value));
    let label = create_memo(move || label.get());
    let disabled = create_memo(move || disabled.get());
    let picker_label = create_memo(move || match label.get() {
        label if label.is_empty() => "Choose a color".to_owned(),
        label => format!("Choose {label}"),
    });
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
            <unstyled::Popover label={picker_label} disabled={disabled}>||
                <List spacing=Space::None>
                    <unstyled::Button
                        opens=Opens::Popover
                        label={picker_label}
                        disabled={disabled}
                        icon_only=true
                    >|handle: ButtonHandle|
                        <SwatchTrigger handle color={shown} />
                    </unstyled::Button>
                    <unstyled::PopoverPopup>|popup: PopupHandle|
                        <PopupFace popup>||
                            <unstyled::PopoverContent>
                                <ColorPicker value alpha focused={popup.open} on_drag_change />
                            </unstyled::PopoverContent>
                        </PopupFace>
                    </unstyled::PopoverPopup>
                </List>
            </unstyled::Popover>
            <ListItem grow=1.0>
                <TextInput
                    value={hex.text()}
                    label={label}
                    placeholder={hex.placeholder()}
                    disabled={disabled}
                    on_submit={move |typed: String| hex.submit(typed)}
                />
            </ListItem>
        </List>
    }
}

#[component]
fn SwatchTrigger(handle: ButtonHandle, color: Memo<Color32>) -> NodeId {
    let ButtonHandle {
        focused, tooltip, ..
    } = handle;
    view! {
        <Tooltip label={tooltip}>
            <FocusRing focused radius=Radius::Md offset=Stroke::Focus>
                <ColorSwatch color width=SWATCH_WIDTH height=SWATCH_HEIGHT />
            </FocusRing>
        </Tooltip>
    }
}
