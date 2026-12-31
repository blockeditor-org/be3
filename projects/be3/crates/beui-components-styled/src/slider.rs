use crate::frame::{ColorRole, Frame, Radius};
use crate::state_shade::StateShade;

use crate::list::{List, Spacer};
use crate::theme::{knob_border, use_theme};
use crate::tokens::{Size, Space, Stroke};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{SliderHandle, SliderScale, ValueDrag};
use beui_view::primitives::Layers;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Align2, Direction};

const HEIGHT: Size = Size::Sm;
const TRACK_HEIGHT: Size = Size::Track;
const KNOB_SIZE: Size = Size::Xs;
const MARK_WIDTH: Size = Size::Custom(2.0);

#[component]
pub fn Slider(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::SliderApi>,

    value: Binding<f32>,
    #[prop(default = 0.0)] min: f32,
    #[prop(default = 1.0)] max: f32,
    #[prop(default = SliderScale::Linear)] scale: SliderScale,
    mark: Option<f32>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    on_drag_change: Callback<ValueDrag>,
) -> NodeId {
    view! {
        <unstyled::Slider
            api
            value
            min
            max
            scale
            thumb={KNOB_SIZE.px()}
            disabled
            label
            on_drag_change={on_drag_change}
        >|handle: SliderHandle|
            <SliderTrack handle mark={mark.map(|mark| scale.fraction_of(mark, min, max))} />
        </unstyled::Slider>
    }
}

#[component]
fn SliderTrack(handle: SliderHandle, mark: Prop<Option<f32>>) -> NodeId {
    let mark = mark.get_untracked();
    let SliderHandle {
        fraction,
        dragging,
        focused,
        disabled,
        ..
    } = handle;
    let theme = use_theme();
    let rest = create_memo(move || 1.0 - fraction.get());
    let knob_color = create_memo(move || knob_fill_color(dragging.get(), disabled.get()));
    let filled_color = create_memo(move || match disabled.get() {
        true => ColorRole::Track,
        false => ColorRole::Accent,
    });

    view! {
        <Frame height=HEIGHT focus={focused} focus_offset=Stroke::Focus radius=Radius::Row>
            <Layers>
                {mark.map(|mark| view! {
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                        <Spacer grow={mark} />
                        <Frame width=KNOB_SIZE height=KNOB_SIZE align=Align2::CENTER>
                            <Frame
                                width=MARK_WIDTH
                                height=KNOB_SIZE
                                fill=ColorRole::TextMuted
                                radius=Radius::Full
                            />
                        </Frame>
                        <Spacer grow={1.0 - mark} />
                    </List>
                })}
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                    <ListItem grow={fraction}>
                        <Frame height=TRACK_HEIGHT fill={filled_color} radius=Radius::Full />
                    </ListItem>
                    <Frame
                        width=KNOB_SIZE
                        height=KNOB_SIZE
                        fill={knob_color}
                        border={knob_border(&theme)}
                        radius=Radius::Full
                    />
                    <ListItem grow={rest}>
                        <Frame height=TRACK_HEIGHT fill=ColorRole::Track radius=Radius::Full />
                    </ListItem>
                </List>
            </Layers>
        </Frame>
    }
}

fn knob_fill_color(dragging: bool, disabled: bool) -> ColorRole {
    match (disabled, dragging) {
        (true, _) => ColorRole::Control,
        (false, true) => ColorRole::State(StateShade::AccentHover),
        (false, false) => ColorRole::Knob,
    }
}
