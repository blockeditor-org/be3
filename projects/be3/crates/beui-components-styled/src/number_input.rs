use crate::frame::{Border, Frame, Radius};
use beui_view::types::Overflow;

use crate::button::ButtonVariant;
use crate::focus_ring::FocusRing;
use crate::list::List;
use crate::text::{Text, TextColor};
use crate::text_input::TextInput;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::ValueDrag;
use beui_components_unstyled::{NumberDrag, NumberInputFieldHandle, NumberInputValueHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::TextAlign;

use crate::tokens::{Padding, Size, Space, Stroke};

const HEIGHT: Size = Size::Field;
const PADDING_HORIZONTAL: Space = Space::Md;

#[component]
pub fn NumberInput(
    value: Binding<f64>,
    #[prop(default = f64::NEG_INFINITY)] min: f64,
    #[prop(default = f64::INFINITY)] max: f64,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] placeholder: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = NumberDrag::Linear { speed: 1.0 })] drag: NumberDrag,
    #[prop(default = None)] decimals: Prop<Option<u32>>,
    on_preview: Callback<Option<f64>>,
    on_scrub: Callback<ValueDrag>,
) -> NodeId {
    let label = create_memo(move || label.get());
    let placeholder = create_memo(move || placeholder.get());
    view! {
        <unstyled::NumberInput
            value
            min
            max
            label={label}
            disabled
            drag
            decimals
            on_preview
            on_scrub
        >||
            <List spacing=Space::None>
                <unstyled::NumberInputValue>|handle: NumberInputValueHandle|
                    <NumberFace handle placeholder />
                </unstyled::NumberInputValue>
                <unstyled::NumberInputField>|handle: NumberInputFieldHandle|
                    <TextInput
                        @test_id="number.field"
                        value={handle.text}
                        label={label}
                        placeholder={placeholder}
                        disabled={handle.disabled}
                        focused={handle.editing}
                        select_on_focus=true
                        on_submit={handle.on_submit}
                        on_focus_change={handle.on_focus_change}
                    />
                </unstyled::NumberInputField>
            </List>
        </unstyled::NumberInput>
    }
}

#[component]
fn NumberFace(handle: NumberInputValueHandle, placeholder: Memo<String>) -> NodeId {
    let NumberInputValueHandle {
        text,
        hovered,
        active,
        focused,
        disabled,
    } = handle;
    let string = create_memo(move || {
        let text = text.get();
        match text.is_empty() {
            true => placeholder.get(),
            false => text,
        }
    });
    let color = create_memo(move || match text.with(String::is_empty) {
        true => TextColor::Muted,
        false => ButtonVariant::Secondary.label(disabled.get()),
    });
    let fill = create_memo(move || {
        ButtonVariant::Secondary.fill(disabled.get(), hovered.get(), active.get())
    });
    view! {
        <FocusRing focused offset=Stroke::Focus>
            <Frame
                height=HEIGHT
                fill={fill}
                border={Border::DEFAULT}
                radius=Radius::Md
                padding={Padding::horizontal(PADDING_HORIZONTAL)}
            >
                <Text
                    @test_id="number.text"
                    color={color}
                    align=TextAlign::Center
                    overflow=Overflow::Ellipsis
                >
                    {string}
                </Text>
            </Frame>
        </FocusRing>
    }
}
