use crate::frame::{Frame, Radius};
use crate::place::Place;
use beui_view::types::Overflow;

use crate::button::ButtonRole;
use crate::focus_ring::FocusRing;
use crate::list::List;
use crate::material::unavailable;
use crate::text::{Text, TextColor, use_text_room};
use crate::text_input::TextInput;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::ValueDrag;
use beui_components_unstyled::{
    NumberDrag, NumberInputFieldHandle, NumberInputScrubberHandle, NumberWords,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::TextAlign;

use crate::tokens::{Padding, Size, Space, Stroke};

const PADDING_HORIZONTAL: Space = Space::Md;

#[component]
pub fn NumberInput(
    value: Binding<f64>,
    #[prop(default = f64::NEG_INFINITY)] min: f64,
    #[prop(default = f64::INFINITY)] max: f64,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = NumberDrag::Linear { speed: 1.0 })] drag: Prop<NumberDrag>,
    #[prop(default = None)] decimals: Prop<Option<u32>>,
    #[prop(default = None)] words: Option<NumberWords>,
    on_preview: Callback<Option<f64>>,
    on_scrub: Callback<ValueDrag>,
) -> NodeId {
    let label = label.memo();
    view! {
        <unstyled::NumberInput
            value
            min
            max
            label={label}
            disabled
            drag
            decimals
            words
            on_preview
            on_scrub
        >||
            <List spacing=Space::None>
                <unstyled::NumberInputScrubber>|handle: NumberInputScrubberHandle|
                    <NumberFace handle />
                </unstyled::NumberInputScrubber>
                <unstyled::NumberInputField>|handle: NumberInputFieldHandle|
                    <TextInput
                        @test_id="number.field"
                        value={handle.text}
                        label={label}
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
fn NumberFace(handle: NumberInputScrubberHandle) -> NodeId {
    let NumberInputScrubberHandle {
        text,
        hovered,
        active,
        focused,
        disabled,
    } = handle;
    let (color, strength) = unavailable(disabled, || TextColor::Default);
    let fill = create_memo(move || {
        ButtonRole::Secondary.fill(Place::Page, disabled.get(), hovered.get(), active.get())
    });
    view! {
        <FocusRing focused offset=Stroke::Focus>
            <Frame
                height={use_text_room(Size::Control)}
                fill={fill}
                radius=Radius::Control
                padding={Padding::horizontal(PADDING_HORIZONTAL)}
            >
                <Frame opacity={strength}>
                    <Text
                        @test_id="number.text"
                        color={color}
                        align=TextAlign::Center
                        overflow=Overflow::Ellipsis
                    >
                        {text}
                    </Text>
                </Frame>
            </Frame>
        </FocusRing>
    }
}
